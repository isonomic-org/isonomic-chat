// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tools a reply used and the approvals they waited on, as a view shows
//! them: generic over every tool, whatever its name.

use crate::schema::access::{PreviewItem, Scope};
use crate::schema::{
    ApprovalId, Basis, Block, CallId, Confirm, Decision, DisplayOutcome, Effect, Remember,
    ToolKind, ToolOutcome, Value,
};

/// Input keys that name the connection a call goes through, best first.
const CONNECTION_KEYS: [&str; 5] = ["connection_label", "label", "connection", "app", "server"];
/// Input keys that name the operation a call runs, best first.
const OPERATION_KEYS: [&str; 4] = ["operation", "op", "action", "method"];
/// Input keys that hold the operation's own arguments, best first.
const ARGUMENT_KEYS: [&str; 4] = ["input", "arguments", "args", "params"];

/// A tool the reply used.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolUse {
    /// The call.
    pub call: CallId,
    /// The tool's name.
    pub tool: String,
    /// Where it runs: engine, client, cell or display.
    pub kind: ToolKind,
    /// The input, parsed; `Null` when it did not parse.
    pub input: Value,
    /// The model's raw input, only when it did not parse.
    pub input_raw: Option<String>,
    /// The tool's declared effects.
    pub effects: Vec<Effect>,
    /// How it ended; `None` while it runs or waits.
    pub outcome: Option<ToolOutcome>,
    /// What it returned, or the readable reason it failed or was denied.
    pub output: String,
    /// When the call was made, in milliseconds since the epoch.
    pub started_at: u64,
    /// How long it ran, once it ended.
    pub duration_ms: Option<u64>,
    /// For a display call: what the host made of it (shown, retry or
    /// fallback), once it ended.
    pub display: Option<DisplayOutcome>,
    /// Structured facts the host gave with the result, for the view: the
    /// scope, the backend, the path, an exit code. Never the model's.
    pub meta: Option<Value>,
    /// The code of the error it ended with, such as `display.limit`.
    pub error_code: Option<String>,
}

/// Where a call goes and what it asks, read from its input when the input
/// carries them.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    /// The connection's label or handle.
    pub connection: Option<String>,
    /// The operation run through it.
    pub operation: Option<String>,
    /// The arguments: the operation's own, or the whole input.
    pub arguments: Value,
}

impl ToolUse {
    /// Where the call goes, from its input.
    pub fn target(&self) -> Target {
        let Value::Object(fields) = &self.input else {
            return Target {
                connection: None,
                operation: None,
                arguments: self.input.clone(),
            };
        };
        let text = |keys: &[&str]| {
            keys.iter().find_map(|key| match fields.get(*key) {
                Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_owned()),
                _ => None,
            })
        };
        let (connection, operation) = (text(&CONNECTION_KEYS), text(&OPERATION_KEYS));
        let nested = ARGUMENT_KEYS
            .iter()
            .find_map(|key| fields.get(*key))
            .cloned();
        let arguments = match nested {
            Some(arguments) if connection.is_some() || operation.is_some() => arguments,
            _ => self.input.clone(),
        };
        Target {
            connection,
            operation,
            arguments,
        }
    }

    /// The input as the person reads it: laid-out JSON, or the raw text the
    /// model wrote when it did not parse.
    pub fn input_text(&self) -> String {
        match &self.input_raw {
            Some(raw) => raw.clone(),
            None => pretty(&self.input),
        }
    }

    /// Whether it is a display widget: shown under the reply, never as a
    /// tool row.
    pub fn is_display(&self) -> bool {
        self.kind == ToolKind::Display
    }

    /// Whether it ended without a result: failed, denied, timed out or
    /// stopped.
    pub fn failed(&self) -> bool {
        self.outcome
            .as_ref()
            .is_some_and(|outcome| *outcome != ToolOutcome::Ok)
    }
}

/// The arguments of a call, short, on one line per field: `name: value`.
/// Nested values are written as compact JSON.
pub fn summary_lines(arguments: &Value) -> Vec<(String, String)> {
    match arguments {
        Value::Null => Vec::new(),
        Value::Object(fields) => fields
            .iter()
            .map(|(key, value)| (key.clone(), scalar(value)))
            .collect(),
        other => vec![(String::new(), scalar(other))],
    }
}

fn scalar(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// A value as laid-out JSON.
pub fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

/// An approval the host asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Approval {
    /// The approval.
    pub id: ApprovalId,
    /// The call it gates, if any.
    pub call: Option<CallId>,
    /// What will happen, in the host's words.
    pub summary: String,
    /// The effects at stake.
    pub effects: Vec<Effect>,
    /// What the call would touch: a linked folder, a site, an app.
    pub scope: Option<Scope>,
    /// What the person should see before deciding: a command, a diff.
    pub preview: Vec<PreviewItem>,
    /// Whether what it does can be undone.
    pub reversible: Option<bool>,
    /// How long an allow may be remembered; `None` means once only.
    pub remember: Option<Remember>,
    /// How it was decided; `None` while it waits.
    pub decision: Option<(Decision, Basis)>,
    /// How long the person let an allow stand, once decided.
    pub remembered: Option<Remember>,
    /// How the host asks the person to confirm it; `None` is a click.
    pub confirm: Option<Confirm>,
    /// For a batch: every call this one decision covers, in order, its
    /// `call` first. Empty for an approval of one call.
    pub calls: Vec<CallId>,
}

impl Approval {
    /// Whether it still waits for an answer.
    pub fn is_pending(&self) -> bool {
        self.decision.is_none()
    }

    /// Whether it was allowed. Anything but a clear allow is a denial.
    pub fn allowed(&self) -> bool {
        matches!(self.decision, Some((Decision::Allow, _)))
    }

    /// Whether the person must type the confirmation, not only click.
    /// A way of confirming from a newer revision is taken as typed: the
    /// stricter of the two.
    pub fn typed(&self) -> bool {
        self.confirm.as_ref().is_some_and(|c| *c != Confirm::Click)
    }

    /// Whether one decision covers several calls.
    pub fn is_batch(&self) -> bool {
        self.calls.len() > 1
    }

    /// Whether it gates `call`: its own, or one of its batch.
    pub fn covers(&self, call: &CallId) -> bool {
        self.call.as_ref() == Some(call) || self.calls.contains(call)
    }
}

/// The text of a result's content: its text blocks, and any structured data
/// as JSON.
pub(crate) fn output_of(content: &[Block]) -> String {
    content
        .iter()
        .filter_map(|block| match block {
            Block::Text { text } => Some(text.clone()),
            Block::Json { value } => Some(pretty(value)),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

impl ToolUse {
    /// A text field of the result's meta, such as `path` or `scope`.
    pub fn meta_text(&self, key: &str) -> Option<&str> {
        self.meta.as_ref()?.get(key)?.as_str()
    }

    /// A text field of the input, such as `path` or `query`.
    pub fn input_text_field(&self, key: &str) -> Option<&str> {
        self.input.get(key)?.as_str()
    }
}
