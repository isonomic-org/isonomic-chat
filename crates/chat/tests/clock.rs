// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The time on Chat's screens is the app's clock, so a UI test can stop it
//! and move it, and a window left open tells the time as it is.

extern crate ui as gpui;

#[path = "support/run.rs"]
#[allow(dead_code)]
mod run;

use chrono::{Local, TimeZone as _};
use conversation_host::ScriptedReply;
use run::{Run, setup};
use std::time::Duration;
use ui::TestAppContext;
use ui::test::TestQueryExt as _;

fn hours(cx: &mut TestAppContext, by: u64) {
    cx.update(|cx| {
        ui::clock::advance(cx, Duration::from_secs(by * 60 * 60)).expect("a time to come");
        cx.refresh_windows();
    });
}

/// What the elements on screen say they are.
fn names(chat: &Run, cx: &mut TestAppContext) -> Vec<String> {
    chat.act(cx, |window, _| {
        let all = window.elements().into_iter();
        all.filter_map(|element| Some(element.label()?.to_owned()))
            .collect()
    })
}

#[ui::test]
fn the_greeting_follows_the_day(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let morning = Local.with_ymd_and_hms(2026, 12, 23, 9, 0, 0).single();
    let morning = morning.expect("a time that is").into();
    cx.update(|cx| ui::clock::pin(cx, morning));
    let chat = Run::start(cx, &host, &store);
    for greeting in ["Good morning", "Good afternoon", "Good evening"] {
        let names = names(&chat, cx);
        assert!(names.iter().any(|name| name == greeting), "{names:?}");
        hours(cx, 5);
    }
}

#[ui::test]
fn search_says_how_long_ago_a_chat_was_by_the_apps_clock(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    host.script(ScriptedReply::text("Yes."));
    chat.ask(cx, "Begin");
    chat.answered(cx);
    hours(cx, 3);
    chat.click(cx, "chat-search");
    let names = names(&chat, cx);
    assert!(names.iter().any(|name| name == "3h"), "{names:?}");
}
