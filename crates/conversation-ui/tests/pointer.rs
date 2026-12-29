// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The dock's pointer to a gate drawn in the turn, and the plain question
//! card in place of an ask no binding draws.

extern crate ui as gpui;

#[path = "agentic/harness.rs"]
mod harness;

use conversation_host::{ScriptedReply, ScriptedTool};
use conversation_model::Reply;
use conversation_model::schema::ApprovalId;
use conversation_ui::{AskRegistry, StatusButton, approval_card_id, gate_frame_id};
use harness::{Harness, json, open, part};
use ui::test::{ClickOptions, TestWindowExt as _};
use ui::{ElementId, TestAppContext};

fn act() -> ScriptedTool {
    ScriptedTool::new(
        "connection_call",
        json(r#"{"connection":"Tasks","operation":"create_task","input":{"title":"Room"}}"#),
        "Created.",
    )
    .asking("connection_call create_task")
}

/// The status bar's button that leads to the gate, if it shows.
fn show_button(h: &Harness, cx: &mut TestAppContext) -> Option<ElementId> {
    cx.update(|cx| h.view.read(cx).status_button(StatusButton::Show))
}

/// Whether an element is drawn inside the window.
fn in_sight(h: &Harness, cx: &mut TestAppContext, id: ElementId) -> bool {
    h.find(cx, id).is_some_and(|found| {
        let bounds = found.bounds();
        bounds.origin.y >= ui::px(0.) && bounds.origin.y < ui::px(1400.)
    })
}

fn waiting(h: &Harness, cx: &mut TestAppContext) -> ApprovalId {
    let turn = h.last(cx);
    turn.pending_approval().expect("it waits").id.clone()
}

#[ui::test]
fn the_dock_points_to_a_gate_scrolled_out_of_sight(cx: &mut TestAppContext) {
    let h = open(cx);
    let long = "A line of the reply.\n\n".repeat(120);
    h.host.script(ScriptedReply::text(long));
    h.send(cx, "Tell me everything");
    h.host.script(ScriptedReply::text("Done.").with_tool(act()));
    h.send(cx, "Add a task");
    let approval = waiting(&h, cx);
    assert_eq!(
        cx.update(|cx| h.view.read(cx).pointed_gate()),
        Some(approval.clone())
    );

    // Scrolled back to the start of the conversation, the card is gone
    // from sight and the pointer is not.
    cx.update(|cx| h.view.update(cx, |view, cx| view.scroll_to_row(0, cx)));
    let allow = part(approval_card_id(&approval), "approve");
    assert!(!in_sight(&h, cx, allow.clone()), "still in sight");
    let show = show_button(&h, cx).expect("the pointer");
    assert!(cx.update(|cx| h.view.read(cx).status_button(StatusButton::Stop).is_none()));
    h.click(cx, show);
    assert!(in_sight(&h, cx, allow), "the gate is in sight");
    assert!(
        h.find(cx, gate_frame_id(&approval))
            .and_then(|frame| frame.focused())
            == Some(true),
        "the focus is on the gate, not on Allow"
    );
    // Seeing it decides nothing.
    assert_eq!(waiting(&h, cx), approval);
}

#[ui::test]
fn the_pointer_goes_with_the_gate_and_stays_read_only(cx: &mut TestAppContext) {
    let h = open(cx);
    h.host.script(ScriptedReply::text("Done.").with_tool(act()));
    h.send(cx, "Add a task");
    let approval = waiting(&h, cx);
    h.update(cx, |view, cx| view.set_read_only(true, cx));
    assert!(show_button(&h, cx).is_some(), "seeing it changes nothing");
    h.update(cx, |view, cx| view.set_read_only(false, cx));
    h.click(cx, part(approval_card_id(&approval), "deny"));
    assert!(show_button(&h, cx).is_none());
    assert!(!h.shows(cx, gate_frame_id(&approval)));
}

#[ui::test]
fn a_review_with_no_binding_is_decided_on_the_plain_card(cx: &mut TestAppContext) {
    let h = open(cx);
    h.update(cx, |view, cx| {
        view.set_ask_registry(AskRegistry::empty(), cx)
    });
    let draft = json(r#"{"title":"Reply to Sam","draft":"Friday works."}"#);
    h.host.script(
        ScriptedReply::text("Sent.").with_tool(ScriptedTool::ask_tool("ask_review", draft)),
    );
    h.send(cx, "Answer Sam");
    assert!(h.shows(cx, "ask-card"));
    // The first row approves the draft shown over it.
    h.frame(cx, |window, cx| {
        let corner = ClickOptions::new().with_offset(ui::point(ui::px(6.), ui::px(6.)));
        window.click_with_options("ask-card", corner, cx);
        window.press("1", cx);
    });
    h.settle(cx);
    let Some((_, _, Reply::Given(answer))) = h.host.answers().last().cloned() else {
        panic!("no answer: {:?}", h.host.answers());
    };
    assert_eq!(
        answer,
        json(r#"{"answered":true,"values":{"decision":"approve"}}"#)
    );
}
