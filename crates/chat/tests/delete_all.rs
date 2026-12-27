// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Delete all chats (story 12): it asks first, and only Delete all deletes.
//! On a backend every chat is archived in the host and every pin cleared;
//! if the host refuses one, the list shows what it still holds and only
//! the archived chats lose their pins. A chat the host has not named yet
//! is never sent under its local id: it is archived once it has a session.

extern crate ui as gpui;

use conversation_host::{HostError, NewSession, ScriptedHost, ScriptedReply, SessionQuery};
use conversation_model::schema::SessionId;
use futures::executor::block_on;
use isonomic_chat::store::{MemoryStore, Store as _};
use isonomic_chat::{Backend, ChatShell, ConversationHost, Route};
use std::rc::Rc;
use ui::test::TestWindowExt as _;
use ui::{
    AppContext as _, Bounds, Entity, SharedString, TestAppContext, WindowBounds, WindowHandle,
    WindowOptions, base::Root, px, size,
};

/// The shell on the example chats, or on `backend`.
fn open(
    cx: &mut TestAppContext,
    backend: Option<Backend>,
) -> (WindowHandle<Root>, Entity<ChatShell>) {
    cx.update(|cx| {
        ui::init(cx);
        isonomic_chat::init(cx);
    });
    let opened = cx.update(|cx| {
        let (window, shell) = ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Default::default(),
                    size: size(px(1400.), px(900.)),
                })),
                ..Default::default()
            },
            cx,
            |window, cx| cx.new(|cx| ChatShell::new(backend, window, cx)),
        )
        .expect("open the test window");
        (window.downcast::<Root>().expect("a root view"), shell)
    });
    cx.run_until_parked();
    opened
}

fn backend(host: &ScriptedHost, store: &Rc<MemoryStore>) -> Option<Backend> {
    Some(Backend {
        host: Rc::new(host.clone()) as Rc<dyn ConversationHost>,
        store: store.clone(),
        install_model: None,
    })
}

fn chat(host: &ScriptedHost, title: &str) -> SharedString {
    let new = NewSession {
        preset: "chat".into(),
        title: Some(title.into()),
        model: None,
        components: None,
    };
    block_on(host.create(new)).unwrap().0.into()
}

fn count(cx: &mut TestAppContext, shell: &Entity<ChatShell>) -> usize {
    shell.read_with(cx, |shell, _| shell.sessions().len())
}

fn press(cx: &mut TestAppContext, window: WindowHandle<Root>, key: &str) {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.press(key, cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// Ask to delete every chat and draw the dialog.
fn ask(cx: &mut TestAppContext, window: WindowHandle<Root>, shell: &Entity<ChatShell>) {
    cx.update_window(window.into(), |_, window, cx| {
        shell.update(cx, |shell, cx| shell.confirm_delete_all(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

fn confirming(cx: &mut TestAppContext, shell: &Entity<ChatShell>) -> bool {
    shell.read_with(cx, |shell, _| shell.confirming_delete_all())
}

#[ui::test]
fn delete_all_waits_for_the_person(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, None);
    let before = count(cx, &shell);
    assert!(before > 1, "the example chats are listed");
    ask(cx, window, &shell);
    assert_eq!(count(cx, &shell), before, "asking deletes nothing");
    assert!(confirming(cx, &shell));
    press(cx, window, "enter");
    assert_eq!(count(cx, &shell), 0, "Delete all removes every chat");
    assert!(!confirming(cx, &shell));
}

#[ui::test]
fn escape_keeps_every_chat(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, None);
    let before = count(cx, &shell);
    ask(cx, window, &shell);
    press(cx, window, "escape");
    assert_eq!(count(cx, &shell), before, "Escape keeps the chats");
    assert!(!confirming(cx, &shell));
}

#[ui::test]
fn with_no_chats_there_is_nothing_to_ask(cx: &mut TestAppContext) {
    let (window, shell) = open(
        cx,
        backend(&ScriptedHost::new(), &Rc::new(MemoryStore::default())),
    );
    ask(cx, window, &shell);
    assert!(!confirming(cx, &shell), "no chats, no dialog");
}

#[ui::test]
fn every_chat_is_archived_and_every_pin_cleared(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let store = Rc::new(MemoryStore::default());
    let lisbon = chat(&host, "Lisbon");
    chat(&host, "Porto");
    chat(&host, "Faro");
    let (window, shell) = open(cx, backend(&host, &store));
    assert_eq!(count(cx, &shell), 3);
    cx.update_window(window.into(), |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.set_pinned(&lisbon, true, cx);
            shell.open_session(lisbon.clone(), window, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();

    ask(cx, window, &shell);
    press(cx, window, "enter");
    assert_eq!(count(cx, &shell), 0);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.route().clone()),
        Route::Home,
        "the open chat was deleted, so the panel goes home"
    );
    let left = block_on(host.list(SessionQuery::default())).unwrap();
    assert!(left.is_empty(), "the host archived every chat: {left:?}");
    assert!(block_on(store.pins()).unwrap().is_empty(), "no pins left");
    assert!(shell.read_with(cx, |shell, _| shell.save_error().is_none()));

    // A reload does not bring any back.
    shell.update(cx, |shell, cx| shell.reload(cx));
    cx.run_until_parked();
    assert_eq!(count(cx, &shell), 0);
}

#[ui::test]
fn a_chat_the_host_refuses_comes_back(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let store = Rc::new(MemoryStore::default());
    chat(&host, "Lisbon");
    chat(&host, "Porto");
    let (window, shell) = open(cx, backend(&host, &store));
    assert_eq!(count(cx, &shell), 2);

    host.refuse_next_write(HostError::new("unavailable", "The engine is busy."));
    ask(cx, window, &shell);
    press(cx, window, "enter");
    let error = shell.read_with(cx, |shell, _| shell.save_error().cloned());
    assert_eq!(error.as_deref(), Some("The engine is busy."));
    assert_eq!(
        count(cx, &shell),
        1,
        "the list shows the one chat the host still holds"
    );
}

/// Send `text` from home, without waiting for the host's answer.
fn send(
    cx: &mut TestAppContext,
    window: WindowHandle<Root>,
    shell: &Entity<ChatShell>,
    text: &str,
) {
    cx.update_window(window.into(), |_, window, cx| {
        shell.update(cx, |shell, cx| shell.set_draft(text, window, cx));
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("the window is open");
}

#[ui::test]
fn only_the_archived_chats_lose_their_pins(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let store = Rc::new(MemoryStore::default());
    let lisbon = chat(&host, "Lisbon");
    let porto = chat(&host, "Porto");
    let (window, shell) = open(cx, backend(&host, &store));
    shell.update(cx, |shell, cx| {
        shell.set_pinned(&lisbon, true, cx);
        shell.set_pinned(&porto, true, cx);
    });
    cx.run_until_parked();
    assert_eq!(block_on(store.pins()).unwrap().len(), 2);

    // The first archive is refused; the other goes through.
    host.refuse_next_write(HostError::new("unavailable", "The engine is busy."));
    ask(cx, window, &shell);
    press(cx, window, "enter");
    let left = block_on(host.list(SessionQuery::default())).unwrap();
    assert_eq!(left.len(), 1, "one chat was refused: {left:?}");
    let kept = left[0].id.0.clone();
    assert_eq!(
        block_on(store.pins()).unwrap(),
        std::slice::from_ref(&kept),
        "the chat still there keeps its pin; the archived one loses its"
    );
    let listed = shell.read_with(cx, |shell, _| {
        (shell.sessions().iter())
            .map(|s| (s.id.to_string(), s.pinned))
            .collect::<Vec<_>>()
    });
    assert_eq!(listed, [(kept, true)]);
}

#[ui::test]
fn only_the_archived_chats_stop_writing(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let store = Rc::new(MemoryStore::default());
    let (window, shell) = open(cx, backend(&host, &store));
    for text in ["Lisbon", "Porto"] {
        host.script(ScriptedReply::text("One two three four five six seven."));
        cx.update_window(window.into(), |_, window, cx| {
            shell.update(cx, |shell, cx| shell.new_chat(window, cx));
        })
        .unwrap();
        send(cx, window, &shell, text);
        cx.run_until_parked();
    }
    let ids = host.sessions();
    assert_eq!(ids.len(), 2);
    assert!(host.is_busy(), "both are writing");

    host.refuse_next_write(HostError::new("unavailable", "The engine is busy."));
    ask(cx, window, &shell);
    press(cx, window, "enter");
    let left = block_on(host.list(SessionQuery::default())).unwrap();
    assert_eq!(left.len(), 1, "one chat was refused: {left:?}");
    let stopped = |id: &SessionId| format!("{:?}", host.events(id)).contains("Cancelled");
    for id in &ids {
        let kept = left[0].id == *id;
        assert_eq!(stopped(id), !kept, "only the archived chat stops: {id:?}");
    }
}

#[ui::test]
fn a_chat_the_host_never_named_is_not_sent_to_it(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let store = Rc::new(MemoryStore::default());
    chat(&host, "Lisbon");
    let (window, shell) = open(cx, backend(&host, &store));
    // Its session could not be created: it stays under its local id.
    host.refuse_create(HostError::new("unavailable", "The engine is busy."));
    send(cx, window, &shell, "Hello");
    cx.run_until_parked();
    assert_eq!(count(cx, &shell), 2);
    let local = shell.read_with(cx, |shell, _| shell.sessions()[0].id.clone());
    assert!(local.starts_with("new-"), "{local}");

    ask(cx, window, &shell);
    press(cx, window, "enter");
    assert_eq!(count(cx, &shell), 0);
    let error = shell.read_with(cx, |shell, _| shell.save_error().cloned());
    assert_eq!(error, None, "the host was asked only about its own chat");
    assert!(
        block_on(host.list(SessionQuery::default()))
            .unwrap()
            .is_empty()
    );
    shell.update(cx, |shell, cx| shell.reload(cx));
    cx.run_until_parked();
    assert_eq!(count(cx, &shell), 0);
}

#[ui::test]
fn a_chat_deleted_before_the_host_names_it_is_archived_after(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let store = Rc::new(MemoryStore::default());
    chat(&host, "Lisbon");
    let (window, shell) = open(cx, backend(&host, &store));
    // Sent and deleted before the host answers the create.
    send(cx, window, &shell, "Hello");
    assert_eq!(host.sessions().len(), 1, "the new chat has no session yet");
    cx.update_window(window.into(), |_, window, cx| {
        shell.update(cx, |shell, cx| shell.delete_all_sessions(window, cx));
    })
    .unwrap();
    cx.run_until_parked();

    assert_eq!(host.sessions().len(), 2, "the host created its session");
    let left = block_on(host.list(SessionQuery::default())).unwrap();
    assert!(left.is_empty(), "and it was archived: {left:?}");
    assert!(shell.read_with(cx, |shell, _| shell.save_error().is_none()));
    shell.update(cx, |shell, cx| shell.reload(cx));
    cx.run_until_parked();
    assert_eq!(count(cx, &shell), 0, "a reload does not bring it back");
}

#[ui::test]
fn one_chat_deleted_before_the_host_names_it_is_archived_after(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let store = Rc::new(MemoryStore::default());
    let (window, shell) = open(cx, backend(&host, &store));
    send(cx, window, &shell, "Hello");
    let local = shell.read_with(cx, |shell, _| shell.sessions()[0].id.clone());
    cx.update_window(window.into(), |_, window, cx| {
        shell.update(cx, |shell, cx| shell.delete_session(&local, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    assert!(shell.read_with(cx, |shell, _| shell.save_error().is_none()));
    assert_eq!(host.sessions().len(), 1);
    assert!(
        block_on(host.list(SessionQuery::default()))
            .unwrap()
            .is_empty()
    );
    shell.update(cx, |shell, cx| shell.reload(cx));
    cx.run_until_parked();
    assert_eq!(count(cx, &shell), 0);
}
