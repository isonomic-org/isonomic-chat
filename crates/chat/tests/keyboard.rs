// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! B04: a chat from start to end with the keyboard alone. No test here
//! clicks: what Tab cannot reach, a person without a mouse cannot use.

extern crate ui as gpui;

#[path = "support/run.rs"]
#[allow(dead_code)]
mod run;

use conversation_host::{ScriptedReply, ScriptedTool};
use conversation_model::schema::Value;
use isonomic_chat::Waiting;
use run::{Run, setup};
use ui::TestAppContext;
use ui::test::{TestQueryExt as _, TestWindowExt as _};

/// Tab until an element has the keyboard whose id is `id`, or ends in it.
fn tab_to(chat: &Run, cx: &mut TestAppContext, id: &str) {
    let mut met = Vec::new();
    for _ in 0..80 {
        let at = chat.act(cx, |window, cx| {
            window.press("tab", cx);
            window.render_frame(cx);
            let all = window.elements().into_iter();
            // Not `focused()`: it panics on a row the kit cannot watch.
            all.filter(|element| format!("{element:?}").contains("focused: Some(true)"))
                .max_by_key(|element| element.path().len())
                .map(|element| element.path().iter().map(|id| id.to_string()).collect())
        });
        let path: Vec<String> = at.unwrap_or_default();
        if path
            .iter()
            .any(|part| part == id || part.ends_with(&format!("-{id}")))
        {
            return;
        }
        met.push(path.last().cloned().unwrap_or_default());
    }
    panic!("Tab never reaches {id}; it met {met:?}");
}

/// The key held for the app's own keys here.
fn held() -> &'static str {
    if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    }
}

fn press(chat: &Run, cx: &mut TestAppContext, key: &str) {
    chat.act(cx, |window, cx| window.press(key, cx));
}

fn say(chat: &Run, cx: &mut TestAppContext, words: &str) {
    chat.act(cx, |window, cx| window.input(words, cx));
    press(chat, cx, "enter");
}

#[ui::test]
fn a_chat_from_start_to_end_without_a_mouse(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);

    // Focus is only followed in the window in front.
    chat.act(cx, |window, _| window.activate_window());

    // Write and send. From here on the composer is where the keyboard is.
    tab_to(&chat, cx, "input-state");
    host.script(ScriptedReply::text("One two three four five."));
    say(&chat, cx, "Count to five");
    host.pump(2);
    cx.run_until_parked();

    // Stop, and go on typing.
    tab_to(&chat, cx, "stop");
    press(&chat, cx, "enter");
    chat.answered(cx);
    assert!(!chat.facts(cx).streaming);
    assert_eq!(chat.reads(cx)[0].1.trim(), "One two");

    // Answer a question.
    let ask = ScriptedTool::question("Which day?", &[("mon", "Monday"), ("tue", "Tuesday")]);
    host.script(ScriptedReply::text("Booked.").with_tool(ask));
    // No Tab: with Stop gone, the composer has the keyboard again.
    say(&chat, cx, "Book the tram");
    chat.answered(cx);
    assert_eq!(chat.facts(cx).waiting, Some(Waiting::Answer));
    tab_to(&chat, cx, "question-card");
    press(&chat, cx, "down");
    press(&chat, cx, "enter");
    chat.answered(cx);
    assert_eq!(host.answers().len(), 1);
    assert_eq!(chat.facts(cx).waiting, None);

    // Approve a call.
    let send = ScriptedTool::new("send_mail", Value::Null, "sent").asking("Send the mail to Dana");
    host.script(ScriptedReply::text("Sent.").with_tool(send));
    tab_to(&chat, cx, "composer");
    say(&chat, cx, "Tell Dana");
    chat.answered(cx);
    assert_eq!(chat.facts(cx).waiting, Some(Waiting::Approval));
    tab_to(&chat, cx, "approve");
    press(&chat, cx, "enter");
    chat.answered(cx);
    assert_eq!(chat.facts(cx).waiting, None);
    assert_eq!(chat.reads(cx).last().expect("a turn").1, "Sent.");

    // A second chat, and back to the first.
    let first = chat.facts(cx).chat.expect("a chat");
    press(&chat, cx, &format!("{}-shift-o", held()));
    assert_eq!(chat.facts(cx).chat, None);
    host.script(ScriptedReply::text("Yes.").with_title("Another matter"));
    // The field, not the model picker beside Send in home's composer.
    tab_to(&chat, cx, "input-state");
    say(&chat, cx, "Another matter");
    chat.answered(cx);
    press(&chat, cx, "alt-down");
    assert_eq!(chat.facts(cx).chat.as_ref(), Some(&first));
    host.script(ScriptedReply::text("Still here."));
    say(&chat, cx, "And this one?");
    chat.answered(cx);
    assert_eq!(chat.reads(cx).last().expect("a turn").1, "Still here.");

    // Search for the other one.
    press(&chat, cx, &format!("{}-shift-k", held()));
    chat.act(cx, |window, cx| window.input("Another", cx));
    press(&chat, cx, "enter");
    let found = chat.facts(cx).chat.expect("a chat");
    assert_ne!(found, first, "search opened the other chat");
}
