// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! One approval over several calls: one card, drawn once after the first
//! call it covers and listing each, decided once whether allowed or
//! denied, and found for every call it covers.

extern crate ui as gpui;

#[path = "agentic/harness.rs"]
mod harness;

use conversation_host::{ScriptedReply, ScriptedTool};
use conversation_model::schema::{Basis, Decision, ToolOutcome};
use conversation_model::{Approval, ToolUse, TurnState};
use conversation_ui::{
    ApprovalGate, GateBinding, GateContext, GateRegistry, GateShape, approval_card_id, tool_row_id,
};
use harness::{Harness, json, open, part};
use std::cell::RefCell;
use std::rc::Rc;
use ui::test::TestWindowExt as _;
use ui::{IntoElement as _, TestAppContext};

fn email(to: &str) -> ScriptedTool {
    ScriptedTool::new(
        "send_email",
        json(&format!(r#"{{"to":"{to}","subject":"Friday"}}"#)),
        format!("Sent to {to}."),
    )
    .asking("3 calls to send_email")
}

/// Ask to send three emails at once; the approval they wait on.
fn asked(h: &Harness, cx: &mut TestAppContext) -> Approval {
    let batch = email("sam").batched(vec![email("al"), email("jo")]);
    h.host
        .script(ScriptedReply::text("All three are sent.").with_tool(batch));
    h.send(cx, "Tell everyone about Friday");
    h.last(cx).pending_approval().cloned().expect("it waits")
}

/// The top of an element, as drawn.
fn top(h: &Harness, cx: &mut TestAppContext, id: ui::ElementId) -> ui::Pixels {
    h.find(cx, id).expect("drawn").bounds().origin.y
}

#[ui::test]
fn a_batch_draws_one_card_after_its_first_call(cx: &mut TestAppContext) {
    let h = open(cx);
    let approval = asked(&h, cx);
    assert!(approval.is_batch());
    assert_eq!(GateShape::of(&approval), GateShape::Batch);
    let turn = h.last(cx);
    assert_eq!(turn.tools.len(), 3);
    assert_eq!(turn.approvals.len(), 1);
    for tool in &turn.tools {
        assert_eq!(
            turn.approval_for(&tool.call).map(|a| &a.id),
            Some(&approval.id),
            "{}",
            tool.call.as_str()
        );
    }
    let allow = part(approval_card_id(&approval.id), "approve");
    let cards = h.frame(cx, |window, _| window.find_all(allow.clone()).len());
    assert_eq!(cards, 1, "one card for the batch");
    // After the first call's row, before the second's.
    let rows: Vec<_> = turn
        .tools
        .iter()
        .map(|tool| part(tool_row_id(&tool.call), "head"))
        .collect();
    let card = top(&h, cx, allow);
    assert!(top(&h, cx, rows[0].clone()) < card);
    assert!(card < top(&h, cx, rows[1].clone()));
    assert!(card < top(&h, cx, rows[2].clone()));
}

/// An app's batch card that keeps the calls it was given to list.
struct Listing(Rc<RefCell<Vec<Vec<String>>>>);

impl GateBinding for Listing {
    fn shape(&self) -> GateShape {
        GateShape::Batch
    }

    fn render(
        &self,
        _: Option<&ToolUse>,
        _: &Approval,
        cx: &GateContext,
        _: &ui::App,
    ) -> ui::AnyElement {
        let calls = cx
            .batch
            .iter()
            .map(|t| t.call.as_str().to_owned())
            .collect();
        self.0.borrow_mut().push(calls);
        ui::Empty.into_any_element()
    }
}

#[ui::test]
fn the_batch_card_is_given_each_call_in_order(cx: &mut TestAppContext) {
    let h = open(cx);
    let listed = Rc::new(RefCell::new(Vec::new()));
    let gates = GateRegistry::standard().with(Listing(listed.clone()));
    h.update(cx, |view, cx| view.set_gates(gates, cx));
    let approval = asked(&h, cx);
    h.frame(cx, |_, _| ());
    let calls: Vec<String> = approval
        .calls
        .iter()
        .map(|c| c.as_str().to_owned())
        .collect();
    let listed = listed.borrow();
    assert!(!listed.is_empty(), "the batch card was drawn");
    assert!(listed.iter().all(|drawn| *drawn == calls), "{listed:?}");
}

#[ui::test]
fn a_registry_without_a_batch_binding_still_draws_one_card(cx: &mut TestAppContext) {
    let h = open(cx);
    let gates = GateRegistry::empty().with(ApprovalGate);
    assert!(!gates.shapes().contains(&GateShape::Batch));
    h.update(cx, |view, cx| view.set_gates(gates, cx));
    let approval = asked(&h, cx);
    let allow = part(approval_card_id(&approval.id), "approve");
    let cards = h.frame(cx, |window, _| window.find_all(allow.clone()).len());
    assert_eq!(cards, 1);
    h.click(cx, allow);
    assert!(
        h.last(cx)
            .tools
            .iter()
            .all(|t| t.outcome == Some(ToolOutcome::Ok))
    );
}

#[ui::test]
fn allowing_a_batch_decides_once_and_runs_each_call(cx: &mut TestAppContext) {
    let h = open(cx);
    let approval = asked(&h, cx);
    h.click(cx, part(approval_card_id(&approval.id), "approve"));
    let turn = h.last(cx);
    assert_eq!(turn.state, TurnState::Done);
    assert_eq!(turn.approvals.len(), 1);
    assert_eq!(
        turn.approvals[0].decision,
        Some((Decision::Allow, Basis::User))
    );
    assert!(
        turn.tools
            .iter()
            .all(|t| t.outcome == Some(ToolOutcome::Ok))
    );
    assert_eq!(turn.reply(), "All three are sent.");
    assert_eq!(decisions(&h), 1, "one decision for the batch");
    assert!(!h.shows(cx, part(approval_card_id(&approval.id), "approve")));
}

#[ui::test]
fn denying_a_batch_decides_once_and_runs_none(cx: &mut TestAppContext) {
    let h = open(cx);
    let approval = asked(&h, cx);
    h.click(cx, part(approval_card_id(&approval.id), "deny"));
    let turn = h.last(cx);
    assert_eq!(turn.state, TurnState::Done);
    assert_eq!(
        turn.approvals[0].decision,
        Some((Decision::Deny, Basis::User))
    );
    assert!(
        turn.tools
            .iter()
            .all(|t| t.outcome == Some(ToolOutcome::Denied))
    );
    assert_eq!(decisions(&h), 1, "one decision for the batch");
}

/// The decisions the host recorded.
fn decisions(h: &Harness) -> usize {
    h.host
        .events(&h.host.sessions()[0])
        .iter()
        .filter(|e| {
            matches!(
                e.event,
                conversation_model::schema::Event::ApprovalDecision(_)
            )
        })
        .count()
}
