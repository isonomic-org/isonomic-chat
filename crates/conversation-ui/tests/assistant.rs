// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The assistant panel with a fake client tool, against a host whose model
//! calls it and waits: the tool is registered when a session starts, each
//! call runs once and its answer goes back, a call that acts waits for an
//! allowed approval, a denied one never runs, and a call to a tool the app
//! does not have gets an error. The conversation view is the kit's own,
//! unchanged.

extern crate ui as gpui;

#[path = "assistant/host.rs"]
mod host;
#[path = "assistant/tool.rs"]
mod tool;

use conversation_host::ConversationHost;
use conversation_model::schema::{Block, CallId, Decision, Effect, ToolKind, ToolOutcome, Value};
use conversation_model::{Turn, TurnState};
use conversation_ui::{
    AssistantCopy, AssistantEvent, AssistantPanel, ClientChannel, ClientTool, ConversationEvent,
    assistant_part_id, tool_row_id,
};
use host::{FakeHost, Script};
use std::cell::RefCell;
use std::rc::Rc;
use tool::AddNote;
use ui::test::TestWindowExt as _;
use ui::{
    AppContext as _, Bounds, ElementId, Entity, TestAppContext, WindowBounds, WindowHandle,
    WindowOptions, base::Root, px, size,
};

struct Harness {
    window: WindowHandle<Root>,
    panel: Entity<AssistantPanel>,
    host: FakeHost,
    notes: Rc<RefCell<Vec<String>>>,
    events: Rc<RefCell<Vec<AssistantEvent>>>,
}

fn open(cx: &mut TestAppContext, effects: Vec<Effect>) -> Harness {
    cx.update(ui::init);
    let host = FakeHost::default();
    let notes: Rc<RefCell<Vec<String>>> = Rc::default();
    let tool: Rc<dyn ClientTool> = Rc::new(AddNote {
        notes: notes.clone(),
        effects,
    });
    let (window, panel) = cx.update(|cx| {
        let shared: Rc<dyn ConversationHost> = Rc::new(host.clone());
        let channel: Rc<dyn ClientChannel> = Rc::new(host.clone());
        let (window, panel) = ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Default::default(),
                    size: size(px(420.), px(800.)),
                })),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| {
                    let copy = AssistantCopy::default();
                    AssistantPanel::new(shared, channel, vec![tool], "notes", copy, window, cx)
                })
            },
        )
        .expect("open the test window");
        (window.downcast::<Root>().expect("a root view"), panel)
    });
    let events: Rc<RefCell<Vec<AssistantEvent>>> = Rc::default();
    let log = events.clone();
    cx.update(|cx| {
        cx.subscribe(&panel, move |_, event: &AssistantEvent, _| {
            log.borrow_mut().push(event.clone())
        })
        .detach()
    });
    cx.run_until_parked();
    Harness {
        window,
        panel,
        host,
        notes,
        events,
    }
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).expect("json")
}

fn note_call(text: &str) -> Script {
    Script {
        call: Some(("add_note".into(), json(&format!(r#"{{"text":"{text}"}}"#)))),
        answer: "Done: {result}".into(),
        ..Script::default()
    }
}

impl Harness {
    fn send(&self, cx: &mut TestAppContext, prompt: &str) {
        let view = cx.update(|cx| self.panel.read(cx).view().clone());
        cx.update(|cx| view.update(cx, |view, cx| view.send(prompt.into(), cx)));
        cx.run_until_parked();
    }

    fn last(&self, cx: &mut TestAppContext) -> Turn {
        cx.update(|cx| {
            let panel = self.panel.read(cx);
            let view = panel.view().read(cx);
            view.thread().turns().last().cloned()
        })
        .expect("a turn")
    }

    fn shows(&self, cx: &mut TestAppContext, id: ElementId) -> bool {
        cx.run_until_parked();
        cx.update_window(self.window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            window.try_find(id).is_some()
        })
        .expect("the window is open")
    }

    fn click(&self, cx: &mut TestAppContext, id: ElementId) {
        cx.update_window(self.window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            window.click(id, cx);
        })
        .expect("the window is open");
        cx.run_until_parked();
    }

    fn decide(&self, cx: &mut TestAppContext, decision: Decision) {
        let approval = self.last(cx).pending_approval().cloned().expect("waits");
        let view = cx.update(|cx| self.panel.read(cx).view().clone());
        cx.update(|cx| view.update(cx, |view, cx| view.decide(approval.id, decision, cx)));
        cx.run_until_parked();
    }

    fn handled(&self, cx: &mut TestAppContext, call: &CallId) -> bool {
        cx.update(|cx| self.panel.read(cx).handled(call))
    }
}

#[ui::test]
fn a_client_call_runs_in_the_app_and_its_answer_goes_back(cx: &mut TestAppContext) {
    let h = open(cx, Vec::new());
    h.host.script(note_call("Buy milk"));
    h.send(cx, "Note that I need milk");

    let turn = h.last(cx);
    assert_eq!(turn.state, TurnState::Done);
    assert_eq!(turn.reply(), "Done: Added \"Buy milk\".");
    let [call] = turn.tools.as_slice() else {
        panic!("one call: {:?}", turn.tools);
    };
    assert_eq!(call.kind, ToolKind::Client);
    assert_eq!(call.outcome, Some(ToolOutcome::Ok));
    assert_eq!(*h.notes.borrow(), ["Buy milk"]);
    assert!(h.handled(cx, &call.call));
    cx.update(|cx| assert_eq!(h.panel.read(cx).running(), 0));
    // Its row is the kit's, with the tool's own label.
    let head = ElementId::NamedChild(tool_row_id(&call.call).into(), "head".into());
    assert!(h.shows(cx, head));
    // The tool was offered in the session before the prompt went out.
    let session = turn_session(cx, &h);
    let mut offered = h.host.registered();
    offered.dedup();
    assert_eq!(offered, [(session.clone(), vec!["add_note".into()])]);
    let results = h.host.results();
    assert_eq!(results.len(), 1, "answered once");
    assert_eq!(results[0].0, session);
    let events = h.events.borrow();
    assert!(events.contains(&AssistantEvent::Conversation(
        ConversationEvent::SessionStarted(session)
    )));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, AssistantEvent::ClientError(_)))
    );
}

fn turn_session(cx: &mut TestAppContext, h: &Harness) -> conversation_model::schema::SessionId {
    cx.update(|cx| h.panel.read(cx).view().read(cx).session())
        .expect("a session")
}

#[ui::test]
fn each_call_runs_once_however_often_the_thread_changes(cx: &mut TestAppContext) {
    let h = open(cx, Vec::new());
    h.host.script(note_call("One"));
    h.send(cx, "Add one");
    h.host.script(note_call("Two"));
    h.send(cx, "Add two");
    // Redraws and offering the tools again change nothing.
    assert!(h.shows(cx, assistant_part_id("new")));
    assert_eq!(*h.notes.borrow(), ["One", "Two"]);
    assert_eq!(h.host.results().len(), 2);
    // Offered as the session opens, and again before each message: an
    // engine that came back in between has none.
    let offered = h.host.registered();
    assert_eq!(offered.len(), 3);
    assert!(offered.iter().all(|(_, tools)| *tools == ["add_note"]));
}

#[ui::test]
fn a_call_that_acts_waits_for_an_allowed_approval(cx: &mut TestAppContext) {
    let h = open(cx, vec![Effect::ModifiesData]);
    h.host.script(Script {
        effects: vec![Effect::ModifiesData],
        approval: Some("Add a note to the document".into()),
        ..note_call("Call the bank")
    });
    h.send(cx, "Remind me to call the bank");

    let turn = h.last(cx);
    assert!(turn.state.is_open());
    assert!(turn.pending_approval().is_some());
    assert!(
        h.notes.borrow().is_empty(),
        "nothing runs before the answer"
    );
    assert!(!h.handled(cx, &turn.tools[0].call));

    h.decide(cx, Decision::Allow);
    let turn = h.last(cx);
    assert_eq!(turn.state, TurnState::Done);
    assert_eq!(*h.notes.borrow(), ["Call the bank"]);
    assert_eq!(turn.tools[0].outcome, Some(ToolOutcome::Ok));
}

#[ui::test]
fn a_denied_call_never_runs(cx: &mut TestAppContext) {
    let h = open(cx, vec![Effect::ModifiesData]);
    h.host.script(Script {
        effects: vec![Effect::ModifiesData],
        approval: Some("Add a note to the document".into()),
        ..note_call("Sell everything")
    });
    h.send(cx, "Note: sell everything");
    h.decide(cx, Decision::Deny);

    let turn = h.last(cx);
    assert_eq!(turn.state, TurnState::Done);
    assert_eq!(turn.tools[0].outcome, Some(ToolOutcome::Denied));
    assert!(h.notes.borrow().is_empty());
    assert!(h.host.results().is_empty(), "the app answers nothing");
}

#[ui::test]
fn a_call_that_declares_effects_without_an_approval_does_not_run(cx: &mut TestAppContext) {
    let h = open(cx, Vec::new());
    h.host.script(Script {
        effects: vec![Effect::ActsOutward],
        ..note_call("Post it")
    });
    h.send(cx, "Post a note");
    let turn = h.last(cx);
    assert!(turn.state.is_open(), "the call still waits");
    assert!(h.notes.borrow().is_empty());
    assert!(!h.handled(cx, &turn.tools[0].call));
}

#[ui::test]
fn a_call_to_a_tool_the_app_lacks_gets_an_error(cx: &mut TestAppContext) {
    let h = open(cx, Vec::new());
    h.host.script(Script {
        call: Some(("delete_document".into(), json("{}"))),
        answer: "I could not: {result}".into(),
        ..Script::default()
    });
    h.send(cx, "Delete it");
    let turn = h.last(cx);
    assert_eq!(turn.state, TurnState::Done);
    assert_eq!(turn.tools[0].outcome, Some(ToolOutcome::Error));
    let copy = AssistantCopy::default();
    assert_eq!(turn.tools[0].output, copy.unknown_tool.as_ref());
    let results = h.host.results();
    assert!(matches!(&results[0].2, Err(e) if e.code == "tool.unknown"));
    assert!(h.notes.borrow().is_empty());
}

#[ui::test]
fn a_tool_that_fails_answers_with_its_reason(cx: &mut TestAppContext) {
    let h = open(cx, Vec::new());
    h.host.script(Script {
        call: Some(("add_note".into(), json("{}"))),
        answer: "It failed: {result}".into(),
        ..Script::default()
    });
    h.send(cx, "Add nothing");
    let turn = h.last(cx);
    assert_eq!(turn.tools[0].outcome, Some(ToolOutcome::Error));
    assert_eq!(turn.reply(), "It failed: No text to add.");
}

#[ui::test]
fn opening_a_session_registers_again_and_runs_what_waits(cx: &mut TestAppContext) {
    let first = open(cx, Vec::new());
    // The model calls the tool in a session no panel answers.
    let session = futures::executor::block_on(first.host.create(Default::default())).unwrap();
    first.host.script(note_call("Left over"));
    futures::executor::block_on(first.host.send(&session, vec![Block::text("Add it")])).unwrap();
    assert!(first.notes.borrow().is_empty());

    let host = first.host.clone();
    let notes = first.notes.clone();
    let tool: Rc<dyn ClientTool> = Rc::new(AddNote {
        notes: notes.clone(),
        effects: Vec::new(),
    });
    let opened = session.clone();
    let (panel, _) = cx.add_window_view(move |window, cx| {
        let shared: Rc<dyn ConversationHost> = Rc::new(host.clone());
        let channel: Rc<dyn ClientChannel> = Rc::new(host.clone());
        let copy = AssistantCopy::default();
        AssistantPanel::open(shared, channel, vec![tool], opened, copy, window, cx)
    });
    cx.run_until_parked();
    assert_eq!(*notes.borrow(), ["Left over"]);
    assert_eq!(first.host.registered()[0].0, session);
    let turn = cx.update(|cx| {
        panel
            .read(cx)
            .view()
            .read(cx)
            .thread()
            .turns()
            .last()
            .cloned()
    });
    assert_eq!(turn.map(|t| t.state), Some(TurnState::Done));
}

#[ui::test]
fn new_conversation_and_close(cx: &mut TestAppContext) {
    let h = open(cx, Vec::new());
    h.host.script(note_call("First"));
    h.send(cx, "Add first");
    let before = turn_session(cx, &h);

    h.click(cx, assistant_part_id("new"));
    cx.update(|cx| {
        let panel = h.panel.read(cx);
        assert_eq!(panel.view().read(cx).session(), None);
        assert_eq!(panel.tool_names(), ["add_note"]);
    });
    h.host.script(note_call("Second"));
    h.send(cx, "Add second");
    let after = turn_session(cx, &h);
    assert_ne!(before, after);
    let mut sessions: Vec<_> = h.host.registered().into_iter().map(|(s, _)| s).collect();
    sessions.dedup();
    assert_eq!(
        sessions,
        [before, after],
        "the new session gets the tools too"
    );
    assert_eq!(*h.notes.borrow(), ["First", "Second"]);

    h.click(cx, assistant_part_id("close"));
    assert_eq!(h.events.borrow().last(), Some(&AssistantEvent::Close));
}
