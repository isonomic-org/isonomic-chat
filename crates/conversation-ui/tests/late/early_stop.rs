// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stop pressed while the host is still making the conversation: there is
//! no session to stop yet, and the press is kept until there is.

use super::*;

#[ui::test]
fn a_stop_before_the_session_exists_stops_the_reply(cx: &mut TestAppContext) {
    cx.update(ui::init);
    let late = Late::default();
    let view = view(cx, &late, None);
    late.host.script(ScriptedReply::text("One two three four"));
    late.hold_create.set(true);
    act(cx, &view, |view, cx| view.send("Count".into(), cx));
    act(cx, &view, |view, cx| view.stop(cx));
    late.release();
    cx.run_until_parked();
    late.host.finish();
    cx.run_until_parked();
    assert_eq!(last(cx, &view), Some((String::new(), TurnState::Stopped)));

    // It stopped that reply alone: the next one is written to its end.
    late.host.script(ScriptedReply::text("Five."));
    act(cx, &view, |view, cx| view.send("Go on".into(), cx));
    late.host.finish();
    cx.run_until_parked();
    assert_eq!(last(cx, &view), Some(("Five.".into(), TurnState::Done)));
}

#[ui::test]
fn a_stop_before_a_refused_start_does_not_stop_the_next_try(cx: &mut TestAppContext) {
    cx.update(ui::init);
    let late = Late::default();
    let view = view(cx, &late, None);
    late.refuse_create.set(true);
    act(cx, &view, |view, cx| view.send("Count".into(), cx));
    act(cx, &view, |view, cx| view.stop(cx));
    late.release();
    cx.run_until_parked();
    late.refuse_create.set(false);
    late.host.script(ScriptedReply::text("One."));
    act(cx, &view, |view, cx| view.retry(cx));
    late.host.finish();
    cx.run_until_parked();
    assert_eq!(last(cx, &view), Some(("One.".into(), TurnState::Done)));
}
