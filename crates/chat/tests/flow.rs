// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The way a person goes through Chat, start to end: ask, answer what is
//! asked back, stop a reply, quit, start again and find the chat. Every step
//! uses only what the window shows (ids, keys) and what Chat says of itself
//! ([`Facts`]), so that the same steps can be made in the real app.

extern crate ui as gpui;

#[path = "support/run.rs"]
#[allow(dead_code)]
mod run;

use conversation_host::{HostError, ScriptedReply, ScriptedTool};
use conversation_model::schema::Value;
use isonomic_chat::{Facts, Link, Waiting};
use run::{Run, setup};
use ui::TestAppContext;

/// flow.ask-stop-quit-find
#[ui::test]
fn ask_stop_quit_start_and_find_the_chat_again(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    let home = Facts {
        chat: None,
        streaming: false,
        waiting: None,
        link: Link::Up,
        model: Some("small".into()),
    };
    assert_eq!(chat.facts(cx), home);

    // Ask, and read the answer.
    host.script(ScriptedReply::text("Take the early tram.").with_title("Lisbon by tram"));
    chat.ask(cx, "How do I get to the airport?");
    let now = chat.facts(cx);
    assert!(now.streaming && now.chat.is_some(), "{now:?}");
    chat.answered(cx);
    assert!(!chat.facts(cx).streaming);
    let first = (
        "How do I get to the airport?".to_owned(),
        "Take the early tram.".to_owned(),
    );
    assert_eq!(chat.reads(cx), std::slice::from_ref(&first));

    // Stop the next reply part way: what came stays.
    host.script(ScriptedReply::text("One two three four five six seven."));
    chat.ask(cx, "And back?");
    host.pump(3);
    cx.run_until_parked();
    assert!(chat.facts(cx).streaming);
    chat.click(cx, "stop");
    chat.answered(cx);
    assert!(!chat.facts(cx).streaming);
    let read = chat.reads(cx);
    assert_eq!(read.len(), 2);
    assert_eq!(read[1].1.trim(), "One two three");

    // Quit and start: the chat is in the sidebar, whole.
    chat.quit(cx);
    let chat = Run::start(cx, &host, &store);
    assert_eq!(chat.facts(cx).chat, None, "it starts on home");
    let rows = chat.rows(cx);
    assert_eq!(rows.len(), 1, "{rows:?}");
    chat.click(cx, rows[0].clone());
    let now = chat.facts(cx);
    assert!(now.chat.is_some() && !now.streaming);
    assert_eq!(now.model.as_deref(), Some("small"));
    let again = chat.reads(cx);
    assert_eq!(again[0], first);
    assert_eq!(again, read);

    // It goes on where it was.
    host.script(ScriptedReply::text("The same line, the other way."));
    chat.ask(cx, "So how do I get back?");
    chat.answered(cx);
    assert_eq!(chat.reads(cx).len(), 3);
}

/// flow.asked-back
#[ui::test]
fn a_question_and_an_approval_are_answered_on_screen(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    let ask = ScriptedTool::question("Which day?", &[("mon", "Monday"), ("tue", "Tuesday")]);
    host.script(ScriptedReply::text("Booked.").with_tool(ask));
    chat.ask(cx, "Book the tram");
    chat.answered(cx);
    assert_eq!(chat.facts(cx).waiting, Some(Waiting::Answer));

    // A message in its place moves on, and nothing waits any more.
    host.script(ScriptedReply::text("As you like."));
    chat.ask(cx, "Never mind the day");
    chat.answered(cx);
    chat.answered(cx);
    assert_eq!(chat.facts(cx).waiting, None);

    let send = ScriptedTool::new("send_mail", Value::object([("to", "Dana".into())]), "sent")
        .asking("Send the mail to Dana");
    host.script(ScriptedReply::text("I did not send it.").with_tool(send));
    chat.ask(cx, "Tell Dana");
    chat.answered(cx);
    let now = chat.facts(cx);
    assert_eq!(now.waiting, Some(Waiting::Approval), "{now:?}");
    let deny = chat.shows(cx, |id| id.starts_with("approval-") && id.ends_with("deny"));
    assert_eq!(deny.len(), 1, "{deny:?}");
    chat.click(cx, deny[0].clone());
    chat.answered(cx);
    let now = chat.facts(cx);
    assert_eq!((now.waiting, now.streaming), (None, false));
    let read = chat.reads(cx);
    assert_eq!(read.last().expect("a turn").1, "I did not send it.");
}

/// flow.engine-away: the facts follow the engine, and carry no words.
#[ui::test]
fn the_facts_say_when_the_engine_is_away(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    host.refuse_list(HostError::new("capability_denied", "Not allowed."));
    let chat = Run::start(cx, &host, &store);
    let facts = chat.facts(cx);
    assert_eq!(facts.link, Link::Away);
    let named = facts.named();
    assert_eq!(
        named.clone().map(|(name, _)| name),
        ["chat", "streaming", "waiting", "link", "model"]
    );
    assert_eq!(named[3].1, "away");
}

/// flow.quit-mid-reply: the engine goes on without the window, and what was
/// sent is there once.
#[ui::test]
fn a_quit_mid_reply_loses_and_repeats_nothing(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    host.script(ScriptedReply::text("One two three four five six seven."));
    chat.ask(cx, "Count to seven");
    host.pump(3);
    cx.run_until_parked();
    assert!(chat.facts(cx).streaming);
    chat.quit(cx);

    let chat = Run::start(cx, &host, &store);
    let rows = chat.rows(cx);
    assert_eq!(rows.len(), 1, "{rows:?}");
    chat.click(cx, rows[0].clone());
    assert!(chat.facts(cx).streaming, "it is still being written");
    // What was written before is not sent again until the reply is whole, so
    // for now it reads from its middle (docs/requests.md O39).
    host.pump(2);
    cx.run_until_parked();
    assert_eq!(chat.reads(cx)[0].1.trim(), "four five");
    chat.answered(cx);
    let whole = ("Count to seven", "One two three four five six seven.");
    let read = chat.reads(cx);
    let read: Vec<_> = read.iter().map(|(p, r)| (p.as_str(), r.trim())).collect();
    assert_eq!(read, [whole]);
    assert!(!chat.facts(cx).streaming);
}

/// flow.dropped-mid-reply: the connection drops while a reply is written;
/// Chat says so, connects again by itself and misses nothing.
#[ui::test]
fn a_connection_dropped_mid_reply_comes_back_whole(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    host.script(ScriptedReply::text("One two three four five six seven."));
    chat.ask(cx, "Count to seven");
    host.pump(3);
    cx.run_until_parked();
    host.disconnect();
    cx.run_until_parked();
    assert_eq!(chat.facts(cx).link, Link::Away);
    for _ in 0..20 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(500));
        cx.run_until_parked();
    }
    assert_eq!(chat.facts(cx).link, Link::Up);
    chat.answered(cx);
    let read = chat.reads(cx);
    assert_eq!(read.len(), 1);
    assert_eq!(read[0].1.trim(), "One two three four five six seven.");
}
