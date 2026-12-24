// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The three tools the model makes, changes and reads artifacts with. They
//! touch nothing but the app's own artifacts, so they declare no effects
//! and run without asking. Their descriptions are short: a model on this
//! computer reads them with every message.

use super::{
    ArtifactKind, Artifacts, BAD_INPUT, Caller, Change, Draft, Edit, KeptArtifact, NOT_FOUND,
    no_version,
};
use crate::{AppTool, ClientOutcome, HostError};
use conversation_model::schema::{
    Block, Concurrency, ErrorInfo, SessionId, ToolKind, ToolSpec, TurnId, Value,
};
use conversation_model::{ToolUse, pretty};
use futures::FutureExt as _;
use futures::future::LocalBoxFuture;
use std::rc::Rc;

/// The tool that makes one.
pub const MAKE_ARTIFACT: &str = "make_artifact";
/// The tool that changes one.
pub const CHANGE_ARTIFACT: &str = "change_artifact";
/// The tool that reads one.
pub const READ_ARTIFACT: &str = "read_artifact";

/// The most bytes one reading answers with: more would crowd the
/// conversation out of a small model.
pub const READ_LIMIT: usize = 8_000;

/// The tools whose answer is a [`Made`].
pub const MADE: [&str; 2] = [MAKE_ARTIFACT, CHANGE_ARTIFACT];

/// What a call made: an artifact at a version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    /// The artifact's id.
    pub id: String,
    /// The version the call wrote.
    pub version: u32,
    /// The artifact's title.
    pub title: String,
    /// What it is.
    pub kind: ArtifactKind,
}

impl Made {
    pub(super) fn of(artifact: &KeptArtifact, version: u32) -> Self {
        Self {
            id: artifact.id.clone(),
            version,
            title: artifact.title.clone(),
            kind: artifact.kind,
        }
    }

    /// The answer as the model reads it, a field a line.
    fn answer(&self) -> String {
        let Self { id, version, .. } = self;
        let (kind, title) = (self.kind.id(), self.title.replace(['\n', '\r'], " "));
        format!("id: {id}\nversion: {version}\nkind: {kind}\ntitle: {title}")
    }

    /// What a call that ended well made, read back from its answer.
    pub fn read(call: &ToolUse) -> Option<Self> {
        if !MADE.contains(&call.tool.as_str()) || call.failed() || call.outcome.is_none() {
            return None;
        }
        let mut lines = call.output.lines();
        let mut field = |name: &str| lines.next()?.strip_prefix(name).map(str::to_owned);
        Some(Self {
            id: field("id: ")?,
            version: field("version: ")?.parse().ok()?,
            kind: ArtifactKind::from_id(&field("kind: ")?)?,
            title: field("title: ")?,
        })
    }
}

impl Artifacts {
    /// The tools, for a session's desk.
    pub fn tools(&self) -> Vec<Rc<dyn AppTool>> {
        [MAKE_ARTIFACT, CHANGE_ARTIFACT, READ_ARTIFACT]
            .into_iter()
            .map(|name| Rc::new(Tool(self.clone(), name)) as Rc<dyn AppTool>)
            .collect()
    }

    /// The text of the newest version, or of `version`, from a byte on.
    async fn page(
        &self,
        session: &SessionId,
        id: &str,
        version: Option<u32>,
        from: usize,
    ) -> Result<String, HostError> {
        // Not while one is written: what is read is what its number says.
        let _writing = self.0.writing.lock().await;
        let artifact = self.reached(session, id).await?;
        let version = version.unwrap_or(artifact.latest);
        let read = self.0.store.read(id, version).await?;
        let (_, body) = read.ok_or_else(no_version)?;
        let (from, all) = (body.floor_char_boundary(from), body.len());
        if from == all {
            return Err(HostError::new(NOT_FOUND, format!("It ends at {all}.")));
        }
        let mut to = body.floor_char_boundary(from + READ_LIMIT);
        if to < all {
            // Whole lines, unless the first is longer than that.
            to = body[from..to].rfind('\n').map_or(to, |end| from + end + 1);
        }
        self.saw(session, &artifact, version, from..to, all);
        let title = &artifact.title;
        let mut head = format!("{title}, version {version}");
        if from > 0 || to < all {
            head = format!("{head}, {from} to {to} of {all}");
        }
        if to < all {
            head = format!("{head}. Not all of it: read on with from {to}.");
        }
        Ok(format!("{head}\n\n{}", &body[from..to]))
    }
}

struct Tool(Artifacts, &'static str);

impl AppTool for Tool {
    fn spec(&self) -> ToolSpec {
        let string = || kind("string");
        let (description, properties, required) = match self.1 {
            MAKE_ARTIFACT => (
                "Make a document (Markdown), code, table (CSV) or page (HTML) for the person to keep.",
                vec![
                    ("title", string()),
                    ("kind", kinds()),
                    ("language", string()),
                    ("content", string()),
                ],
                vec!["title", "kind", "content"],
            ),
            CHANGE_ARTIFACT => (
                "Change an artifact: give edits, or append, or the whole content. Each find must be in it exactly once.",
                vec![
                    ("id", string()),
                    ("edits", edits()),
                    ("append", string()),
                    ("content", string()),
                ],
                vec!["id"],
            ),
            _ => (
                "Read an artifact's text.",
                vec![
                    ("id", string()),
                    ("version", kind("integer")),
                    ("from", kind("integer")),
                ],
                vec!["id"],
            ),
        };
        ToolSpec {
            name: self.1.into(),
            description: description.into(),
            input_schema: object(properties, &required),
            kind: ToolKind::Client,
            effects: Vec::new(),
            concurrency: Concurrency::Serial,
            scope: None,
        }
    }

    fn runs_again(&self) -> bool {
        true
    }

    fn run(&self, session: &SessionId, call: &ToolUse) -> LocalBoxFuture<'static, ClientOutcome> {
        self.run_in_turn(session, None, call)
    }

    fn run_in_turn(
        &self,
        session: &SessionId,
        turn: Option<&TurnId>,
        call: &ToolUse,
    ) -> LocalBoxFuture<'static, ClientOutcome> {
        let (artifacts, name, call) = (self.0.clone(), self.1, call.clone());
        let by = Caller {
            session: session.clone(),
            turn: turn.map(|turn| turn.as_str().to_owned()),
            call: format!("{}/{}", session.as_str(), call.call.as_str()),
        };
        async move {
            let answer = answer(&artifacts, name, &by, &call).await;
            answer
                .map(|text| vec![Block::text(text)])
                .map_err(|error| ErrorInfo::new(error.code, error.message))
        }
        .boxed_local()
    }
}

async fn answer(
    artifacts: &Artifacts,
    name: &str,
    by: &Caller,
    call: &ToolUse,
) -> Result<String, HostError> {
    let bad = |message: &str| HostError::new(BAD_INPUT, message);
    if call.input_raw.is_some() {
        // A reply that reached its limit inside a call leaves half of one.
        return Err(bad(
            "The call was cut off. Give a shorter first part, then add the rest with append.",
        ));
    }
    let text = |key: &str| call.input_text_field(key).map(str::to_owned);
    if name == MAKE_ARTIFACT {
        let kind = text("kind").and_then(|kind| ArtifactKind::from_id(kind.trim()));
        let draft = Draft {
            kind: kind.ok_or_else(|| bad("`kind` is document, code, table or page."))?,
            title: text("title").unwrap_or_default(),
            language: text("language"),
            body: text("content").unwrap_or_default(),
        };
        return Ok(artifacts.make(by, draft).await?.answer());
    }
    let id = text("id").unwrap_or_default().trim().to_owned();
    if name == READ_ARTIFACT {
        let version = number(call, "version")?;
        let version = version.map(u32::try_from).transpose();
        let version = version.map_err(|_| no_version())?;
        let from = number(call, "from")?.unwrap_or(0);
        let from = usize::try_from(from).unwrap_or(usize::MAX);
        return artifacts.page(&by.session, &id, version, from).await;
    }
    let change = match (list(call)?, text("append"), text("content")) {
        (Some(edits), None, None) => Change::Edits(edits),
        (None, Some(append), None) => Change::Append(append),
        (None, None, Some(content)) => Change::Content(content),
        _ => return Err(bad("Give one of `edits`, `append` or `content`.")),
    };
    Ok(artifacts.change(by, &id, &change).await?.answer())
}

/// A whole number the model gave, as a number or in quotes.
pub(crate) fn number(call: &ToolUse, key: &str) -> Result<Option<u64>, HostError> {
    let given = match call.input.get(key) {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::String(text)) => text.trim().to_owned(),
        Some(value) => pretty(value),
    };
    let number = given.parse().map(Some);
    number.map_err(|_| HostError::new(BAD_INPUT, format!("`{key}` is a whole number.")))
}

fn list(call: &ToolUse) -> Result<Option<Vec<Edit>>, HostError> {
    let edits = match call.input.get("edits") {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Array(edits)) => edits,
        Some(_) => return Err(HostError::new(BAD_INPUT, "`edits` is a list.")),
    };
    let edit = |edit: &Value| {
        let text = |key: &str| edit.get(key).and_then(Value::as_str).map(str::to_owned);
        Some(Edit {
            find: text("find")?,
            replace: text("replace")?,
        })
    };
    let edits: Option<Vec<Edit>> = edits.iter().map(edit).collect();
    let why = "Each edit has `find` and `replace`.";
    edits
        .map(Some)
        .ok_or_else(|| HostError::new(BAD_INPUT, why))
}

pub(crate) fn kind(kind: &str) -> Value {
    Value::object([("type", Value::from(kind))])
}

fn kinds() -> Value {
    let kinds = ArtifactKind::ALL.map(|kind| Value::from(kind.id()));
    Value::object([
        ("type", Value::from("string")),
        ("enum", Value::Array(kinds.into())),
    ])
}

fn edits() -> Value {
    let edit = vec![("find", kind("string")), ("replace", kind("string"))];
    Value::object([
        ("type", Value::from("array")),
        ("items", object(edit, &["find", "replace"])),
    ])
}

pub(crate) fn object(properties: Vec<(&str, Value)>, required: &[&str]) -> Value {
    let required = required.iter().map(|name| Value::from(*name)).collect();
    Value::object([
        ("type", Value::from("object")),
        ("properties", Value::object(properties)),
        ("required", Value::Array(required)),
    ])
}
