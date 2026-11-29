// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Questions and their answers, folded into their turn.

use crate::asks::ASK_TOOLS;
use crate::asks::{Ask, AskChoice, AskState};
use crate::schema::{Block, Event, QuestionId, SessionEvent, ToolKind, ToolOutcome, Value};
use crate::turn::Turn;

/// Fold a question or answer event into its turn. Returns whether the turn
/// changed.
pub(super) fn fold(turn: &mut Turn, event: &SessionEvent) -> bool {
    match &event.event {
        Event::Question(question) => {
            if turn.asks.iter().any(|ask| ask.id == question.question) {
                return false;
            }
            turn.asks.push(Ask {
                id: question.question.clone(),
                call: question.call.clone(),
                tool: None,
                input: Value::Null,
                prompt: question.prompt.clone(),
                choices: question
                    .options
                    .iter()
                    .map(|choice| AskChoice {
                        id: choice.id.clone(),
                        label: choice.label.clone(),
                    })
                    .collect(),
                multiple: question.multiple,
                free_text: question.free_text,
                state: AskState::Open,
            });
            true
        }
        Event::Answer(answer) => {
            let Some(ask) = turn.asks.iter_mut().find(|a| a.id == answer.question) else {
                return false;
            };
            let empty = answer.selected.is_empty()
                && answer.text.as_deref().is_none_or(|t| t.trim().is_empty());
            // Deny-safe: a skip, or an answer with nothing in it, is no
            // answer.
            ask.state = if answer.skipped || empty {
                AskState::Unanswered
            } else {
                AskState::Answered {
                    selected: answer.selected.clone(),
                    text: answer.text.clone(),
                }
            };
            true
        }
        // A call to an ask tool the app runs: the person answers through
        // its component, and the app returns the answer as its result.
        Event::ToolCall(call)
            if call.kind == ToolKind::Client && ASK_TOOLS.contains(&call.tool.as_str()) =>
        {
            let id = QuestionId::new(call.call.as_str());
            if turn.asks.iter().any(|ask| ask.id == id) {
                return false;
            }
            let prompt = ["title", "label"]
                .iter()
                .find_map(|key| call.input.get(key).and_then(Value::as_str))
                .unwrap_or(call.tool.as_str())
                .to_owned();
            turn.asks.push(Ask {
                id,
                call: Some(call.call.clone()),
                tool: Some(call.tool.clone()),
                input: call.input.clone(),
                prompt,
                choices: Vec::new(),
                multiple: false,
                free_text: false,
                state: AskState::Open,
            });
            true
        }
        Event::ToolResult(result) => {
            let Some(ask) = turn
                .asks
                .iter_mut()
                .find(|ask| ask.tool.is_some() && ask.call.as_ref() == Some(&result.call))
            else {
                return false;
            };
            ask.state = given(result.outcome == ToolOutcome::Ok, &result.content);
            true
        }
        _ => false,
    }
}

/// What an ask tool's result says the person gave: its values when they
/// answered; anything else, or anything unreadable, is no answer.
fn given(ok: bool, content: &[Block]) -> AskState {
    let answer = content.iter().find_map(|block| match block {
        Block::Json { value } => Some(value.clone()),
        Block::Text { text } => serde_json::from_str::<Value>(text).ok(),
        _ => None,
    });
    let answered = answer
        .as_ref()
        .and_then(|a| a.get("answered"))
        .is_some_and(|a| *a == Value::Bool(true));
    match answer.as_ref().and_then(|a| a.get("values")) {
        Some(values) if ok && answered => AskState::Given(values.clone()),
        _ => AskState::Unanswered,
    }
}
