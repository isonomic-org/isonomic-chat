// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A message sent while the person reads further up comes into view.

extern crate ui as gpui;

#[path = "agentic/harness.rs"]
mod harness;

use conversation_host::ScriptedReply;
use harness::open;
use ui::TestAppContext;

/// Draw a frame, so the list lays out where it is scrolled.
fn lay_out(h: &harness::Harness, cx: &mut TestAppContext) {
    let _ = h.shows(cx, "a frame");
}

#[ui::test]
fn a_message_sent_while_scrolled_up_comes_into_view(cx: &mut TestAppContext) {
    let h = open(cx);
    let long = "A line of the reply.\n\n".repeat(120);
    h.host.script(ScriptedReply::text(long));
    h.send(cx, "Tell me everything");
    h.update(cx, |view, cx| view.scroll_to_row(0, cx));
    lay_out(&h, cx);
    let up = |cx: &mut TestAppContext| cx.update(|cx| h.view.read(cx).is_scrolled_up(cx));
    assert!(up(cx), "read from the start");
    h.host.script(ScriptedReply::text("Done."));
    h.send(cx, "And one more thing");
    lay_out(&h, cx);
    assert!(!up(cx), "the new message and its reply are in sight");
}
