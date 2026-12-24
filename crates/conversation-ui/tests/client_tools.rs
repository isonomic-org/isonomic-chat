// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The app's own tools in a conversation view: on the view's own desk, and
//! on one desk the app shares between its views, which goes on answering a
//! session no view shows any more.

extern crate ui as gpui;

#[path = "assistant/tool.rs"]
mod tool;

use conversation_host::{ConversationHost, HostChannel, ScriptedHost, ScriptedReply, ScriptedTool};
use conversation_model::schema::{SessionId, ToolOutcome, Value};
use conversation_model::{Thread, TurnState};
use conversation_ui::{ClientTool, ConversationCopy, ConversationView, session_tools};
use futures::StreamExt as _;
use std::cell::RefCell;
use std::rc::Rc;
use tool::AddNote;
use ui::{AppContext as _, Entity, TestAppContext};

type Notes = Rc<RefCell<Vec<String>>>;

fn add_note(notes: &Notes) -> Rc<dyn ClientTool> {
    Rc::new(AddNote {
        notes: notes.clone(),
        effects: Vec::new(),
    })
}

/// A reply that calls `add_note` with `text` and waits for the app.
fn noting(text: &str) -> ScriptedReply {
    let input = Value::object([("text", Value::String(text.into()))]);
    ScriptedReply::text("Added.").with_tool(ScriptedTool::ask_tool("add_note", input))
}

fn view(cx: &mut TestAppContext, host: &ScriptedHost) -> Entity<ConversationView> {
    let shared: Rc<dyn ConversationHost> = Rc::new(host.clone());
    let copy = ConversationCopy::default();
    let (view, _) =
        cx.add_window_view(|window, cx| ConversationView::new(shared, "test", copy, window, cx));
    view
}

fn send(cx: &mut TestAppContext, host: &ScriptedHost, view: &Entity<ConversationView>) {
    cx.update(|cx| view.update(cx, |view, cx| view.send("Note it".into(), cx)));
    settle(cx, host);
}

fn settle(cx: &mut TestAppContext, host: &ScriptedHost) {
    for _ in 0..4 {
        cx.run_until_parked();
        host.finish();
    }
    cx.run_until_parked();
}

/// The session's log, folded.
fn log(host: &ScriptedHost, session: &SessionId) -> Thread {
    let updates = futures::executor::block_on(host.subscribe(session, 0)).expect("subscribe");
    let mut updates = updates.ready_chunks(1_000);
    let mut thread = Thread::for_session(session.clone());
    for update in &futures::executor::block_on(updates.next()).expect("a log") {
        thread.apply(update);
    }
    thread
}

#[ui::test]
fn a_view_runs_the_apps_tool_on_its_own_desk(cx: &mut TestAppContext) {
    cx.update(ui::init);
    let (host, notes) = (ScriptedHost::new(), Notes::default());
    let view = view(cx, &host);
    let tools = [add_note(&notes)];
    cx.update(|cx| view.update(cx, |view, cx| view.set_client_tools(&tools, cx)));
    host.script(noting("Milk"));
    send(cx, &host, &view);
    assert_eq!(*notes.borrow(), ["Milk"]);
    cx.update(|cx| {
        let view = view.read(cx);
        let thread = view.thread();
        let turn = &thread.turns()[0];
        assert_eq!(turn.state, TurnState::Done);
        assert_eq!(turn.tools[0].outcome, Some(ToolOutcome::Ok));
        assert_eq!(turn.tools[0].output, "Added \"Milk\".");
    });
}

#[ui::test]
fn views_share_the_apps_desk_and_it_outlives_them(cx: &mut TestAppContext) {
    cx.update(ui::init);
    let (host, notes) = (ScriptedHost::new(), Notes::default());
    let shared: Rc<dyn ConversationHost> = Rc::new(host.clone());
    let channel = Rc::new(HostChannel(shared.clone()));
    let (desk, _serving) = cx.update(|cx| session_tools(shared, channel, cx));
    let tools = [add_note(&notes)];
    let mut sessions = Vec::new();
    for text in ["One", "Two"] {
        let view = view(cx, &host);
        cx.update(|cx| {
            view.update(cx, |view, cx| {
                view.set_session_tools(desk.clone());
                view.set_client_tools(&tools, cx);
            })
        });
        host.script(noting(text));
        send(cx, &host, &view);
        sessions.push(cx.update(|cx| view.read(cx).session()).expect("a session"));
    }
    assert_eq!(*notes.borrow(), ["One", "Two"], "each call ran once");

    // The first view's window closed, and its session goes on.
    for window in cx.windows() {
        cx.update_window(window, |_, window, _| window.remove_window())
            .expect("a window");
    }
    cx.run_until_parked();
    host.script(noting("Three"));
    let content = vec![conversation_model::schema::Block::text("Another")];
    let sent = host.send(&sessions[0], content);
    futures::executor::block_on(sent).expect("send");
    settle(cx, &host);
    assert_eq!(*notes.borrow(), ["One", "Two", "Three"]);
    let thread = log(&host, &sessions[0]);
    assert_eq!(thread.turns()[1].state, TurnState::Done);
    assert_eq!(desk.running(), 0);
}
