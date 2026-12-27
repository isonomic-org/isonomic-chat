// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the keyboard goes after a click in the conversation (CH01.5):
//! away from text, to the composer; on a reply's text, to the text, to
//! copy from; in a view only read, never to its composer.

extern crate ui as gpui;

#[path = "agentic/harness.rs"]
mod harness;

use conversation_host::ScriptedReply;
use harness::{Harness, open};
use ui::{Modifiers, TestAppContext, VisualTestContext, point, px};

/// Below the one turn, above the composer: no text, no control.
const AWAY: (f32, f32) = (450., 700.);

fn answered(cx: &mut TestAppContext) -> Harness {
    let h = open(cx);
    h.host
        .script(ScriptedReply::text("Lisbon has seven hills."));
    h.send(cx, "Tell me about Lisbon");
    h
}

/// Click at a place in the window, then say whether the composer has the
/// keyboard.
fn click_at(h: &Harness, cx: &mut TestAppContext, (x, y): (f32, f32)) -> bool {
    let mut visual = VisualTestContext::from_window(h.window.into(), cx);
    visual.simulate_click(point(px(x), px(y)), Modifiers::default());
    keyboard(h, cx)
}

fn keyboard(h: &Harness, cx: &mut TestAppContext) -> bool {
    cx.run_until_parked();
    h.frame(cx, |window, cx| {
        h.view.read(cx).composer_has_keyboard(window, cx)
    })
}

#[ui::test]
fn a_click_away_from_text_gives_the_composer_the_keyboard(cx: &mut TestAppContext) {
    let h = answered(cx);
    assert!(click_at(&h, cx, AWAY));
    // The reply's text keeps it, so a selection can be copied.
    let words = h.frame(cx, |window, _| {
        let texts = ui::base::test_support::texts(window).into_iter();
        let mut reply = texts.filter(|text| text.text().contains("seven hills"));
        reply.next().expect("the reply is drawn").bounds().center()
    });
    let at = (f32::from(words.x), f32::from(words.y));
    assert!(!click_at(&h, cx, at), "the text has it");
    assert!(click_at(&h, cx, AWAY), "and away again");
}

#[ui::test]
fn a_view_only_read_keeps_the_keyboard_from_its_composer(cx: &mut TestAppContext) {
    let h = answered(cx);
    h.update(cx, |view, cx| view.set_read_only(true, cx));
    assert!(!click_at(&h, cx, AWAY));
}

/// Beside a turn, on its row but off its text, is away too.
#[ui::test]
fn a_click_beside_a_turn_gives_the_composer_the_keyboard(cx: &mut TestAppContext) {
    let h = answered(cx);
    let beside = h.frame(cx, |window, _| {
        let texts = ui::base::test_support::texts(window).into_iter();
        let mut reply = texts.filter(|text| text.text().contains("seven hills"));
        let bounds = reply.next().expect("the reply is drawn").bounds();
        let edge = window.viewport_size().width;
        (f32::from(edge) - 12., f32::from(bounds.center().y))
    });
    assert!(click_at(&h, cx, beside));
}
