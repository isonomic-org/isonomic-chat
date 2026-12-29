// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tool a model reads a place's files with. It touches nothing else, so
//! it declares no effects and runs without asking.

use super::page::page;
use super::{Library, line, named_files, same_name};
use crate::kept::{BAD_INPUT, NOT_FOUND, number, tool_object, tool_type};
use crate::{AppTool, ClientOutcome, HostError};
use conversation_model::ToolUse;
use conversation_model::schema::{Block, Concurrency, ErrorInfo, SessionId, ToolKind, ToolSpec};
use futures::FutureExt as _;
use futures::future::LocalBoxFuture;

pub(super) struct Reader {
    pub library: Library,
    pub name: &'static str,
    pub description: &'static str,
}

impl AppTool for Reader {
    fn spec(&self) -> ToolSpec {
        let properties = vec![
            ("name", tool_type("string")),
            ("from_line", tool_type("integer")),
            ("lines", tool_type("integer")),
        ];
        ToolSpec {
            name: self.name.into(),
            description: self.description.into(),
            input_schema: tool_object(properties, &[]),
            kind: ToolKind::Client,
            effects: Vec::new(),
            concurrency: Concurrency::Serial,
            scope: None,
        }
    }

    fn available(&self, session: &SessionId) -> LocalBoxFuture<'static, bool> {
        let library = self.library.clone();
        let place = (library.place_of)(session.clone());
        async move {
            let Ok(Some(place)) = place.await else {
                return false;
            };
            library
                .store
                .files(&place)
                .await
                .is_ok_and(|files| !files.is_empty())
        }
        .boxed_local()
    }

    fn runs_again(&self) -> bool {
        true
    }

    fn run(&self, session: &SessionId, call: &ToolUse) -> LocalBoxFuture<'static, ClientOutcome> {
        let (library, session, call) = (self.library.clone(), session.clone(), call.clone());
        async move {
            let read = read(&library, session, &call).await;
            read.map(|text| vec![Block::text(text)])
                .map_err(|error| ErrorInfo::new(error.code, error.message))
        }
        .boxed_local()
    }
}

/// Why nothing can be read, for a chat outside any project.
const NO_PLACE: &str = "This conversation is in no project, so no files are kept for it.";
/// The same, for a project without files.
const NO_FILES: &str = "This conversation's project keeps no files.";
/// What a model is told with either: a file attached to a message is not
/// kept, so it must not offer to read the rest of one that was cut.
const ATTACHED: &str = "A file attached to a message is not kept: only what the message holds \
     was sent, and the rest of a cut one cannot be read. Say so rather than guess at it.";

fn sent_only(why: &str) -> HostError {
    HostError::new(NOT_FOUND, format!("{why} {ATTACHED}"))
}

async fn read(library: &Library, session: SessionId, call: &ToolUse) -> Result<String, HostError> {
    let count = |key: &str, none: usize| {
        let given = number(call, key)?;
        Ok(given.map_or(none, |n| usize::try_from(n).unwrap_or(usize::MAX)))
    };
    let (from, lines) = (count("from_line", 1)?, count("lines", usize::MAX)?);
    let place = (library.place_of)(session)
        .await?
        .ok_or_else(|| sent_only(NO_PLACE))?;
    let files = named_files(&*library.store, &place).await?;
    if files.is_empty() {
        return Err(sent_only(NO_FILES));
    }
    let ended = |of: usize| HostError::new(BAD_INPUT, format!("It ends at line {of}."));
    let asked = call.input_text_field("name").unwrap_or_default().trim();
    if asked.is_empty() {
        let list: String = files.iter().map(line).collect();
        return page("The files", &list, from, lines).map_err(ended);
    }
    let found = files.iter().find(|file| same_name(&file.name, asked));
    let text = match found {
        Some(file) => library.store.text(&place, &file.file).await?,
        None => None,
    };
    let (Some(file), Some(text)) = (found, text) else {
        let list: String = files.iter().map(line).collect();
        let list = page("The files", &list, 1, usize::MAX).unwrap_or_default();
        let why = format!("There is no file with that name. {list}");
        return Err(HostError::new(NOT_FOUND, why));
    };
    page(&file.name, &text, from, lines).map_err(ended)
}
