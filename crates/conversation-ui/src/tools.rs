// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A reply's tool calls, one compact row each, and the approval a call
//! waits on: generic over every tool, whatever its name. The row names the
//! connection and the operation when the call's input carries them, and
//! folds open to the arguments and the result.

use conversation_model::schema::{ApprovalId, CallId, Decision, Effect, Remember, ToolOutcome};
use conversation_model::{Approval, Ask, InstanceState, ToolUse, Turn, pretty, summary_lines};
use std::rc::Rc;
use std::time::Duration;
use ui::component::alert::Alert;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::{Sizable as _, v_flex};
use ui::extra::approval_card::{ApprovalCard, ApprovalRisk, ApprovalStatus};
use ui::extra::tool_call_card::{ToolCallCard, ToolCallStatus};
use ui::prelude::*;
use ui::{AnyElement, App, ElementId, SharedString, TestSupportExt as _, Window, div};

use crate::{ConversationCopy, metrics};

/// A handler for the person's answer to an approval: allow or deny, and
/// how long an allow may stand.
pub type DecideHandler = Rc<dyn Fn(ApprovalId, Decision, Option<Remember>, &mut Window, &mut App)>;

/// The element id of a call's row.
pub fn tool_row_id(call: &CallId) -> ElementId {
    ElementId::Name(format!("tool-{}", call.as_str()).into())
}

/// The element id of an approval's card. Its buttons are its children
/// `"approve"` and `"deny"`.
pub fn approval_card_id(approval: &ApprovalId) -> ElementId {
    ElementId::Name(format!("approval-{}", approval.as_str()).into())
}

/// The element id of the line above an approval's card that says why its
/// last answer did not go.
pub fn approval_refused_id(approval: &ApprovalId) -> ElementId {
    ElementId::Name(format!("approval-refused-{}", approval.as_str()).into())
}

/// A handler for the person opening or closing a call's detail.
pub(crate) type DetailHandler = Rc<dyn Fn(CallId, &mut Window, &mut App)>;

/// What a turn's tool rows need besides the turn.
pub(crate) struct ToolControls<'a> {
    pub(crate) registry: Option<&'a crate::ToolRegistry>,
    pub(crate) gates: &'a crate::GateRegistry,
    pub(crate) on_decide: Option<&'a DecideHandler>,
    /// Approvals whose answer is on its way.
    pub(crate) deciding: &'a [ApprovalId],
    /// Approvals whose last answer did not go, each with why.
    pub(crate) refused: &'a [crate::view::RefusedDecision],
    /// Open or close a call's detail beside or over the conversation;
    /// `None` when the layout has no room, and the detail shows in the
    /// turn.
    pub(crate) on_detail: Option<&'a DetailHandler>,
    /// The call whose detail is open.
    pub(crate) opened: Option<&'a CallId>,
    /// The gate the dock points to, to frame its card.
    pub(crate) spot: Option<&'a crate::view::pointer::GateSpot>,
    /// The typed confirm dialogs the view made, by the gate they answer.
    pub(crate) typed: Option<&'a crate::view::TypedDialogs>,
}

/// The rows of a turn's tool calls, each followed by the card of a gate
/// it waits on and the surfaces its binding draws.
pub(crate) fn render_tools(
    turn: &Turn,
    copy: &ConversationCopy,
    controls: &ToolControls,
    app: &App,
) -> Vec<AnyElement> {
    let registry = controls.registry;
    let mut rows = Vec::new();
    // Display widgets are shown under the reply, never as a row. A question
    // the person never saw has none either.
    let shown = |tool: &&ToolUse| !tool.is_display() && !turn.never_asked(tool);
    for tool in turn.tools.iter().filter(shown) {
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
        // A batch's card goes once, after the first call it covers.
        if let Some(approval) = approval.filter(|a| a.call.as_ref() == Some(&tool.call)) {
            let cx = gate_context(turn, approval, copy, controls);
            rows.push(framed(
                controls,
                approval,
                controls.gates.render(Some(tool), approval, &cx, app),
            ));
        }
        rows.extend(surfaces(tool, copy, controls, app));
    }
    // An approval for no call of this turn, such as one the host asks
    // about the whole session.
    let orphans = turn.approvals.iter().filter(|a| {
        a.is_pending()
            && turn.state.is_open()
            && !turn.tools.iter().any(|t| a.call.as_ref() == Some(&t.call))
    });
    for approval in orphans {
        let cx = gate_context(turn, approval, copy, controls);
        rows.push(framed(
            controls,
            approval,
            controls.gates.render(None, approval, &cx, app),
        ));
    }
    rows
}

/// A gate's card, in the frame the dock's pointer leads to if it is the
/// one pointed to. Above it, why the last answer did not go, if it was
/// refused.
fn framed(controls: &ToolControls, approval: &Approval, card: AnyElement) -> AnyElement {
    // Inside the typed gate's wrap, which has to see a repeated key first.
    let card = crate::view::one_press(div())
        .w_full()
        .child(card)
        .into_any_element();
    let card = match controls.typed {
        Some(typed) => typed.wrap(&approval.id, card),
        None => card,
    };
    let refused = controls.refused.iter().find(|(id, _)| *id == approval.id);
    let card = match refused {
        Some((_, reason)) => v_flex()
            .w_full()
            .gap_2()
            .child(
                div()
                    .id(approval_refused_id(&approval.id))
                    .child(Alert::error("reason", reason.clone()))
                    .test_support(),
            )
            .child(card)
            .into_any_element(),
        None => card,
    };
    match controls.spot {
        Some(spot) => spot.frame(&approval.id, card),
        None => card,
    }
}

/// What a gate's card is given: where the answer goes, whether it is on
/// its way, its typed confirm dialog and the calls a batch covers.
fn gate_context<'a>(
    turn: &'a Turn,
    approval: &Approval,
    copy: &'a ConversationCopy,
    controls: &ToolControls<'a>,
) -> crate::gates::GateContext<'a> {
    crate::gates::GateContext {
        copy,
        on_decide: controls.on_decide,
        busy: controls.deciding.contains(&approval.id),
        typed: controls.typed.and_then(|typed| typed.get(&approval.id)),
        batch: covered(turn, approval),
    }
}

/// The calls of a turn an approval covers, in its order. Only a batch
/// covers more than its own.
pub(crate) fn covered<'a>(turn: &'a Turn, approval: &Approval) -> Vec<&'a ToolUse> {
    let ids: Vec<&CallId> = match approval.is_batch() {
        true => approval.calls.iter().collect(),
        false => approval.call.iter().collect(),
    };
    ids.into_iter()
        .filter_map(|id| turn.tools.iter().find(|tool| &tool.call == id))
        .collect()
}

/// The surfaces a call's binding draws under its row: live output while
/// it runs, its result once it ended, and its detail when the layout has
/// no room beside the conversation.
fn surfaces(
    tool: &ToolUse,
    copy: &ConversationCopy,
    controls: &ToolControls,
    app: &App,
) -> Vec<AnyElement> {
    use crate::ToolSurface;
    let Some(registry) = controls.registry else {
        return Vec::new();
    };
    let running = if tool.outcome.is_none() {
        ToolSurface::Output
    } else {
        ToolSurface::Result
    };
    let mut shown = vec![running];
    if controls.on_detail.is_none() {
        shown.push(ToolSurface::Detail);
    }
    let mut elements: Vec<AnyElement> = shown
        .into_iter()
        .filter_map(|surface| {
            let element = registry.surface(surface, tool, copy, app)?;
            let frame = div()
                .id(crate::surface_id(&tool.call, surface))
                .w_full()
                .min_w_0()
                .child(element)
                .test_support();
            Some(frame.into_any_element())
        })
        .collect();
    // A detail opens beside or over the conversation only when the person
    // asks for it.
    let detail = controls
        .on_detail
        .filter(|_| registry.offers(ToolSurface::Detail, tool));
    if let Some(on_detail) = detail.cloned() {
        let label = if controls.opened == Some(&tool.call) {
            copy.close_detail.clone()
        } else {
            copy.open_detail.clone()
        };
        let call = tool.call.clone();
        let button = Button::new(detail_button_id(&tool.call))
            .ghost()
            .small()
            .label(label)
            .on_click(move |_, window, cx| on_detail(call.clone(), window, cx));
        elements.push(div().w_full().flex().child(button).into_any_element());
    }
    elements
}

/// The name a call goes by: its operation, else the tool's name.
pub(crate) fn call_name(tool: &ToolUse) -> String {
    name(tool)
}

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
        // The bar already names the wait. Keep the destination beside
        // the action on a single connected call.
        (None, Some(connection)) if waiting => Some(connection.into()),
        (None, _) if waiting => Some(copy.tool_waiting.clone()),
        (Some(ToolOutcome::Denied), _) => {
            // Keep the target in the accessible name alongside the outcome.
            Some(match bound.as_ref().and_then(|row| row.target.as_ref()) {
                Some(target) => format!("{target} · {}", copy.tool_denied).into(),
                None => copy.tool_denied.clone(),
            })
        }
        (Some(ToolOutcome::Ok), _) if allowed.is_some() => allowed.clone(),
        (Some(ToolOutcome::Cancelled), _) => Some(copy.tool_stopped.clone()),
        (Some(ToolOutcome::Timeout), _) => Some(copy.tool_timed_out.clone()),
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
        None => SharedString::from(crate::plain::label(&name(tool))),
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

/// The element id of the button that opens a call's detail.
pub fn detail_button_id(call: &CallId) -> ElementId {
    ElementId::Name(format!("tool-open-{}", call.as_str()).into())
}

/// The row of a call that asked the person something, frozen once it is
/// settled: the question, and under it their answer, or why none came. An
/// ask whose turn ended unanswered will get no answer.
fn asked(tool: &ToolUse, ask: &Ask, open: bool, copy: &ConversationCopy) -> impl IntoElement {
    let summary = match ask.instance(open) {
        InstanceState::Open => copy.waiting_answer.clone(),
        InstanceState::Answered => SharedString::from(ask.answer_text().unwrap_or_default()),
        InstanceState::Skipped => copy.ask_skipped.clone(),
        InstanceState::MovedOn => copy.ask_moved_on.clone(),
        InstanceState::Expired => copy.ask_expired.clone(),
        _ => copy.not_answered.clone(),
    };
    let status = if ask.instance(open).takes_input() {
        ToolCallStatus::Running
    } else {
        ToolCallStatus::Success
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
pub(crate) fn card(
    tool: &ToolUse,
    approval: &Approval,
    copy: &ConversationCopy,
    on_decide: Option<&DecideHandler>,
    busy: bool,
) -> impl IntoElement {
    let target = tool.target();
    let mut card = base(
        approval,
        copy.approve_title(&crate::plain::phrase(&name(tool))),
        copy,
        on_decide,
        busy,
    );
    if crate::permission::move_paths(tool).is_some() {
        card = card.icon(ui::component::IconName::Folder);
    }
    if let Some(connection) = target.connection {
        card = card.detail(copy.approval_app.clone(), connection);
    }
    card = card.detail(copy.approval_tool.clone(), crate::plain::label(&name(tool)));
    for (field, value) in summary_lines(&target.arguments) {
        card = card.detail(crate::plain::label(&field), metrics::clip(&value));
    }
    div().w_full().child(card)
}

/// The card for one decision over several calls to `name`, as a person
/// reads it ([`crate::plain::phrase`]): the host's
/// words, and one line for each call it covers that the turn recorded.
pub(crate) fn batch_card(
    approval: &Approval,
    name: &str,
    calls: &[&ToolUse],
    copy: &ConversationCopy,
    on_decide: Option<&DecideHandler>,
    busy: bool,
) -> impl IntoElement {
    let count = approval.calls.len().max(calls.len());
    let mut card = base(
        approval,
        copy.batch_title(count, name),
        copy,
        on_decide,
        busy,
    )
    .description(metrics::clip(&approval.summary));
    for (n, call) in calls.iter().enumerate() {
        card = card.detail(copy.batch_call(n + 1), crate::gates::arguments(call));
    }
    div().w_full().child(card)
}

/// The card for an approval that gates no call: the host's words alone.
pub(crate) fn lone_card(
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
        // A call that can't be taken back says so in words (#133).
        .irreversible(approval.reversible == Some(false))
        // A view only read shows what was asked, without buttons.
        .read_only(on_decide.is_none())
        // Held at pending: the card goes when the host records the answer,
        // and comes back if the answer could not be sent.
        .status(ApprovalStatus::Pending)
        .busy(busy)
        .allow_always(false)
        // The kit's approve button: at its own width, at the row's start.
        .split_approve(true)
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
