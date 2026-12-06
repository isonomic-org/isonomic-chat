// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fake client tool: adds a note to the app's document, a list of
//! strings the test reads.

use conversation_model::ToolUse;
use conversation_model::schema::{
    Block, Concurrency, Effect, ErrorInfo, ToolKind, ToolSpec, Value,
};
use conversation_ui::{ClientOutcome, ClientTool, ConversationCopy, ToolBinding, ToolRow};
use futures::FutureExt as _;
use futures::future::LocalBoxFuture;
use std::cell::RefCell;
use std::rc::Rc;

/// The fake client tool: adds a note to the app's document.
pub struct AddNote {
    pub notes: Rc<RefCell<Vec<String>>>,
    pub effects: Vec<Effect>,
}

impl ToolBinding for AddNote {
    fn name(&self) -> &'static str {
        "add_note"
    }

    fn row(&self, call: &ToolUse, _: &ConversationCopy) -> ToolRow {
        ToolRow {
            label: "Add note".into(),
            target: call
                .input
                .get("text")
                .and_then(Value::as_str)
                .map(|t| t.to_owned().into()),
            open_on_error: true,
        }
    }
}

impl ClientTool for AddNote {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "add_note".into(),
            description: "Add a note to the open document.".into(),
            input_schema: serde_json::from_str(
                r#"{"type":"object","properties":{"text":{"type":"string"}},"required":["text"]}"#,
            )
            .expect("json"),
            kind: ToolKind::Client,
            effects: self.effects.clone(),
            concurrency: Concurrency::Serial,
            scope: None,
        }
    }

    fn run(&self, call: &ToolUse) -> LocalBoxFuture<'static, ClientOutcome> {
        let outcome = match call.input.get("text").and_then(Value::as_str) {
            Some(text) => {
                self.notes.borrow_mut().push(text.to_owned());
                Ok(vec![Block::text(format!("Added \"{text}\"."))])
            }
            None => Err(ErrorInfo::new("tool.bad_input", "No text to add.")),
        };
        futures::future::ready(outcome).boxed_local()
    }
}
