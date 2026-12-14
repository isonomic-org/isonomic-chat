// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! `ask_review` through the view, and a show drawn while its input is
//! still being written.

extern crate ui as gpui;

#[path = "agentic/harness.rs"]
mod harness;

use conversation_host::{ActionTarget, ScriptedReply, ScriptedTool};
use conversation_model::Reply;
use conversation_model::schema::Value;
use conversation_ui::{AskContext, widget_id};
use harness::{Harness, json, minter, open, part};
use ui::TestAppContext;

fn draft() -> Value {
    json(r#"{"title":"Reply to Sam","draft":"Thanks, Friday works.","purpose":"For the email"}"#)
}

/// Ask for a review, with tokens minted, and wait for the person.
fn ask(h: &Harness, cx: &mut TestAppContext) -> conversation_model::Ask {
    let (mint, _) = minter();
    h.host.with_user_actions(mint);
    h.host.script(
        ScriptedReply::text("Sent.").with_tool(ScriptedTool::ask_tool("ask_review", draft())),
    );
    h.send(cx, "Answer Sam");
    cx.update(|cx| h.view.read(cx).open_ask())
        .expect("the review waits")
}

/// The answer the host was given as the call's result.
fn answered(h: &Harness) -> Value {
    match h.host.answers().last().map(|(_, _, reply)| reply.clone()) {
        Some(Reply::Given(answer)) => answer,
        other => panic!("no answer: {other:?}"),
    }
}

fn values(decision: &str) -> String {
    format!(r#"{{"answered":true,"values":{{"decision":"{decision}"}}}}"#)
}

#[ui::test]
fn approve_sends_the_decision_with_a_token(cx: &mut TestAppContext) {
    let h = open(cx);
    let ask = ask(&h, cx);
    assert!(h.shows(cx, AskContext::part_id(&ask, "approve")));
    h.click(cx, AskContext::part_id(&ask, "approve"));
    assert_eq!(answered(&h), json(&values("approve")));
    let (call, token) = h.host.answer_tokens().last().cloned().expect("an answer");
    assert_eq!(Some(call), ask.call);
    assert!(token.is_some(), "an answer with values carries a token");
}

#[ui::test]
fn reject_sends_the_decision(cx: &mut TestAppContext) {
    let h = open(cx);
    let ask = ask(&h, cx);
    h.click(cx, AskContext::part_id(&ask, "reject"));
    assert_eq!(answered(&h), json(&values("reject")));
}

#[ui::test]
fn an_edit_left_unchanged_is_an_approval(cx: &mut TestAppContext) {
    // The edited text itself is covered by the binding's unit tests.
    let h = open(cx);
    let ask = ask(&h, cx);
    h.click(cx, AskContext::part_id(&ask, "edit"));
    assert!(!h.shows(cx, AskContext::part_id(&ask, "edit")), "editing");
    h.click(cx, AskContext::part_id(&ask, "approve"));
    assert_eq!(answered(&h), json(&values("approve")));
}

#[ui::test]
fn skip_sends_no_answer_and_no_token(cx: &mut TestAppContext) {
    let h = open(cx);
    let ask = ask(&h, cx);
    h.click(cx, AskContext::part_id(&ask, "skip"));
    assert_eq!(
        answered(&h),
        json(r#"{"answered":false,"reason":"skipped"}"#)
    );
    let (_, token) = h.host.answer_tokens().last().cloned().expect("an answer");
    assert!(token.is_none(), "a skip carries no token");
}

#[ui::test]
fn a_show_is_drawn_while_its_input_is_written_and_takes_no_action(cx: &mut TestAppContext) {
    let h = open(cx);
    let (mint, minted) = minter();
    h.host.with_user_actions(mint);
    h.host.take_actions(true);
    let input = json(
        r#"{"title":"Tents","cards":[{"title":"Kite 13"},{"title":"Arrow 2"},{"title":"Dune 4"}],"fallback_text":"Three tents."}"#,
    );
    h.host.script(
        ScriptedReply::text("Here you go.")
            .with_tool(ScriptedTool::display("show_cards", input).streamed(24)),
    );
    h.send_only(cx, "Which tent?");
    let session = cx
        .update(|cx| h.view.read(cx).session())
        .expect("a session");
    // Write until some of the input reads, but the call is not recorded.
    let mut seen = None;
    for _ in 0..40 {
        h.host.pump(1);
        cx.run_until_parked();
        let turn = h.last(cx);
        if let Some(writing) = turn.writing().next().cloned()
            && writing.input != Value::Null
        {
            seen = Some(writing);
            break;
        }
    }
    let writing = seen.expect("the call's input streams before it is recorded");
    assert_eq!(Some(writing.call.clone()), h.host.streaming(&session));
    assert!(h.last(cx).tools.is_empty(), "not recorded yet");
    assert!(h.shows(cx, widget_id(&writing.call)), "drawn while written");
    assert!(
        !h.shows(cx, part(widget_id(&writing.call), "action-0")),
        "nothing to press while written"
    );
    // Once recorded, the same component takes the pick.
    h.settle(cx);
    let turn = h.last(cx);
    assert_eq!(turn.tools[0].call, writing.call);
    assert_eq!(turn.writing().count(), 0);
    assert!(h.shows(cx, part(widget_id(&writing.call), "action-0")));
    assert!(
        minted
            .borrow()
            .iter()
            .all(|t| !matches!(t, ActionTarget::Action(_)))
    );
}
