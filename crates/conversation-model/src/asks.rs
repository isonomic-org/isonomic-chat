// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the model asked the person, and how they answered: generic over
//! every ask, whatever component shows it.

use crate::schema::{CallId, QuestionId, Value};

/// The ask tools an app may register: the model asks through a component
/// and the app returns the person's answer as the call's result.
pub const ASK_TOOLS: [&str; 6] = [
    "ask_form",
    "ask_decisions",
    "ask_time_slot",
    "ask_period",
    "ask_amount",
    "ask_review",
];

/// One choice a question offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskChoice {
    /// Its id, sent back when picked.
    pub id: String,
    /// Its words.
    pub label: String,
}

/// Where an ask stands.
#[derive(Clone, Debug, PartialEq)]
pub enum AskState {
    /// It waits for the person.
    Open,
    /// The person answered an ask tool: its values, as the app returned
    /// them.
    Given(Value),
    /// The person answered.
    Answered {
        /// The choices picked, by id.
        selected: Vec<String>,
        /// Their own words.
        text: Option<String>,
    },
    /// The person did not answer: they skipped it, or moved on.
    Unanswered,
}

/// Why an ask got no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NoAnswer {
    /// The person chose to skip it.
    Skipped,
    /// The person sent a new message instead.
    MovedOn,
    /// No one answered in time.
    Expired,
    /// The run was stopped, or the answer was unreadable or empty.
    Withdrawn,
}

/// A question the model asked the person: an `ask_user` question, or a
/// call to an ask tool.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    /// The question; for an ask tool, its call's id.
    pub id: QuestionId,
    /// The tool call that asked it, if any.
    pub call: Option<CallId>,
    /// For an ask tool, its name (`ask_form`, ...); `None` for a question.
    pub tool: Option<String>,
    /// For an ask tool, its input.
    pub input: Value,
    /// What is asked.
    pub prompt: String,
    /// The choices, if any.
    pub choices: Vec<AskChoice>,
    /// Whether more than one choice may be picked.
    pub multiple: bool,
    /// Whether an answer in the person's own words is welcome.
    pub free_text: bool,
    /// Where it stands.
    pub state: AskState,
    /// Why it got no answer, once it is [`AskState::Unanswered`].
    pub no_answer: Option<NoAnswer>,
}

impl Ask {
    /// Whether it still waits for the person.
    pub fn is_open(&self) -> bool {
        self.state == AskState::Open
    }

    /// The answer as the person reads it: the picked choices' words, then
    /// their own words; `None` while open or unanswered.
    pub fn answer_text(&self) -> Option<String> {
        if let AskState::Given(values) = &self.state {
            return Some(given_text(values));
        }
        let AskState::Answered { selected, text } = &self.state else {
            return None;
        };
        let mut parts: Vec<String> = selected
            .iter()
            .map(|id| {
                self.choices
                    .iter()
                    .find(|choice| &choice.id == id)
                    .map_or_else(|| id.clone(), |choice| choice.label.clone())
            })
            .collect();
        parts.extend(
            text.iter()
                .map(|t| t.trim().to_owned())
                .filter(|t| !t.is_empty()),
        );
        Some(parts.join(", "))
    }
}

/// An ask tool's values as the person reads them: `name: value`, joined.
fn given_text(values: &Value) -> String {
    let Value::Object(fields) = values else {
        return String::new();
    };
    fields
        .iter()
        .map(|(key, value)| match value {
            Value::String(text) => format!("{key}: {text}"),
            other => format!(
                "{key}: {}",
                serde_json::to_string(other).unwrap_or_default()
            ),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The person's reply to an ask. Nothing is ever sent without their input.
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    /// They answered: the choices picked, by id, and their own words.
    Answered {
        /// The choices picked.
        selected: Vec<String>,
        /// Their own words.
        text: Option<String>,
    },
    /// They chose to skip it.
    Skipped,
    /// They sent a new message instead.
    MovedOn,
    /// They answered an ask tool: its values by name.
    Given(Value),
}

impl Reply {
    /// The answer an ask tool returns, in the envelope every ask's answer
    /// schema shares; `None` for a reply that only a question takes.
    pub fn envelope(&self) -> Option<Value> {
        let reason = |why: &str| {
            Value::object([
                ("answered", Value::Bool(false)),
                ("reason", Value::String(why.to_owned())),
            ])
        };
        match self {
            Reply::Given(values) => Some(Value::object([
                ("answered", Value::Bool(true)),
                ("values", values.clone()),
            ])),
            Reply::Skipped => Some(reason("skipped")),
            Reply::MovedOn => Some(reason("moved_on")),
            Reply::Answered { .. } => None,
        }
    }
}
