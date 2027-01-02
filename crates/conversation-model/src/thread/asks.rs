// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Questions and their answers, folded into their turn.

use crate::asks::ASK_TOOLS;
use crate::asks::{Ask, AskChoice, AskState, NoAnswer};
use crate::schema::{
    AnswerReason, Block, Event, QuestionId, SessionEvent, ToolKind, ToolOutcome, Value,
};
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
                no_answer: None,
            });
            true
        }
        Event::Answer(answer) => {
            let Some(ask) = turn.asks.iter_mut().find(|a| a.id == answer.question) else {
                return false;
            };
            // The first answer stands.
            if !ask.is_open() {
                return false;
            }
            let empty = answer.selected.is_empty()
                && answer.text.as_deref().is_none_or(|t| t.trim().is_empty());
            // Deny-safe: a skip, or an answer with nothing in it, is no
            // answer.
            (ask.state, ask.no_answer) = if answer.skipped {
                let why = match &answer.reason {
                    Some(AnswerReason::MovedOn) => NoAnswer::MovedOn,
                    _ => NoAnswer::Skipped,
                };
                (AskState::Unanswered, Some(why))
            } else if empty {
                (AskState::Unanswered, Some(NoAnswer::Withdrawn))
            } else {
                let state = AskState::Answered {
                    selected: answer.selected.clone(),
                    text: answer.text.clone(),
                };
                (state, None)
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
                no_answer: None,
            });
            true
        }
        // The engine refused the call before the person saw it: nothing was
        // asked.
        Event::ToolResult(result)
            if result
                .error
                .as_ref()
                .is_some_and(|error| REFUSED.contains(&error.code.as_str())) =>
        {
            let asked = turn.asks.len();
            turn.asks
                .retain(|ask| ask.call.as_ref() != Some(&result.call));
            turn.asks.len() != asked
        }
        Event::ToolResult(result) => {
            let Some(ask) = turn
                .asks
                .iter_mut()
                .find(|ask| ask.call.as_ref() == Some(&result.call))
            else {
                return false;
            };
            // A question's answer is its own event; its call's result only
            // says that none came in time.
            if ask.tool.is_none() {
                let expired = ask.is_open() && result.outcome == ToolOutcome::Timeout;
                if expired {
                    ask.state = AskState::Unanswered;
                    ask.no_answer = Some(NoAnswer::Expired);
                }
                return expired;
            }
            if !ask.is_open() {
                return false;
            }
            (ask.state, ask.no_answer) = given(&result.outcome, &result.content);
            true
        }
        _ => false,
    }
}

/// The errors of an ask the engine did not put to the person: an input it
/// could not take, or one more than a turn may ask.
const REFUSED: [&str; 2] = ["ask.invalid", "ask.limit"];

/// What an ask tool's result says the person gave: its values when they
/// answered; anything else, or anything unreadable, is no answer, with why.
fn given(outcome: &ToolOutcome, content: &[Block]) -> (AskState, Option<NoAnswer>) {
    let ok = *outcome == ToolOutcome::Ok;
    let answer = content.iter().find_map(|block| match block {
        Block::Json { value } => Some(value.clone()),
        Block::Text { text } => serde_json::from_str::<Value>(text).ok(),
        _ => None,
    });
    let answered = answer
        .as_ref()
        .and_then(|a| a.get("answered"))
        .is_some_and(|a| *a == Value::Bool(true));
    if let Some(values) = answer.as_ref().and_then(|a| a.get("values"))
        && ok
        && answered
    {
        return (AskState::Given(values.clone()), None);
    }
    let reason = answer
        .as_ref()
        .and_then(|a| a.get("reason"))
        .and_then(Value::as_str);
    let why = match (outcome, reason) {
        (ToolOutcome::Timeout, _) => NoAnswer::Expired,
        (ToolOutcome::Ok, Some("skipped")) => NoAnswer::Skipped,
        (ToolOutcome::Ok, Some("moved_on")) => NoAnswer::MovedOn,
        _ => NoAnswer::Withdrawn,
    };
    (AskState::Unanswered, Some(why))
}
