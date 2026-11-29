// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A reply's tool calls, one compact row each, and the approval a call
//! waits on: generic over every tool, whatever its name. The row names the
//! connection and the operation when the call's input carries them, and
//! folds open to the arguments and the result.

use conversation_model::schema::{ApprovalId, CallId, Decision, Effect, Remember, ToolOutcome};
use conversation_model::{Approval, Ask, AskState, ToolUse, Turn, pretty, summary_lines};
use std::rc::Rc;
use std::time::Duration;
use ui::extra::approval_card::{ApprovalCard, ApprovalRisk, ApprovalStatus};
use ui::extra::tool_call_card::{ToolCallCard, ToolCallStatus};
use ui::prelude::*;
use ui::{AnyElement, App, ElementId, SharedString, Window, div};

use crate::{ConversationCopy, metrics};

/// A handler for the person's answer to an approval.
pub(crate) type DecideHandler =
    Rc<dyn Fn(ApprovalId, Decision, Option<Remember>, &mut Window, &mut App)>;

/// The element id of a call's row.
pub fn tool_row_id(call: &CallId) -> ElementId {
    ElementId::Name(format!("tool-{}", call.as_str()).into())
}

/// The element id of an approval's card. Its buttons are its children
/// `"approve"` and `"deny"`.
pub fn approval_card_id(approval: &ApprovalId) -> ElementId {
    ElementId::Name(format!("approval-{}", approval.as_str()).into())
}

/// The rows of a turn's tool calls, each followed by the card of an
/// approval it waits on. `deciding` are the approvals whose answer is on
/// its way.
pub(crate) fn render_tools(
    turn: &Turn,
    registry: Option<&crate::ToolRegistry>,
    copy: &ConversationCopy,
    on_decide: Option<&DecideHandler>,
    deciding: &[ApprovalId],
) -> Vec<AnyElement> {
    let mut rows = Vec::new();
    // Display widgets are shown under the reply, never as a row.
    for tool in turn.tools.iter().filter(|tool| !tool.is_display()) {
        let approval = turn
            .approval_for(&tool.call)
            .filter(|a| a.is_pending() && turn.state.is_open());
        let element = match turn.ask_for(&tool.call) {
            Some(ask) => asked(tool, ask, turn.state.is_open(), copy).into_any_element(),
            None => row(
                tool,
                approval.is_some(),
                turn.state.is_open(),
                turn.approval_for(&tool.call),
                registry,
                copy,
            )
            .into_any_element(),
        };
        rows.push(element);
        if let Some(approval) = approval {
            let busy = deciding.contains(&approval.id);
            let element = if crate::permission::is_kit(approval) {
                crate::permission::prompt(Some(tool), approval, copy, on_decide).into_any_element()
            } else {
                card(tool, approval, copy, on_decide, busy).into_any_element()
            };
            rows.push(element);
        }
    }
    // An approval for no call of this turn, such as one the host asks
    // about the whole session.
    let orphans = turn.approvals.iter().filter(|a| {
        a.is_pending()
            && turn.state.is_open()
            && !turn.tools.iter().any(|t| a.call.as_ref() == Some(&t.call))
    });
    for approval in orphans {
        let busy = deciding.contains(&approval.id);
        let element = if crate::permission::is_kit(approval) {
            crate::permission::prompt(None, approval, copy, on_decide).into_any_element()
        } else {
            lone_card(approval, copy, on_decide, busy).into_any_element()
        };
        rows.push(element);
    }
    rows
}

/// The name a call goes by: its operation, else the tool's name.
fn name(tool: &ToolUse) -> String {
    tool.target().operation.unwrap_or_else(|| tool.tool.clone())
}

fn row(
    tool: &ToolUse,
    waiting: bool,
    open: bool,
    decided: Option<&Approval>,
    registry: Option<&crate::ToolRegistry>,
    copy: &ConversationCopy,
) -> impl IntoElement {
    let bound = registry.and_then(|registry| registry.row(tool, copy));
    // A kit call the person allowed says for how long.
    let allowed = decided
        .and_then(|approval| crate::permission::decided(approval, copy))
        .map(
            |how| match bound.as_ref().and_then(|row| row.target.clone()) {
                Some(target) => SharedString::from(format!("{target} · {how}")),
                None => how,
            },
        );
    let target = tool.target();
    let status = status(tool.outcome.as_ref(), open);
    let summary = match (&tool.outcome, target.connection) {
        (None, _) if waiting => Some(copy.tool_waiting.clone()),
        (Some(ToolOutcome::Denied), _) => Some(copy.tool_denied.clone()),
        (Some(ToolOutcome::Ok), _) if allowed.is_some() => allowed.clone(),
        (Some(ToolOutcome::Cancelled), _) => Some(copy.tool_stopped.clone()),
        _ if bound.is_some() => bound.as_ref().and_then(|row| row.target.clone()),
        (_, Some(connection)) => Some(SharedString::from(connection)),
        _ => None,
    };
    // An ended turn brings no result: say so after what the row names.
    let summary = match summary {
        _ if tool.outcome.is_some() || open || waiting => summary,
        Some(target) => Some(format!("{target} · {}", copy.tool_no_result).into()),
        None => Some(copy.tool_no_result.clone()),
    };
    let label = match &bound {
        Some(row) => row.label.clone(),
        None => SharedString::from(name(tool)),
    };
    let mut card = ToolCallCard::new(tool_row_id(&tool.call), label, status)
        // Arguments and results stay folded until the person opens them,
        // a failed call too, unless its binding shows a refusal at once.
        .open_on_error(bound.as_ref().is_some_and(|row| row.open_on_error))
        .arguments(match tool.input_raw.clone() {
            Some(raw) => raw,
            None => pretty(&target.arguments),
        });
    if let Some(summary) = summary {
        card = card.summary(summary);
    }
    if let Some(ms) = tool.duration_ms {
        card = card.duration(Duration::from_millis(ms));
    }
    if !tool.output.is_empty() {
        card = if tool.failed() {
            card.error(tool.output.clone())
        } else {
            card.result(tool.output.clone())
        };
    }
    div().w_full().child(card)
}

/// The row of a call that asked the person something: the question, and
/// under it their answer, or that none came. A question still open when its
/// turn has ended will get no answer.
fn asked(tool: &ToolUse, ask: &Ask, open: bool, copy: &ConversationCopy) -> impl IntoElement {
    let (status, summary) = match &ask.state {
        AskState::Open if open => (ToolCallStatus::Running, copy.waiting_answer.clone()),
        AskState::Open => (ToolCallStatus::Success, copy.not_answered.clone()),
        AskState::Answered { .. } | AskState::Given(_) => (
            ToolCallStatus::Success,
            SharedString::from(ask.answer_text().unwrap_or_default()),
        ),
        AskState::Unanswered => (ToolCallStatus::Success, copy.not_answered.clone()),
    };
    let mut card = ToolCallCard::new(tool_row_id(&tool.call), ask.prompt.clone(), status)
        .open_on_error(false)
        .summary(summary)
        .arguments(pretty(&tool.target().arguments));
    if let Some(ms) = tool.duration_ms {
        card = card.duration(Duration::from_millis(ms));
    }
    div().w_full().child(card)
}

/// How risky an approval is, from the effects at stake.
fn risk(effects: &[Effect]) -> ApprovalRisk {
    if effects.contains(&Effect::ExecutesCode) {
        ApprovalRisk::High
    } else if effects.contains(&Effect::ActsOutward) {
        ApprovalRisk::Medium
    } else {
        ApprovalRisk::Low
    }
}

/// The card for an approval a call waits on: which connection, which
/// operation, and its arguments, one per line.
fn card(
    tool: &ToolUse,
    approval: &Approval,
    copy: &ConversationCopy,
    on_decide: Option<&DecideHandler>,
    busy: bool,
) -> impl IntoElement {
    let target = tool.target();
    let mut card = base(
        approval,
        copy.approve_title(&name(tool)),
        copy,
        on_decide,
        busy,
    );
    if let Some(connection) = target.connection {
        card = card.detail(copy.approval_app.clone(), connection);
    }
    card = card.detail(copy.approval_tool.clone(), name(tool));
    for (field, value) in summary_lines(&target.arguments) {
        card = card.detail(field, metrics::clip(&value));
    }
    div().w_full().child(card)
}

/// The card for an approval that gates no call: the host's words alone.
fn lone_card(
    approval: &Approval,
    copy: &ConversationCopy,
    on_decide: Option<&DecideHandler>,
    busy: bool,
) -> impl IntoElement {
    let title = copy.approval_lone.clone();
    let card =
        base(approval, title, copy, on_decide, busy).description(metrics::clip(&approval.summary));
    div().w_full().child(card)
}

fn base(
    approval: &Approval,
    title: SharedString,
    copy: &ConversationCopy,
    on_decide: Option<&DecideHandler>,
    busy: bool,
) -> ApprovalCard {
    let mut card = ApprovalCard::new(approval_card_id(&approval.id), title)
        .risk(risk(&approval.effects))
        // Held at pending: the card goes when the host records the answer,
        // and comes back if the answer could not be sent.
        .status(ApprovalStatus::Pending)
        .busy(busy)
        .allow_always(false)
        .approve_label(copy.allow.clone())
        .deny_label(copy.deny.clone());
    if let Some(on_decide) = on_decide {
        let (allow, deny) = (on_decide.clone(), on_decide.clone());
        let (a, d) = (approval.id.clone(), approval.id.clone());
        card = card
            .on_approve(move |_, window, cx| allow(a.clone(), Decision::Allow, None, window, cx))
            // Deny, Escape and an expired request all deny.
            .on_deny(move |_, window, cx| deny(d.clone(), Decision::Deny, None, window, cx));
    }
    card
}

/// A call's state on its card. A call with no result is running only while
/// its turn is open: once the turn has ended no result will come, so it
/// shows as failed rather than running for good.
fn status(outcome: Option<&ToolOutcome>, open: bool) -> ToolCallStatus {
    match outcome {
        None if open => ToolCallStatus::Running,
        None => ToolCallStatus::Failed,
        Some(ToolOutcome::Ok) => ToolCallStatus::Success,
        Some(_) => ToolCallStatus::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_without_a_result_runs_only_while_its_turn_is_open() {
        assert!(matches!(status(None, true), ToolCallStatus::Running));
        assert!(matches!(status(None, false), ToolCallStatus::Failed));
        assert!(matches!(
            status(Some(&ToolOutcome::Ok), false),
            ToolCallStatus::Success
        ));
        assert!(matches!(
            status(Some(&ToolOutcome::Denied), true),
            ToolCallStatus::Failed
        ));
    }
}
