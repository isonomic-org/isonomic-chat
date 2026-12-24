// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chat's answers go with the person's token, asked of the window as Chat
//! really asks it: the engine takes none without one, and the window gives
//! one only inside the person's input. The SDK's test window gives none for
//! an ask card's answer (`docs/requests.md` O33), so those are tested in
//! `conversation-sdk`.

extern crate ui as gpui;

mod support;

use conversation_model::{Reply, TurnState};
use conversation_ui::{ConversationEvent, ConversationView};
use isonomic_app::testing::{OpenApp, TestHost, wait_until};
use isonomic_chat::Chat;
use std::cell::RefCell;
use std::rc::Rc;
use ui::test::TestWindowExt as _;
use ui::{AppContext as _, Entity, TestAppContext};

/// Chat open on a new chat whose model calls `tool` with `input`, then
/// says `after`; the conversation once it waits on the person.
fn asked(
    cx: &mut TestAppContext,
    host: &TestHost,
    (tool, input): (&str, &str),
    after: &str,
) -> (OpenApp, Entity<ConversationView>) {
    cx.update(ui::init);
    host.engine().agents().with(|memory| {
        memory.model.calls(&[(tool, input)]);
        memory.model.text(after);
        memory.model.text("A title");
    });
    support::name_engine_models(host);
    let app = host.open::<Chat>(cx);
    let chat = app.root::<Chat>(cx);
    let shell = chat.read_with(cx, |chat, _| chat.shell().clone());
    wait_until(cx, &shell, |shell| {
        shell.is_loaded() && shell.catalog().is_some()
    });
    cx.update_window(app.window.into(), |_, window, cx| {
        shell.update(cx, |shell, cx| shell.set_draft("Plan a trip", window, cx));
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .unwrap();
    let view = shell.read_with(cx, |shell, _| {
        let id = shell.sessions()[0].id.clone();
        shell.thread(&id).cloned().expect("a conversation")
    });
    wait_until(cx, &view, |view| view.open_ask().is_some());
    (app, view)
}

const QUESTION: (&str, &str) = ("ask_user", r#"{"prompt":"Which city?"}"#);

/// What the view was refused, as it tells the window.
fn refusals(cx: &mut TestAppContext, view: &Entity<ConversationView>) -> Rc<RefCell<Vec<String>>> {
    let told = Rc::<RefCell<Vec<String>>>::default();
    let into = told.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event, _| {
            if let ConversationEvent::HostError(message) = event {
                into.borrow_mut().push(message.to_string());
            }
        })
        .detach();
    });
    told
}

fn done(cx: &mut TestAppContext, view: &Entity<ConversationView>, reply: &str) {
    wait_until(cx, view, |view| {
        let thread = view.thread();
        (thread.turns().last()).is_some_and(|turn| turn.state == TurnState::Done)
    });
    view.read_with(cx, |view, _| {
        assert!(view.open_ask().is_none());
        assert_eq!(view.thread().turns()[0].reply(), reply);
    });
}

#[ui::test]
fn a_question_is_answered_with_the_windows_token(cx: &mut TestAppContext) {
    let host = TestHost::new();
    let (_app, view) = asked(cx, &host, QUESTION, "Lisbon it is.");
    let answer = || Reply::Answered {
        selected: Vec::new(),
        text: Some("Lisbon".into()),
    };

    // Not the person's input: the window gives no token, and the question
    // stays open for them.
    let told = refusals(cx, &view);
    view.update(cx, |view, cx| view.answer(answer(), cx));
    wait_until(cx, &view, |view| view.pending_requests() == 0);
    assert_eq!(*told.borrow(), ["Try again from this window."]);
    view.read_with(cx, |view, _| assert!(view.open_ask().is_some()));

    host.user_input(|| view.update(cx, |view, cx| view.answer(answer(), cx)));
    done(cx, &view, "Lisbon it is.");
}

#[ui::test]
fn a_question_is_skipped_with_the_windows_token(cx: &mut TestAppContext) {
    let host = TestHost::new();
    let (_app, view) = asked(cx, &host, QUESTION, "I will choose.");
    host.user_input(|| view.update(cx, |view, cx| view.answer(Reply::Skipped, cx)));
    done(cx, &view, "I will choose.");
}

/// A message typed while a question is open skips it and then goes, on the
/// one token the window gives for that key press.
#[ui::test]
fn a_message_sent_instead_moves_on_from_the_question(cx: &mut TestAppContext) {
    let host = TestHost::new();
    let (_app, view) = asked(cx, &host, QUESTION, "Never mind, then.");
    host.engine().agents().reply("Porto is lovely.");
    host.user_input(|| view.update(cx, |view, cx| view.send("Tell me about Porto".into(), cx)));
    wait_until(cx, &view, |view| {
        let thread = view.thread();
        (thread.turns().get(1)).is_some_and(|turn| turn.state == TurnState::Done)
    });
    view.read_with(cx, |view, _| {
        assert_eq!(view.thread().turns()[1].prompt, "Tell me about Porto");
    });
}
