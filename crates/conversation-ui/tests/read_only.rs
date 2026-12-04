// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A conversation shown read-only: no composer and no question card, an
//! approval card without its buttons, and nothing sent to the host for the
//! person: no message, answer, decision, stop, continue or new version,
//! unless the questions are left to the person.

extern crate ui as gpui;

use conversation_host::{ConversationHost, HostError, ScriptedHost, ScriptedReply, ScriptedTool};
use conversation_model::schema::{Decision, Value};
use conversation_model::{Reply, TurnState};
use conversation_ui::{ConversationCopy, ConversationView, StatusButton};
use std::rc::Rc;
use ui::test::TestWindowExt as _;
use ui::{
    AppContext as _, Bounds, ElementId, Entity, TestAppContext, WindowBounds, WindowHandle,
    WindowOptions, base::Root, px, size,
};

struct Harness {
    window: WindowHandle<Root>,
    view: Entity<ConversationView>,
    host: ScriptedHost,
}

fn open(cx: &mut TestAppContext) -> Harness {
    cx.update(ui::init);
    let host = ScriptedHost::new();
    let (window, view) = cx.update(|cx| {
        let shared: Rc<dyn ConversationHost> = Rc::new(host.clone());
        let (window, view) = ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Default::default(),
                    size: size(px(900.), px(900.)),
                })),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| {
                    ConversationView::new(shared, "test", ConversationCopy::default(), window, cx)
                })
            },
        )
        .expect("open the test window");
        (window.downcast::<Root>().expect("a root view"), view)
    });
    Harness { window, view, host }
}

impl Harness {
    fn act(
        &self,
        cx: &mut TestAppContext,
        f: impl FnOnce(&mut ConversationView, &mut ui::Context<ConversationView>),
    ) {
        cx.update(|cx| self.view.update(cx, f));
        cx.run_until_parked();
    }

    fn shows(&self, cx: &mut TestAppContext, id: &'static str) -> bool {
        cx.run_until_parked();
        cx.update_window(self.window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            window.try_find(ElementId::Name(id.into())).is_some()
        })
        .expect("the window is open")
    }

    fn button(&self, cx: &mut TestAppContext, which: StatusButton) -> bool {
        cx.update(|cx| self.view.read(cx).status_button(which).is_some())
    }
}

#[ui::test]
fn a_read_only_view_has_no_composer_and_sends_nothing(cx: &mut TestAppContext) {
    let h = open(cx);
    h.host.script(ScriptedReply::text("Done."));
    h.act(cx, |view, cx| view.send("Start".into(), cx));
    h.host.finish();
    cx.run_until_parked();
    assert!(h.shows(cx, "composer"));
    assert!(cx.update(|cx| h.view.read(cx).can_regenerate(0)));

    h.act(cx, |view, cx| view.set_read_only(true, cx));
    assert!(cx.update(|cx| h.view.read(cx).is_read_only()));
    assert!(!h.shows(cx, "composer"), "nothing to write in");
    h.act(cx, |view, cx| view.send("More".into(), cx));
    h.act(cx, |view, cx| view.regenerate(0, cx));
    h.act(cx, |view, cx| view.resume(cx));
    let turns = cx.update(|cx| h.view.read(cx).thread().turns().len());
    assert_eq!(turns, 1, "no message and no new version");
    assert_eq!(h.host.sessions().len(), 1, "no fork");
    assert!(!cx.update(|cx| h.view.read(cx).can_regenerate(0)));
    assert!(!h.button(cx, StatusButton::Retry));

    // Taking part again brings the composer back.
    h.act(cx, |view, cx| view.set_read_only(false, cx));
    assert!(h.shows(cx, "composer"));
}

#[ui::test]
fn a_read_only_view_answers_and_decides_nothing(cx: &mut TestAppContext) {
    let h = open(cx);
    let question = ScriptedTool::question("Which room?", &[("small", "Small"), ("big", "Big")]);
    h.host
        .script(ScriptedReply::text("Booked.").with_tool(question));
    h.act(cx, |view, cx| view.send("Book a room".into(), cx));
    h.host.finish();
    assert!(h.shows(cx, "ask-card"));
    h.act(cx, |view, cx| view.set_read_only(true, cx));
    assert!(!h.shows(cx, "ask-card"), "no question card");
    assert!(
        !h.button(cx, StatusButton::Stop),
        "Stop is the worker's own"
    );
    h.act(cx, |view, cx| {
        view.answer(
            Reply::Answered {
                selected: vec!["small".into()],
                text: None,
            },
            cx,
        );
        view.stop(cx);
    });
    assert!(h.host.answers().is_empty(), "nothing answered");
    assert!(cx.update(|cx| h.view.read(cx).open_ask()).is_some());
}

#[ui::test]
fn a_read_only_view_never_decides_an_approval(cx: &mut TestAppContext) {
    let h = open(cx);
    let tool = ScriptedTool::new(
        "connection_call",
        serde_json::from_str::<Value>(r#"{"op":"create"}"#).expect("json"),
        "Created.",
    )
    .asking("Create a task");
    h.host
        .script(ScriptedReply::text("Created it.").with_tool(tool));
    h.act(cx, |view, cx| view.send("Make a task".into(), cx));
    h.host.finish();
    cx.run_until_parked();
    let approval = cx.update(|cx| {
        let view = h.view.read(cx);
        let thread = view.thread();
        let turn = thread.turns().last().expect("a turn");
        turn.pending_approval().map(|a| a.id.clone())
    });
    let approval = approval.expect("an approval waits");
    h.act(cx, |view, cx| view.set_read_only(true, cx));
    h.act(cx, |view, cx| view.decide(approval, Decision::Allow, cx));
    assert!(h.host.remembered().is_empty(), "no decision sent");
    let waits = cx.update(|cx| {
        let view = h.view.read(cx);
        let thread = view.thread();
        thread
            .turns()
            .last()
            .and_then(|t| t.pending_approval())
            .is_some()
    });
    assert!(waits, "the approval still waits for its owner");
}

#[ui::test]
fn a_read_only_view_keeps_a_refused_message_on_try_again(cx: &mut TestAppContext) {
    let h = open(cx);
    h.host
        .refuse_create(HostError::new("unavailable", "No session today."));
    h.act(cx, |view, cx| view.send("Start".into(), cx));
    let state = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let view = h.view.read(cx);
            let thread = view.thread();
            thread
                .turns()
                .iter()
                .map(|t| t.state.clone())
                .collect::<Vec<_>>()
        })
    };
    let before = state(cx);
    assert!(
        matches!(before.as_slice(), [TurnState::Rejected(_)]),
        "the send was refused: {before:?}"
    );

    h.act(cx, |view, cx| view.set_read_only(true, cx));
    h.act(cx, |view, cx| view.retry(cx));
    assert_eq!(state(cx), before, "the refused message stays where it was");
    assert!(h.host.sessions().is_empty(), "nothing was sent");
}

#[ui::test]
fn a_read_only_view_can_leave_questions_to_the_person(cx: &mut TestAppContext) {
    let h = open(cx);
    let question = ScriptedTool::question("Which room?", &[("small", "Small"), ("big", "Big")]);
    h.host
        .script(ScriptedReply::text("Booked.").with_tool(question));
    h.act(cx, |view, cx| view.send("Book a room".into(), cx));
    h.host.finish();
    h.act(cx, |view, cx| {
        view.set_read_only(true, cx);
        view.set_answers_questions(true, cx);
    });
    assert!(cx.update(|cx| h.view.read(cx).may_answer()));
    assert!(h.shows(cx, "ask-card"), "the question is the person's");
    assert!(!h.shows(cx, "composer"), "still nothing to write in");
    assert!(!h.button(cx, StatusButton::Stop));

    // Only the answer goes: no message and no stop.
    h.act(cx, |view, cx| {
        view.send("Also lunch".into(), cx);
        view.stop(cx);
        view.answer(
            Reply::Answered {
                selected: vec!["big".into()],
                text: None,
            },
            cx,
        );
    });
    h.host.finish();
    cx.run_until_parked();
    assert_eq!(h.host.answers().len(), 1);
    assert!(cx.update(|cx| h.view.read(cx).open_ask()).is_none());
    assert!(!h.shows(cx, "ask-card"));
    let turns = cx.update(|cx| h.view.read(cx).thread().turns().len());
    assert_eq!(turns, 1, "no message was sent");

    // Taken back, a read-only view answers nothing again.
    h.act(cx, |view, cx| view.set_answers_questions(false, cx));
    assert!(!cx.update(|cx| h.view.read(cx).may_answer()));
}
