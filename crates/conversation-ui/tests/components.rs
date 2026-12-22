// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shown components the person acts on: `show_cards` on the result
//! carousel, picked once; `show_recommendation`, accepted once. An action
//! goes as the person's message with a token minted for its call, and the
//! component is frozen from then on. Where no action can be sent, none is
//! offered.

extern crate ui as gpui;

#[path = "agentic/harness.rs"]
mod harness;

use conversation_host::{ActionTarget, ScriptedReply, ScriptedTool, UserActionToken};
use conversation_model::ComponentAction;
use conversation_model::schema::{CallId, DisplayOutcome, ToolKind, Value};
use conversation_ui::widget_id;
use harness::{Harness, json, minter, open, part};
use std::cell::RefCell;
use std::rc::Rc;
use ui::TestAppContext;

fn cards(count: usize) -> Value {
    let titles = [
        "Kite 13", "Arrow 2", "Dune 4", "Fern 1", "Gale 5", "Hill 6", "Isle 7",
    ];
    let cards: Vec<String> = (0..count)
        .map(|i| {
            let title = titles
                .get(i)
                .map_or(format!("Tent {i}"), |t| (*t).to_owned());
            format!(r#"{{"title":"{title}","meta":"{} kg"}}"#, i + 1)
        })
        .collect();
    json(&format!(
        r#"{{"title":"Tents","cards":[{}],"fallback_text":"Some tents to choose from."}}"#,
        cards.join(",")
    ))
}

fn recommendation() -> Value {
    json(
        r#"{"title":"Kite 13","reason":"The lightest that sleeps two.","points":["1.3 kg","Sets up in 3 minutes"],"fallback_text":"Take the Kite 13."}"#,
    )
}

/// The person can act, with tokens minted as they do.
fn acting(h: &Harness) -> Rc<RefCell<Vec<ActionTarget>>> {
    let (mint, minted) = minter();
    h.host.with_user_actions(mint);
    h.host.take_actions(true);
    minted
}

/// Show `input` with `tool`; the display call.
fn show(h: &Harness, cx: &mut TestAppContext, tool: &str, input: Value) -> CallId {
    h.host
        .script(ScriptedReply::text("Here you go.").with_tool(ScriptedTool::display(tool, input)));
    h.send(cx, "Which tent?");
    let call = h.last(cx).tools[0].clone();
    assert_eq!(call.kind, ToolKind::Display);
    assert_eq!(call.display, Some(DisplayOutcome::Shown));
    call.call
}

/// The carousel, by its scroll button.
fn carousel(call: &CallId) -> ui::ElementId {
    part(widget_id(call), "next")
}

/// The reason a suggestion gives, drawn only when it shows as text.
const REASON: &str = "The lightest that sleeps two.";

fn pick_button(call: &CallId, index: usize) -> ui::ElementId {
    part(widget_id(call), &format!("action-{index}"))
}

#[ui::test]
fn three_to_eight_cards_go_on_the_carousel(cx: &mut TestAppContext) {
    for count in [3, 8] {
        let h = open(cx);
        acting(&h);
        let call = show(&h, cx, "show_cards", cards(count));
        assert!(h.shows(cx, widget_id(&call)));
        assert!(h.shows(cx, carousel(&call)), "the carousel");
        for index in 0..count {
            assert!(h.shows(cx, pick_button(&call, index)), "{count}: {index}");
        }
        assert!(!h.shows(cx, pick_button(&call, count)));
    }
}

#[ui::test]
fn cards_it_cannot_draw_show_their_text(cx: &mut TestAppContext) {
    let untitled = json(
        r#"{"cards":[{"title":"A"},{"title":" "},{"title":"C"}],"fallback_text":"Some tents to choose from."}"#,
    );
    for input in [cards(2), cards(9), untitled] {
        let h = open(cx);
        acting(&h);
        let call = show(&h, cx, "show_cards", input);
        assert!(h.shows(cx, widget_id(&call)), "the call shows something");
        assert!(!h.shows(cx, carousel(&call)), "no carousel");
        assert!(!h.shows(cx, pick_button(&call, 0)), "nothing to pick");
        assert!(
            h.drawn(cx, widget_id(&call))
                .contains("Some tents to choose from.")
        );
    }
}

#[ui::test]
fn picking_a_card_sends_one_action_with_a_token_and_freezes_the_carousel(cx: &mut TestAppContext) {
    let h = open(cx);
    let minted = acting(&h);
    let call = show(&h, cx, "show_cards", cards(3));
    h.host
        .script(ScriptedReply::text("Arrow 2 it is."))
        .script(ScriptedReply::text("Never sent."));
    h.click(cx, pick_button(&call, 1));

    let picked = ComponentAction {
        component: "show_cards".into(),
        call: call.clone(),
        action: "pick".into(),
        values: json(r#"{"index":1}"#),
        text: "I choose Arrow 2.".into(),
    };
    assert_eq!(*minted.borrow(), [ActionTarget::Action(call.clone())]);
    assert_eq!(
        h.host.actions(),
        [(picked.clone(), UserActionToken::new("token-1"))]
    );
    let turns = h.turns(cx);
    assert_eq!(turns.len(), 2);
    assert_eq!(turns[1].prompt, "I choose Arrow 2.");
    assert_eq!(turns[1].reply(), "Arrow 2 it is.");
    // Frozen: the pick is kept, so the card is marked, and none is offered.
    assert_eq!(h.action_on(cx, &call), Some(picked.clone()));
    assert!(h.shows(cx, carousel(&call)), "still drawn");
    for index in 0..3 {
        assert!(!h.shows(cx, pick_button(&call, index)));
    }
    // Asked to act again, the view sends nothing.
    let again = ComponentAction {
        values: json(r#"{"index":2}"#),
        ..picked
    };
    h.update(cx, |view, cx| view.act(again, cx));
    assert_eq!(h.host.actions().len(), 1);
    assert_eq!(h.turns(cx).len(), 2);
    assert_eq!(minted.borrow().len(), 1, "no token asked for");
}

#[ui::test]
fn a_host_that_takes_no_actions_offers_no_pick(cx: &mut TestAppContext) {
    let h = open(cx);
    let (mint, minted) = minter();
    h.host.with_user_actions(mint);
    let call = show(&h, cx, "show_cards", cards(3));
    assert!(!cx.update(|cx| h.view.read(cx).may_act()));
    assert!(h.shows(cx, carousel(&call)), "still drawn");
    assert!(!h.shows(cx, pick_button(&call, 0)));
    assert!(minted.borrow().is_empty());
}

#[ui::test]
fn read_only_offers_no_pick(cx: &mut TestAppContext) {
    let h = open(cx);
    acting(&h);
    let call = show(&h, cx, "show_cards", cards(3));
    h.update(cx, |view, cx| view.set_read_only(true, cx));
    assert!(!cx.update(|cx| h.view.read(cx).may_act()));
    assert!(!h.shows(cx, pick_button(&call, 0)));
}

#[ui::test]
fn an_action_the_host_refuses_leaves_the_carousel_open(cx: &mut TestAppContext) {
    let h = open(cx);
    // It takes actions but cannot mint a token: refused, nothing sent.
    h.host.take_actions(true);
    let call = show(&h, cx, "show_cards", cards(3));
    h.host.script(ScriptedReply::text("Never sent."));
    h.click(cx, pick_button(&call, 0));
    assert!(h.host.actions().is_empty());
    assert_eq!(h.action_on(cx, &call), None);
    let sent = h.host.events(&h.host.sessions()[0]);
    let messages = sent
        .iter()
        .filter(|e| matches!(e.event, conversation_model::schema::Event::User(_)))
        .count();
    assert_eq!(messages, 1, "only the first message reached the host");
    assert!(h.shows(cx, pick_button(&call, 0)), "still open to a pick");
    // The message shown for the action is taken back: no rejected turn is
    // left, and nothing to retry as plain words.
    let turns = h.turns(cx);
    assert_eq!(turns.len(), 1, "only the first turn");
    assert_eq!(turns[0].prompt, "Which tent?");
    assert!(
        cx.update(|cx| h.view.read(cx).may_act()),
        "free to act again"
    );
}

#[ui::test]
fn an_actionable_suggestion_is_accepted_once_with_a_token(cx: &mut TestAppContext) {
    let h = open(cx);
    let minted = acting(&h);
    let call = show(&h, cx, "show_recommendation", recommendation());
    let accept = part(widget_id(&call), "accept");
    assert!(h.shows(cx, accept.clone()), "the card with accept");
    assert!(
        !h.drawn(cx, widget_id(&call)).contains(REASON),
        "not as text"
    );
    h.host.script(ScriptedReply::text("Kite 13 it is."));
    h.click(cx, accept.clone());

    let accepted = ComponentAction {
        component: "show_recommendation".into(),
        call: call.clone(),
        action: "accept".into(),
        values: json("{}"),
        text: "I accept: Kite 13.".into(),
    };
    assert_eq!(
        h.host.actions(),
        [(accepted.clone(), UserActionToken::new("token-1"))]
    );
    assert_eq!(*minted.borrow(), [ActionTarget::Action(call.clone())]);
    assert_eq!(h.action_on(cx, &call), Some(accepted));
    // Accepted: the suggestion as text, with its line, and no accept.
    assert!(!h.shows(cx, accept));
    let drawn = h.drawn(cx, widget_id(&call));
    assert!(
        drawn.contains("Kite 13") && drawn.contains(REASON),
        "{drawn:?}"
    );
}

#[ui::test]
fn a_suggestion_that_cannot_be_accepted_shows_as_text(cx: &mut TestAppContext) {
    let h = open(cx);
    let call = show(&h, cx, "show_recommendation", recommendation());
    assert!(!h.shows(cx, part(widget_id(&call), "accept")));
    let drawn = h.drawn(cx, widget_id(&call));
    assert!(drawn.contains("Kite 13"), "{drawn:?}");
    assert!(drawn.contains(REASON), "{drawn:?}");
}

#[test]
fn the_inputs_and_actions_here_follow_the_engines_display_specs() {
    use conversation_model::schema::display::{validate, validate_action};
    for count in [3, 8] {
        assert_eq!(validate("show_cards", &cards(count)), Ok(()), "{count}");
    }
    assert!(validate("show_cards", &cards(2)).is_err());
    assert_eq!(validate("show_recommendation", &recommendation()), Ok(()));
    let pick = json(r#"{"index":1}"#);
    assert_eq!(
        validate_action("show_cards", "pick", &pick, &cards(3)),
        Ok(())
    );
    let accept = json("{}");
    assert_eq!(
        validate_action("show_recommendation", "accept", &accept, &recommendation()),
        Ok(())
    );
}
