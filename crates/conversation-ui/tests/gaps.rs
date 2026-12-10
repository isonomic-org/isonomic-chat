// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Events the host passes over when a conversation is read again: the turn
//! they fell in is marked incomplete, and versions still read through them.

extern crate ui as gpui;

use conversation_host::{ConversationHost, ScriptedHost, ScriptedReply};
use conversation_model::schema::{SessionEvent, SessionId};
use conversation_model::{InputState, TurnState};
use conversation_ui::{ConversationCopy, ConversationView};
use std::rc::Rc;
use ui::{Entity, TestAppContext};

fn view(
    cx: &mut TestAppContext,
    host: &ScriptedHost,
    session: Option<SessionId>,
) -> Entity<ConversationView> {
    cx.update(ui::init);
    let shared: Rc<dyn ConversationHost> = Rc::new(host.clone());
    let (view, _) = cx.add_window_view(|window, cx| match session {
        Some(session) => {
            ConversationView::open(shared, session, ConversationCopy::default(), window, cx)
        }
        None => ConversationView::new(shared, "test", ConversationCopy::default(), window, cx),
    });
    cx.run_until_parked();
    view
}

fn say(cx: &mut TestAppContext, host: &ScriptedHost, view: &Entity<ConversationView>, p: &str) {
    host.script(ScriptedReply::text(format!("Reply to {p}.")));
    let prompt = p.to_owned();
    cx.update(|cx| view.update(cx, |view, cx| view.send(prompt, cx)));
    cx.run_until_parked();
    host.finish();
    cx.run_until_parked();
}

/// The `seq` of the `nth` event of type `kind` in a log.
fn seq_of(log: &[SessionEvent], kind: &str, nth: usize) -> u64 {
    log.iter()
        .filter(|e| e.event.type_name() == kind)
        .nth(nth)
        .expect("the event is logged")
        .seq
}

/// Each turn's prompt, reply, and whether it is marked incomplete.
fn shown(cx: &mut TestAppContext, view: &Entity<ConversationView>) -> Vec<(String, String, bool)> {
    cx.update(|cx| {
        let view = view.read(cx);
        let thread = view.thread();
        thread
            .turns()
            .iter()
            .map(|t| (t.prompt.clone(), t.reply(), t.incomplete))
            .collect()
    })
}

fn turn(prompt: &str, reply: &str, incomplete: bool) -> (String, String, bool) {
    (prompt.to_owned(), reply.to_owned(), incomplete)
}

#[ui::test]
fn a_reply_passed_over_shows_its_turn_ended_and_incomplete(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let first = view(cx, &host, None);
    say(cx, &host, &first, "one");
    say(cx, &host, &first, "two");
    let session = host.sessions()[0].clone();
    let log = host.events(&session);
    host.pass_over(&session, seq_of(&log, "assistant", 0));

    let opened = view(cx, &host, Some(session));
    assert_eq!(
        shown(cx, &opened),
        [turn("one", "", true), turn("two", "Reply to two.", false)]
    );
    let (state, input) = cx.update(|cx| {
        let view = opened.read(cx);
        let thread = view.thread();
        (thread.turns()[0].state.clone(), thread.input_state())
    });
    assert_eq!(state, TurnState::Done);
    assert_eq!(input, InputState::Ready);
}

#[ui::test]
fn a_lost_turn_end_does_not_leave_the_composer_busy(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let first = view(cx, &host, None);
    say(cx, &host, &first, "one");
    say(cx, &host, &first, "two");
    let session = host.sessions()[0].clone();
    let log = host.events(&session);
    host.pass_over(&session, seq_of(&log, "turn.end", 0));

    let opened = view(cx, &host, Some(session));
    assert_eq!(
        shown(cx, &opened),
        [
            turn("one", "Reply to one.", true),
            turn("two", "Reply to two.", false)
        ]
    );
    let input = cx.update(|cx| opened.read(cx).thread().input_state());
    assert_eq!(input, InputState::Ready);
}

#[ui::test]
fn a_version_read_passes_a_gap_before_its_fork_point(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let first = view(cx, &host, None);
    say(cx, &host, &first, "one");
    say(cx, &host, &first, "two");
    host.script(ScriptedReply::text("Again to two."));
    cx.update(|cx| first.update(cx, |view, cx| view.regenerate(1, cx)));
    cx.run_until_parked();
    host.finish();
    cx.run_until_parked();

    // The first reply, before the fork point, is passed over on every read.
    let root = host.sessions()[0].clone();
    let log = host.events(&root);
    host.pass_over(&root, seq_of(&log, "assistant", 0));

    let opened = view(cx, &host, Some(root));
    assert_eq!(
        shown(cx, &opened),
        [turn("one", "", true), turn("two", "Again to two.", false)]
    );
    assert_eq!(cx.update(|cx| opened.read(cx).versions(1)), Some((2, 1)));
}

#[ui::test]
fn a_lost_start_of_a_continued_reply_carries_on_its_turn(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let first = view(cx, &host, None);
    host.script(ScriptedReply::text("One two three four.").cut_after(2));
    cx.update(|cx| first.update(cx, |view, cx| view.send("Count".into(), cx)));
    cx.run_until_parked();
    host.finish();
    cx.run_until_parked();
    cx.update(|cx| first.update(cx, |view, cx| view.resume(cx)));
    cx.run_until_parked();
    host.finish();
    cx.run_until_parked();
    let whole = shown(cx, &first);
    assert_eq!(whole.len(), 1, "the continue stays in its turn");

    let session = host.sessions()[0].clone();
    let log = host.events(&session);
    host.pass_over(&session, seq_of(&log, "turn.start", 1));
    let opened = view(cx, &host, Some(session));
    let (prompt, reply, _) = &whole[0];
    assert_eq!(shown(cx, &opened), [turn(prompt, reply, true)]);
}

#[ui::test]
fn a_lost_end_of_the_last_turn_still_marks_it(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let first = view(cx, &host, None);
    say(cx, &host, &first, "one");
    let session = host.sessions()[0].clone();
    let log = host.events(&session);
    host.pass_over(&session, seq_of(&log, "turn.end", 0));

    let opened = view(cx, &host, Some(session));
    assert_eq!(shown(cx, &opened), [turn("one", "Reply to one.", true)]);
}

#[ui::test]
fn a_version_read_whose_fork_point_was_passed_over_still_finds_its_turn(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let first = view(cx, &host, None);
    say(cx, &host, &first, "one");
    say(cx, &host, &first, "two");
    host.script(ScriptedReply::text("Again to two."));
    cx.update(|cx| first.update(cx, |view, cx| view.regenerate(1, cx)));
    cx.run_until_parked();
    host.finish();
    cx.run_until_parked();

    // The fork point is the first turn's end: the gap ends just after it,
    // so the event after the fork point is still known.
    let root = host.sessions()[0].clone();
    let log = host.events(&root);
    host.pass_over(&root, seq_of(&log, "turn.end", 0));
    let opened = view(cx, &host, Some(root));
    assert_eq!(
        shown(cx, &opened),
        [
            turn("one", "Reply to one.", true),
            turn("two", "Again to two.", false)
        ]
    );
    assert_eq!(cx.update(|cx| opened.read(cx).versions(1)), Some((2, 1)));
}
