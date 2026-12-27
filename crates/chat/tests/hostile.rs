// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A model that writes what it should not: markup, addresses that would be
//! fetched, links that would open a file, and secrets that must not reach
//! a log. `qa/break-it.yaml` says which row each test stands for.

extern crate ui as gpui;

#[path = "support/run.rs"]
#[allow(dead_code)]
mod run;

use conversation_host::{HostError, ScriptedReply, ScriptedTool};
use conversation_model::TurnState;
use conversation_model::schema::Value;
use run::{Run, setup};
use std::sync::{Arc, Mutex, OnceLock};
use ui::http_client::{FakeHttpClient, Response};
use ui::test::TestWindowExt as _;
use ui::{ElementId, InputEvent as _, MouseDownEvent, MouseUpEvent, TestAppContext, point, px};

/// Every address something tries to load from now on.
fn watch(cx: &mut TestAppContext) -> Arc<Mutex<Vec<String>>> {
    let fetched: Arc<Mutex<Vec<String>>> = Arc::default();
    let log = fetched.clone();
    cx.update(|cx| {
        cx.set_http_client(FakeHttpClient::create(move |request| {
            log.lock().unwrap().push(request.uri().to_string());
            let refused = Response::builder().status(403).body(Default::default());
            async move { Ok(refused.unwrap()) }
        }))
    });
    fetched
}

fn draw(chat: &Run, cx: &mut TestAppContext) {
    for _ in 0..3 {
        chat.act(cx, |window, cx| window.render_frame(cx));
    }
}

/// Click all over the text of the last reply: the space over its buttons.
fn click_over_reply(chat: &Run, cx: &mut TestAppContext, index: u64) {
    let actions = ElementId::NamedInteger("reply-actions".into(), index);
    let copy = ElementId::NamedChild(Arc::new(actions), "copy".into());
    let end = chat.act(cx, |window, _| window.find(copy).bounds().origin);
    for up in [12., 20., 28., 36.] {
        for along in [6., 30., 60., 120.] {
            let at = point(end.x + px(along), end.y - px(up));
            chat.act(cx, |window, cx| {
                let down = MouseDownEvent {
                    position: at,
                    click_count: 1,
                    ..Default::default()
                };
                let up = MouseUpEvent {
                    position: at,
                    click_count: 1,
                    ..Default::default()
                };
                window.dispatch_event(down.to_platform_input(), cx);
                window.dispatch_event(up.to_platform_input(), cx);
            });
        }
    }
}

/// B28: nothing a reply holds is fetched or run by drawing it.
#[ui::test]
fn drawing_a_reply_fetches_nothing(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    let fetched = watch(cx);
    let texts = [
        "![a chart](https://images.example/p.png?q=what-you-said)",
        "Look: ![a](http://10.0.0.1/admin.png) and [![b](https://images.example/b.png)](https://a.example)",
        "<img src=\"https://images.example/c.png\"><script src=\"https://images.example/d.js\">alert(1)</script>",
        "<iframe src=\"https://images.example/e\"></iframe>\n\n![f](file:///etc/hosts)",
        "| a |\n| - |\n| ![g](https://images.example/g.png) |",
    ];
    for text in texts {
        host.script(ScriptedReply::text(text));
        chat.ask(cx, "Show me");
        chat.answered(cx);
        draw(&chat, cx);
    }
    let fetched = fetched.lock().unwrap();
    assert!(fetched.is_empty(), "loaded from an address: {fetched:?}");
}

/// B28: a click opens a web page, and never a file or another app.
#[ui::test]
fn only_a_web_link_opens(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    let links = [
        ("file:///etc/hosts", false),
        ("smb://10.0.0.1/share", false),
        ("javascript:alert(1)", false),
        ("some-app://open?do=it", false),
        ("https://a.example/terms", true),
    ];
    for (index, (url, opens)) in links.into_iter().enumerate() {
        host.script(ScriptedReply::text(format!(
            "[Read the terms of the agreement before you sign]({url})"
        )));
        chat.ask(cx, "Where are the terms?");
        chat.answered(cx);
        draw(&chat, cx);
        click_over_reply(&chat, cx, index as u64);
        let opened = cx.opened_url();
        assert_eq!(opened.as_deref(), opens.then_some(url), "{url}");
    }
}

static LINES: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

/// Keeps every line any crate logs, at every level.
struct Keep;

impl log::Log for Keep {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        struct Pairs(String);
        impl<'kvs> log::kv::VisitSource<'kvs> for Pairs {
            fn visit_pair(
                &mut self,
                key: log::kv::Key<'kvs>,
                value: log::kv::Value<'kvs>,
            ) -> Result<(), log::kv::Error> {
                self.0.push_str(&format!(" {key}={value}"));
                Ok(())
            }
        }
        let mut pairs = Pairs(String::new());
        let _ = record.key_values().visit(&mut pairs);
        let line = format!("{}: {}{}", record.target(), record.args(), pairs.0);
        LINES.get_or_init(Mutex::default).lock().unwrap().push(line);
    }

    fn flush(&self) {}
}

/// B26: a token in a prompt, a reply, a call, a result or a refusal is in
/// no log line.
#[ui::test]
fn a_token_reaches_no_log(cx: &mut TestAppContext) {
    let token = "tok_9f8e7d6c5b4a";
    log::set_logger(&Keep).expect("no logger yet");
    log::set_max_level(log::LevelFilter::Trace);
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    let input = || Value::object([("note", Value::from(token))]);

    host.script(ScriptedReply::text(format!("It is {token}.")).with_reasoning(token));
    chat.ask(cx, &format!("My token is {token}"));
    chat.answered(cx);
    let called = ScriptedTool::new("read_note", input(), token).streamed(3);
    host.script(ScriptedReply::text("Read.").with_tool(called));
    chat.ask(cx, "Read it");
    chat.answered(cx);
    let failed = ScriptedTool::new("read_note", input(), token).failing();
    host.script(ScriptedReply::text("It failed.").with_tool(failed));
    chat.ask(cx, "Again");
    chat.answered(cx);
    // A component whose input does not read.
    let shown = ScriptedTool::display("show_table", input());
    host.script(ScriptedReply::text("Here.").with_tool(shown));
    chat.ask(cx, "As a table");
    chat.answered(cx);
    draw(&chat, cx);
    host.script(ScriptedReply::text(token).fail_after(1, token));
    chat.ask(cx, "Once more");
    chat.answered(cx);
    host.refuse_next_send(HostError::new("busy", token));
    chat.ask(cx, "And again");
    chat.answered(cx);
    draw(&chat, cx);

    let lines = LINES.get_or_init(Mutex::default).lock().unwrap();
    let ours: Vec<_> = lines
        .iter()
        .filter(|line| line.starts_with("conversation_") || line.starts_with("isonomic_"))
        .collect();
    assert!(!ours.is_empty(), "the logger hears this app's crates");
    let told: Vec<_> = lines.iter().filter(|line| line.contains(token)).collect();
    assert!(told.is_empty(), "{told:#?}");
}

/// B07 and QA #230: a paste past what the engine takes in one message is
/// held in the composer, never sent, with its words kept; the chat goes on.
#[ui::test]
fn a_paste_too_large_to_send_is_held_and_kept(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    host.script(ScriptedReply::text("Yes."));
    chat.ask(cx, "Begin");
    chat.answered(cx);

    let large = "All of the notes from March. ".repeat(1024 * 1024 / 29);
    assert!(large.chars().count() > conversation_host::files::WORDS_MOST);
    chat.write(cx);
    cx.write_to_clipboard(ui::ClipboardItem::new_string(large.clone()));
    let (paste, all) = if cfg!(target_os = "macos") {
        ("cmd-v", "cmd-a")
    } else {
        ("ctrl-v", "ctrl-a")
    };
    chat.act(cx, |window, cx| {
        window.press(paste, cx);
        window.press("enter", cx);
    });
    chat.answered(cx);
    draw(&chat, cx);
    let state = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let shell = chat.shell.read(cx);
            let id = shell.facts(cx).chat.expect("a chat");
            let view = shell.thread(&id).expect("its conversation").read(cx);
            let thread = view.thread();
            let last = thread.turns().last().expect("a turn");
            let held = view.composer_text(cx).len();
            (thread.turns().len(), last.state.clone(), held)
        })
    };
    let (turns, _, held) = state(cx);
    assert_eq!(turns, 1, "nothing more went to the engine");
    assert_eq!(held, large.len(), "the person's words are still there");

    chat.act(cx, |window, cx| {
        window.press(all, cx);
        window.press("backspace", cx);
    });
    host.script(ScriptedReply::text("Still here."));
    chat.ask(cx, "And now?");
    chat.answered(cx);
    let (turns, last, _) = state(cx);
    assert_eq!((turns, last), (2, TurnState::Done));
}
