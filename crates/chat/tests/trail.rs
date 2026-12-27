// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Back and forward through the screens gone to.

extern crate ui as gpui;

#[path = "support/run.rs"]
#[allow(dead_code)]
mod run;

use conversation_host::ScriptedReply;
use isonomic_chat::Route;
use run::{Run, setup};
use ui::TestAppContext;
use ui::test::TestWindowExt as _;

/// The back key, as Chat binds it.
#[cfg(target_os = "macos")]
const BACK: &str = "cmd-[";
#[cfg(not(target_os = "macos"))]
const BACK: &str = "alt-left";

/// The forward key, as Chat binds it.
#[cfg(target_os = "macos")]
const FORWARD: &str = "cmd-]";
#[cfg(not(target_os = "macos"))]
const FORWARD: &str = "alt-right";

fn route(run: &Run, cx: &mut TestAppContext) -> Route {
    cx.update(|cx| run.shell.read(cx).route().clone())
}

#[ui::test]
fn back_and_forward_walk_the_screens_and_skip_a_deleted_chat(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let run = Run::start(cx, &host, &store);
    assert!(cx.update(|cx| !run.shell.read(cx).can_go_back()));
    host.script(ScriptedReply::text("Hello."));
    run.ask(cx, "Hi");
    run.answered(cx);
    let chat = run.facts(cx).chat.expect("a chat is open");
    let in_chat = Route::Session(chat.clone());
    run.act(cx, |window, cx| {
        run.shell.update(cx, |shell, cx| {
            shell.open_projects(cx);
            shell.go_back(window, cx);
        })
    });
    assert_eq!(route(&run, cx), in_chat);
    run.act(cx, |window, cx| {
        run.shell.update(cx, |shell, cx| shell.go_back(window, cx))
    });
    assert_eq!(route(&run, cx), Route::Home);
    // Forward from home, by its key.
    run.act(cx, |window, cx| window.press(FORWARD, cx));
    assert_eq!(route(&run, cx), in_chat);
    // Deleted, the chat is passed over: back from Projects goes home.
    run.act(cx, |window, cx| {
        run.shell.update(cx, |shell, cx| {
            shell.open_projects(cx);
            shell.open_session(chat.clone(), window, cx);
            shell.delete_current(window, cx);
            shell.open_projects(cx);
            shell.go_back(window, cx);
        })
    });
    assert_eq!(route(&run, cx), Route::Home);
}

/// Back and forward from the message box leave what is typed there alone.
#[ui::test]
fn the_keys_go_back_from_the_message_box(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let run = Run::start(cx, &host, &store);
    host.script(ScriptedReply::text("Hello."));
    run.ask(cx, "Hi");
    run.answered(cx);
    let chat = run.facts(cx).chat.expect("a chat is open");
    run.act(cx, |window, cx| window.input("Draft", cx));
    run.act(cx, |window, cx| window.press(BACK, cx));
    assert_eq!(route(&run, cx), Route::Home);
    run.act(cx, |window, cx| window.press(FORWARD, cx));
    assert_eq!(route(&run, cx), Route::Session(chat.clone()));
    let draft = cx.update(|cx| {
        let shell = run.shell.read(cx);
        shell
            .thread(&chat)
            .expect("open")
            .read(cx)
            .composer_text(cx)
    });
    assert_eq!(draft, "Draft");
}
