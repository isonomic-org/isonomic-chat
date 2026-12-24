// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tool a model reads a place's files with. It touches nothing else, so
//! it declares no effects and runs without asking.

use super::page::page;
use super::{Library, line};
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

async fn read(library: &Library, session: SessionId, call: &ToolUse) -> Result<String, HostError> {
    let count = |key: &str, none: usize| {
        let given = number(call, key)?;
        Ok(given.map_or(none, |n| usize::try_from(n).unwrap_or(usize::MAX)))
    };
    let (from, lines) = (count("from_line", 1)?, count("lines", usize::MAX)?);
    let none = || HostError::new(NOT_FOUND, "No files are kept for this conversation.");
    let place = (library.place_of)(session).await?.ok_or_else(none)?;
    let files = library.store.files(&place).await?;
    if files.is_empty() {
        return Err(none());
    }
    let ended = |of: usize| HostError::new(BAD_INPUT, format!("It ends at line {of}."));
    let asked = call.input_text_field("name").unwrap_or_default().trim();
    if asked.is_empty() {
        let list: String = files.iter().map(line).collect();
        return page("The files", &list, from, lines).map_err(ended);
    }
    let same = |name: &str| name.to_lowercase() == asked.to_lowercase();
    let found = files.iter().find(|file| same(&file.name));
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
