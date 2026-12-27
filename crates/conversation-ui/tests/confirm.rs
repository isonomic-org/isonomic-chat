// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A gate the host asks to be confirmed by typing: Isonomic UI's typed
//! confirm dialog in place of the approval card's allow button; the word
//! typed, then Confirm allows; Cancel denies; read-only shows the card and
//! decides nothing; a way of confirming from a newer revision is typed;
//! and an app's registry without a typed binding still gets the dialog.

extern crate ui as gpui;

#[path = "agentic/harness.rs"]
mod harness;

use conversation_host::{ActionTarget, HostError, ScriptedReply, ScriptedTool};
use conversation_model::schema::{Basis, Confirm, Decision, ToolOutcome};
use conversation_model::{Approval, TurnState};
use conversation_ui::{
    ApprovalGate, GateRegistry, GateShape, approval_card_id, approval_refused_id,
};
use harness::{Harness, json, open, part};
use std::time::Duration;
use ui::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use ui::{ElementId, TestAppContext};

/// The dialog's buttons.
const GO: &str = "confirm-go";
const CANCEL: &str = "confirm-cancel";

/// A call that cannot be undone, confirmed `confirm`'s way.
fn delete(confirm: Option<Confirm>) -> ScriptedTool {
    let tool = ScriptedTool::new(
        "delete_file",
        json(r#"{"path":"Q4/plan.md"}"#),
        "Deleted Q4/plan.md.",
    )
    .asking("Delete Q4/plan.md");
    match confirm {
        Some(confirm) => tool.confirming(confirm),
        None => tool,
    }
}

/// Ask to delete the plan; the approval it waits on.
fn asked(h: &Harness, cx: &mut TestAppContext, confirm: Option<Confirm>) -> Approval {
    h.host
        .script(ScriptedReply::text("The plan is gone.").with_tool(delete(confirm)));
    h.send(cx, "Delete the Q4 plan");
    h.last(cx).pending_approval().cloned().expect("it waits")
}

/// Type `text` into the dialog's field, which asks for `word`: focus it,
/// then write.
fn type_word(h: &Harness, cx: &mut TestAppContext, word: &str, text: &str) {
    let placeholder = format!("Type {word}");
    let field = h.frame(cx, |window, _| {
        window
            .elements()
            .into_iter()
            .find(|e| e.placeholder() == Some(placeholder.as_str()))
            .and_then(|e| {
                e.path()
                    .iter()
                    .rev()
                    .find(|id| matches!(id, ElementId::NamedInteger(name, _) if name == "input"))
                    .cloned()
            })
    });
    let field = field.expect("the dialog asks for the word");
    h.frame(cx, |window, cx| {
        window.click(field, cx);
        window.render_frame(cx);
        window.input(text, cx);
    });
    cx.run_until_parked();
}

fn decision(h: &Harness, cx: &mut TestAppContext) -> Option<(Decision, Basis)> {
    h.last(cx).approvals[0].decision.clone()
}

#[ui::test]
fn a_typed_gate_draws_the_dialog_not_the_allow_button(cx: &mut TestAppContext) {
    let h = open(cx);
    let approval = asked(&h, cx, Some(Confirm::Typed));
    assert!(approval.typed());
    assert_eq!(GateShape::of(&approval), GateShape::Typed);
    assert!(h.shows(cx, GO), "the typed confirm dialog");
    assert!(h.shows(cx, CANCEL));
    assert!(
        !h.shows(cx, part(approval_card_id(&approval.id), "approve")),
        "no one-click allow"
    );
    let go = h.find(cx, GO).expect("the dialog's allow");
    assert_ne!(go.disabled(), Some(false), "off until the word is typed");
    // Clicking it before the word is typed allows nothing.
    h.click(cx, GO);
    assert_eq!(decision(&h, cx), None);
    assert!(h.last(cx).state.is_open());
}

#[ui::test]
fn typing_the_word_then_confirming_allows(cx: &mut TestAppContext) {
    let h = open(cx);
    asked(&h, cx, Some(Confirm::Typed));
    type_word(&h, cx, "delete_file", "delete_file");
    let go = h.find(cx, GO).expect("the dialog's allow");
    assert_ne!(go.disabled(), Some(true), "on once the word is typed");
    h.click(cx, GO);
    assert_eq!(decision(&h, cx), Some((Decision::Allow, Basis::User)));
    let turn = h.last(cx);
    assert_eq!(turn.state, TurnState::Done);
    assert_eq!(turn.tools[0].outcome, Some(ToolOutcome::Ok));
    assert_eq!(turn.reply(), "The plan is gone.");
    assert!(!h.shows(cx, GO), "the dialog goes once it is answered");
}

/// A refused allow decides nothing: the dialog is still there with the word
/// typed, says why, and sends nothing until Confirm is pressed again.
#[ui::test]
fn a_refused_confirm_says_why_and_waits_for_the_person(cx: &mut TestAppContext) {
    let h = open(cx);
    let approval = asked(&h, cx, Some(Confirm::Typed));
    type_word(&h, cx, "delete_file", "delete_file");
    refuse(&h);
    h.click(cx, GO);
    still_waits(&h, cx, &approval);
    let go = h.find(cx, GO).expect("the dialog's allow");
    assert_ne!(go.disabled(), Some(true), "the word is still there");
    h.click(cx, GO);
    assert_eq!(decision(&h, cx), Some((Decision::Allow, Basis::User)));
    assert!(!h.shows(cx, approval_refused_id(&approval.id)));
}

/// Enter held down in the field confirms once, whatever became of it.
#[ui::test]
fn enter_held_past_a_refusal_confirms_nothing(cx: &mut TestAppContext) {
    let h = open(cx);
    let approval = asked(&h, cx, Some(Confirm::Typed));
    type_word(&h, cx, "delete_file", "delete_file");
    refuse(&h);
    for held in [false, true, true] {
        h.frame(cx, |window, cx| window.key_down("enter", held, cx));
        still_waits(&h, cx, &approval);
    }
    // Read-only, there is nothing to answer again.
    h.update(cx, |view, cx| view.set_read_only(true, cx));
    assert!(!h.shows(cx, approval_refused_id(&approval.id)));
}

/// A button pressed slowly still answers, once, when the key is let go.
#[ui::test]
fn a_long_press_on_a_button_answers_once(cx: &mut TestAppContext) {
    for (tabs, key, expected) in [
        (1, "space", Decision::Deny),
        (1, "enter", Decision::Deny),
        (2, "space", Decision::Allow),
        (2, "enter", Decision::Allow),
    ] {
        let h = open(cx);
        asked(&h, cx, Some(Confirm::Typed));
        type_word(&h, cx, "delete_file", "delete_file");
        for _ in 0..tabs {
            h.frame(cx, |window, cx| window.press("tab", cx));
        }
        for held in [false, true, true] {
            h.frame(cx, |window, cx| window.key_down(key, held, cx));
            cx.run_until_parked();
            assert_eq!(decision(&h, cx), None, "{key}: still down");
        }
        h.frame(cx, |window, cx| window.key_up(key, cx));
        h.settle(cx);
        assert_eq!(decision(&h, cx), Some((expected, Basis::User)), "{key}");
    }
}

/// The same for the one-click card, refused twice, then denied.
#[ui::test]
fn a_refused_allow_can_still_be_denied(cx: &mut TestAppContext) {
    let h = open(cx);
    let approval = asked(&h, cx, None);
    let card = approval_card_id(&approval.id);
    for _ in 0..2 {
        refuse(&h);
        h.click(cx, part(card.clone(), "approve"));
        still_waits(&h, cx, &approval);
    }
    h.click(cx, part(card, "deny"));
    assert_eq!(decision(&h, cx), Some((Decision::Deny, Basis::User)));
}

fn refuse(h: &Harness) {
    h.host.refuse_next_answer(HostError::new(
        "missing_user_action",
        "Try again from this window.",
    ));
}

/// Undecided, with the reason above the card, however long it is left.
fn still_waits(h: &Harness, cx: &mut TestAppContext, approval: &Approval) {
    cx.executor().advance_clock(Duration::from_secs(60));
    h.settle(cx);
    assert_eq!(decision(h, cx), None);
    assert!(h.host.is_waiting(&h.host.sessions()[0]));
    assert!(h.shows(cx, approval_refused_id(&approval.id)));
    let said = cx.update(|cx| h.view.read(cx).decision_refused(&approval.id).cloned());
    assert_eq!(
        said.as_deref(),
        Some("Your answer wasn't sent. Try again from this window.")
    );
}

#[ui::test]
fn the_wrong_word_allows_nothing(cx: &mut TestAppContext) {
    let h = open(cx);
    asked(&h, cx, Some(Confirm::Typed));
    type_word(&h, cx, "delete_file", "delete");
    h.click(cx, GO);
    assert_eq!(decision(&h, cx), None);
    assert!(h.last(cx).pending_approval().is_some());
}

#[ui::test]
fn cancel_denies(cx: &mut TestAppContext) {
    let h = open(cx);
    asked(&h, cx, Some(Confirm::Typed));
    h.click(cx, CANCEL);
    assert_eq!(decision(&h, cx), Some((Decision::Deny, Basis::User)));
    let turn = h.last(cx);
    assert_eq!(turn.tools[0].outcome, Some(ToolOutcome::Denied));
    assert_eq!(turn.state, TurnState::Done);
}

#[ui::test]
fn read_only_shows_the_card_and_decides_nothing(cx: &mut TestAppContext) {
    let h = open(cx);
    let approval = asked(&h, cx, Some(Confirm::Typed));
    h.update(cx, |view, cx| view.set_read_only(true, cx));
    assert!(!h.shows(cx, GO), "no dialog to answer");
    let card = approval_card_id(&approval.id);
    // The approval card still shows what was asked, with no buttons to
    // decide it.
    assert!(h.last(cx).pending_approval().is_some(), "the card shows");
    for button in ["approve", "deny"] {
        assert!(!h.shows(cx, part(card.clone(), button)), "no {button}");
    }
    assert_eq!(decision(&h, cx), None);
    assert!(h.host.is_waiting(&h.host.sessions()[0]));
    // Taking part again brings the dialog back.
    h.update(cx, |view, cx| view.set_read_only(false, cx));
    assert!(h.shows(cx, GO));
}

#[ui::test]
fn a_way_of_confirming_from_a_newer_revision_is_typed(cx: &mut TestAppContext) {
    let h = open(cx);
    let approval = asked(&h, cx, Some(Confirm::Other("retina".into())));
    assert!(approval.typed());
    assert!(h.shows(cx, GO));
    assert!(!h.shows(cx, part(approval_card_id(&approval.id), "approve")));
}

#[ui::test]
fn a_click_gate_keeps_the_approval_card(cx: &mut TestAppContext) {
    let h = open(cx);
    let approval = asked(&h, cx, Some(Confirm::Click));
    assert!(!approval.typed());
    assert!(!h.shows(cx, GO));
    let allow = part(approval_card_id(&approval.id), "approve");
    assert!(h.shows(cx, allow.clone()));
    h.click(cx, allow);
    assert_eq!(decision(&h, cx), Some((Decision::Allow, Basis::User)));
}

#[ui::test]
fn a_registry_without_a_typed_binding_still_draws_the_dialog(cx: &mut TestAppContext) {
    for gates in [
        GateRegistry::empty().with(ApprovalGate),
        GateRegistry::empty(),
    ] {
        assert!(!gates.shapes().contains(&GateShape::Typed));
        let h = open(cx);
        h.update(cx, |view, cx| view.set_gates(gates, cx));
        let approval = asked(&h, cx, Some(Confirm::Typed));
        assert!(h.shows(cx, GO), "the kit's own typed gate");
        assert!(!h.shows(cx, part(approval_card_id(&approval.id), "approve")));
        h.click(cx, CANCEL);
        assert_eq!(decision(&h, cx), Some((Decision::Deny, Basis::User)));
    }
}

#[test]
fn the_standard_gates_have_the_typed_and_batch_bindings() {
    let shapes = GateRegistry::standard().shapes();
    assert!(shapes.contains(&GateShape::Typed));
    assert!(shapes.contains(&GateShape::Batch));
}

/// The dialog reports through an event, which arrives once the window has
/// handled the input. So the token is asked for as the click or the Enter
/// reaches the dialog, for its gate, and let go when the input is over.
#[ui::test]
fn the_persons_input_on_the_dialog_asks_for_its_gates_token(cx: &mut TestAppContext) {
    let h = open(cx);
    let approval = asked(&h, cx, Some(Confirm::Typed));
    let target = ActionTarget::Approval(approval.id.clone());
    type_word(&h, cx, "delete_file", "delete_file");
    let (typed, _) = h.host.held();
    assert!(typed.iter().all(|held| *held == target));
    h.frame(cx, |window, cx| window.press("enter", cx));
    cx.run_until_parked();
    assert_eq!(decision(&h, cx), Some((Decision::Allow, Basis::User)));
    let (held, over) = h.host.held();
    assert!(held.len() > typed.len(), "Enter asked too");
    assert_eq!(held.last(), Some(&target));
    assert_eq!(over, held.len(), "none is kept past its input");
}
