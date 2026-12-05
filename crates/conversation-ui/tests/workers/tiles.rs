// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What each tile says and offers: a status per worker in the app's words,
//! Answer for one that asks, Open once there is a transcript, and only the
//! controls the source takes; an action not offered does nothing.

use super::{mount, workspace};
use conversation_host::workers::{Worker, WorkerControl, WorkerState, Workspace};
use conversation_host::{HostFuture, MemoryWorkers, WorkerSource};
use conversation_model::schema::SessionId;
use conversation_ui::{WorkerAction, WorkerStatus, WorkersCopy, WorkersEvent, WorkersView};
use std::rc::Rc;
use ui::TestAppContext;

#[test]
fn a_worker_that_asks_waits_on_the_person() {
    let status = |state, asks: bool| {
        WorkerStatus::of(&Worker {
            state,
            question: asks.then(|| "Which release?".into()),
            ..Worker::new("w", "x", "engine")
        })
    };
    assert_eq!(status(WorkerState::Queued, false), WorkerStatus::Queued);
    assert_eq!(status(WorkerState::Running, false), WorkerStatus::Running);
    assert_eq!(status(WorkerState::Running, true), WorkerStatus::Waiting);
    assert_eq!(status(WorkerState::Queued, true), WorkerStatus::Waiting);
    assert_eq!(status(WorkerState::Paused, true), WorkerStatus::Paused);
    assert_eq!(status(WorkerState::Done, false), WorkerStatus::Done);
    assert_eq!(status(WorkerState::Failed, false), WorkerStatus::Failed);
}

#[ui::test]
fn statuses_and_actions_are_told_in_the_app_words(cx: &mut TestAppContext) {
    cx.update(ui::init);
    let copy = WorkersCopy {
        queued: "Waiting for a cell".into(),
        answer: "Reply".into(),
        ..WorkersCopy::default()
    };
    let source: Rc<dyn WorkerSource> = Rc::new(MemoryWorkers::new(vec![workspace()]));
    let (view, vcx) = cx.add_window_view(|_, cx| WorkersView::new(source, copy, cx));
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert_eq!(
            view.status_words(WorkerStatus::Queued),
            "Waiting for a cell"
        );
        assert_eq!(view.status_words(WorkerStatus::Done), "Done");
        assert_eq!(view.action_words(WorkerAction::Answer), "Reply");
        assert_eq!(
            view.action_words(WorkerAction::Control(WorkerControl::Stop)),
            "Stop"
        );
    });
}

#[ui::test]
fn a_tile_offers_only_what_applies(cx: &mut TestAppContext) {
    let mut ws = workspace();
    ws.workers.push(Worker {
        state: WorkerState::Running,
        session: Some(SessionId::new("ses_ask")),
        question: Some("Which release?".into()),
        ..Worker::new("w3", "Write the notes", "engine")
    });
    ws.workers.push(Worker {
        state: WorkerState::Done,
        session: Some(SessionId::new("ses_done")),
        ..Worker::new("w4", "Tag it", "engine")
    });
    let source = MemoryWorkers::new(vec![ws]);
    let (view, vcx, _) = mount(cx, &source);
    use WorkerAction::*;
    use WorkerControl::*;
    vcx.update(|_, cx| {
        let view = view.read(cx);
        let workers = &view.workspaces()[0].workers;
        // Running, with a transcript.
        assert_eq!(
            view.actions(&workers[0]),
            [Open, Control(Pause), Control(Stop)]
        );
        // Queued, with none yet: nothing to open.
        assert_eq!(view.actions(&workers[1]), [Control(Pause), Control(Stop)]);
        // Asking: Answer in place of Open.
        assert_eq!(
            view.actions(&workers[2]),
            [Answer, Control(Pause), Control(Stop)]
        );
        // Done: only its transcript.
        assert_eq!(view.actions(&workers[3]), [Open]);
    });
}

/// A source that reads workers but takes no controls.
struct ReadOnly(MemoryWorkers);

impl WorkerSource for ReadOnly {
    fn workspaces(&self) -> HostFuture<Vec<Workspace>> {
        self.0.workspaces()
    }
}

#[ui::test]
fn a_source_that_takes_no_controls_offers_none(cx: &mut TestAppContext) {
    cx.update(ui::init);
    let memory = MemoryWorkers::new(vec![workspace()]);
    let source: Rc<dyn WorkerSource> = Rc::new(ReadOnly(memory.clone()));
    let (view, vcx) =
        cx.add_window_view(|_, cx| WorkersView::new(source, WorkersCopy::default(), cx));
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let view = view.read(cx);
        let workers = &view.workspaces()[0].workers;
        assert_eq!(view.actions(&workers[0]), [WorkerAction::Open]);
        assert!(view.actions(&workers[1]).is_empty());
    });
    // A stop asked of a tile that does not offer it goes nowhere.
    vcx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.act("w1", WorkerAction::Control(WorkerControl::Stop), cx)
        })
    });
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert_eq!(view.pending_controls(), 0);
        assert!(view.error().is_none());
    });
    use futures::FutureExt as _;
    let read = memory
        .workspaces()
        .now_or_never()
        .expect("at once")
        .unwrap();
    assert_eq!(read[0].workers[0].state, WorkerState::Running);
}

#[ui::test]
fn answer_asks_for_the_transcript_of_the_worker_that_asks(cx: &mut TestAppContext) {
    let mut ws = workspace();
    ws.workers[0].question = Some("Which release?".into());
    let source = MemoryWorkers::new(vec![ws]);
    let (view, vcx, events) = mount(cx, &source);
    // Open is not offered while it asks; only Answer is.
    vcx.update(|_, cx| view.update(cx, |view, cx| view.act("w1", WorkerAction::Open, cx)));
    assert!(events.borrow().is_empty());
    vcx.update(|_, cx| view.update(cx, |view, cx| view.act("w1", WorkerAction::Answer, cx)));
    assert_eq!(
        events.borrow().as_slice(),
        [WorkersEvent::Answer(SessionId::new("ses_9"))]
    );
    // One with no transcript says so.
    vcx.update(|_, cx| view.update(cx, |view, cx| view.answer("w2", cx)));
    assert_eq!(events.borrow().len(), 1);
    vcx.update(|_, cx| assert!(view.read(cx).error().is_some()));
}
