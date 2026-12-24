// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chat's own window across a restart of a real engine: a chat answered by a
//! real model, pinned, then Chat opened again while the engine is still
//! away. The chat, its history, its pin, the settings and the models come
//! back with nobody asking.
//!
//! Needs `ISONOMIC_ENGINE_SOCKET` and `ISONOMIC_ENGINE_RESTART`, a command
//! that restarts the engine (`docs/real-engine-run.md`); without them it says
//! so and returns. Use a test engine, never a person's: it clears Chat's
//! pins and settings there.

extern crate ui as gpui;

use conversation_host::{ConversationHost as _, SessionQuery};
use conversation_model::TurnState;
use conversation_sdk::SdkHost;
use conversation_ui::ReasoningDisplay;
use isonomic_app::App as _;
use isonomic_chat::settings::GeneralSettings;
use isonomic_chat::store::{SqlStore, Store as _};
use isonomic_chat::{Backend, Chat, ChatShell};
#[cfg(windows)]
use isonomic_client::pipe_connector as engine_connector;
#[cfg(unix)]
use isonomic_client::unix_connector as engine_connector;
use isonomic_client::{AppClient, Client, Options};
use std::rc::Rc;
use std::time::{Duration, Instant};
use ui::test::TestWindowExt as _;
use ui::{AnyWindowHandle, AppContext as _, Entity, SharedString, TestAppContext};

const PROMPT: &str = "Say hello in one word.";

/// How long the engine may take to come back, or a model to answer.
const WAIT: Duration = Duration::from_secs(240);

/// Let Chat's waits pass, at the pace of the clock, until `done` holds.
fn wait_for<T: 'static>(
    cx: &mut TestAppContext,
    view: &Entity<T>,
    what: &str,
    done: impl Fn(&T) -> bool,
) {
    let start = Instant::now();
    let step = Duration::from_millis(20);
    while start.elapsed() < WAIT {
        cx.run_until_parked();
        if view.read_with(cx, |view, _| done(view)) {
            return;
        }
        std::thread::sleep(step);
        cx.executor().advance_clock(step);
    }
    panic!("waited {WAIT:?} for {what}");
}

fn open(cx: &mut TestAppContext, client: &AppClient) -> (AnyWindowHandle, Entity<ChatShell>) {
    let backend = Backend {
        host: Rc::new(SdkHost::new(client.agents()).with_models(client.models())),
        store: Rc::new(SqlStore::new(client.sql())),
        install_model: None,
    };
    cx.update(|cx| {
        let (window, shell) = ui::open_window(Default::default(), cx, |window, cx| {
            cx.new(|cx| ChatShell::new(Some(backend), window, cx))
        })
        .expect("open the test window");
        (window, shell)
    })
}

/// persist.engine-restart
#[ui::test]
fn chat_opened_while_a_real_engine_restarts_shows_everything_once_it_is_back(
    cx: &mut TestAppContext,
) {
    let (Ok(socket), Ok(restart)) = (
        std::env::var("ISONOMIC_ENGINE_SOCKET"),
        std::env::var("ISONOMIC_ENGINE_RESTART"),
    ) else {
        println!(
            "feature: skipped: set ISONOMIC_ENGINE_SOCKET and ISONOMIC_ENGINE_RESTART to restart a real engine"
        );
        return;
    };
    cx.executor().allow_parking();
    cx.update(|cx| {
        ui::init(cx);
        isonomic_chat::init(cx);
    });
    let runtime = tokio::runtime::Runtime::new().expect("a runtime");
    let window = Client::start(
        runtime.handle(),
        engine_connector(socket.as_str()),
        Options::new("chat-restart-features"),
    );
    let client = runtime.block_on(async {
        let mut live = window.live();
        let up = tokio::time::timeout(Duration::from_secs(30), live.wait_for(|l| l.connected));
        assert!(matches!(up.await, Ok(Ok(_))), "the engine did not answer");
        window.scoped(window.grant(Chat::manifest()).await.expect("grant"))
    });
    let kept = GeneralSettings {
        reasoning: ReasoningDisplay::Expanded,
        ..Default::default()
    };
    let store = SqlStore::new(client.sql());
    runtime.block_on(async {
        // An engine just started answers before its database does.
        let mut cleared = store.clear_pins().await;
        for _ in 0..100 {
            if cleared.is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
            cleared = store.clear_pins().await;
        }
        cleared.expect("clear");
        store.save_settings(&kept).await.expect("save");
    });

    // One finished turn, pinned; then Chat closes.
    let (first, shell) = open(cx, &client);
    wait_for(cx, &shell, "the first list", |shell| shell.is_loaded());
    wait_for(cx, &shell, "a model", |shell| {
        shell.catalog().is_some_and(|c| c.can_answer())
    });
    cx.update_window(first, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.set_draft(PROMPT, window, cx));
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .unwrap();
    let thread = shell.read_with(cx, |shell, _| {
        let id = &shell.sessions()[0].id;
        shell.thread(id).cloned().expect("a conversation")
    });
    wait_for(cx, &thread, "the reply", |view| {
        let thread = view.thread();
        let last = thread.turns().last();
        last.is_some_and(|turn| turn.state == TurnState::Done)
    });
    let (id, reply) = thread.read_with(cx, |view, _| {
        let id = SharedString::from(view.session().expect("a session").0);
        (id, view.thread().turns()[0].reply())
    });
    assert!(!reply.is_empty(), "the model answered");
    runtime
        .block_on(store.set_pinned(&id, true))
        .expect("pin the chat");
    drop((shell, thread));
    cx.update_window(first, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();

    // The engine goes away, and Chat opens before it is back.
    let mut restarting = std::process::Command::new("sh")
        .args(["-c", &restart])
        .spawn()
        .expect("run the restart command");
    let sdk = SdkHost::new(client.agents());
    runtime.block_on(async {
        let gone = async {
            while sdk.list(SessionQuery::default()).await.is_ok() {
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
        };
        (tokio::time::timeout(WAIT, gone).await).expect("the engine never went away");
    });
    let (second, shell) = open(cx, &client);
    wait_for(cx, &shell, "a first answer", |shell| shell.is_loaded());
    assert!(
        shell.read_with(cx, |shell, _| shell.load_error().is_some()),
        "Chat opened after the engine was back: this proves nothing"
    );

    wait_for(cx, &shell, "the chat", |shell| {
        shell.load_error().is_none() && shell.sessions().iter().any(|s| s.id == id)
    });
    wait_for(cx, &shell, "the pin", |shell| {
        (shell.sessions().iter()).any(|s| s.id == id && s.pinned)
    });
    wait_for(cx, &shell, "the models", |shell| {
        !shell.models_failed() && shell.catalog().is_some_and(|c| c.can_answer())
    });
    wait_for(cx, &shell, "the settings", |shell| {
        shell.settings_error().is_none() && shell.general_settings() == kept
    });
    cx.update_window(second, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.open_session(id.clone(), window, cx));
    })
    .unwrap();
    let thread = shell.read_with(cx, |shell, _| shell.thread(&id).cloned().expect("a view"));
    wait_for(cx, &thread, "the history", |view| {
        let thread = view.thread();
        let turns = thread.turns();
        turns
            .first()
            .is_some_and(|turn| turn.state == TurnState::Done)
    });
    thread.read_with(cx, |view, _| {
        let thread = view.thread();
        let turn = &thread.turns()[0];
        assert_eq!(turn.prompt, PROMPT);
        assert_eq!(turn.reply(), reply);
    });

    let status = restarting.wait().expect("the restart command");
    assert!(status.success(), "the restart command failed: {status}");
    runtime.block_on(async {
        store.clear_pins().await.expect("clear");
        (store.save_settings(&GeneralSettings::default()).await).expect("defaults");
    });
    println!(
        "feature: a chat, its reply {reply:?}, its pin, the settings and the models came back"
    );
}
