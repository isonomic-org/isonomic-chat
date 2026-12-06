// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What each tile on the dashboard says and does: a status per worker,
//! every status on one of the dashboard's states, Open answering for a
//! worker that asks, and pause, resume and stop going to the source, whose
//! refusal is shown.

use super::{mount, workspace};
use conversation_host::workers::{Worker, WorkerState, Workspace};
use conversation_host::{HostFuture, MemoryWorkers, WorkerSource};
use conversation_model::schema::SessionId;
use conversation_ui::{WorkerStatus, WorkersCopy, WorkersEvent, WorkersView};
use std::rc::Rc;
use ui::TestAppContext;
use ui::extra::multi_agent_dashboard::{FleetAction, FleetState};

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

#[test]
fn every_status_is_one_of_the_dashboard_states() {
    assert_eq!(WorkerStatus::Queued.fleet(), FleetState::Waiting);
    assert_eq!(WorkerStatus::Waiting.fleet(), FleetState::Waiting);
    assert_eq!(WorkerStatus::Running.fleet(), FleetState::Working);
    assert_eq!(WorkerStatus::Paused.fleet(), FleetState::Paused);
    assert_eq!(WorkerStatus::Done.fleet(), FleetState::Done);
    assert_eq!(WorkerStatus::Failed.fleet(), FleetState::Failed);
}

#[ui::test]
fn open_on_a_worker_that_asks_answers_it(cx: &mut TestAppContext) {
    let mut ws = workspace();
    ws.workers[0].question = Some("Which release?".into());
    let source = MemoryWorkers::new(vec![ws]);
    let (view, vcx, events) = mount(cx, &source);
    vcx.update(|_, cx| view.update(cx, |view, cx| view.press("w1", FleetAction::Open, cx)));
    assert_eq!(
        events.borrow().as_slice(),
        [WorkersEvent::Answer(SessionId::new("ses_9"))]
    );
    // One with no transcript says so.
    vcx.update(|_, cx| view.update(cx, |view, cx| view.press("w2", FleetAction::Open, cx)));
    assert_eq!(events.borrow().len(), 1);
    vcx.update(|_, cx| assert!(view.read(cx).error().is_some()));
}

#[ui::test]
fn open_on_a_worker_that_does_not_ask_shows_its_transcript(cx: &mut TestAppContext) {
    let source = MemoryWorkers::new(vec![workspace()]);
    let (view, vcx, events) = mount(cx, &source);
    vcx.update(|_, cx| view.update(cx, |view, cx| view.press("w1", FleetAction::Open, cx)));
    assert_eq!(
        events.borrow().as_slice(),
        [WorkersEvent::OpenTranscript(SessionId::new("ses_9"))]
    );
}

#[ui::test]
fn the_dashboard_buttons_reach_the_source(cx: &mut TestAppContext) {
    use futures::FutureExt as _;
    let source = MemoryWorkers::new(vec![workspace()]);
    let (view, vcx, _) = mount(cx, &source);
    let state = |source: &MemoryWorkers| {
        let read = source.workspaces().now_or_never().expect("at once");
        read.unwrap()[0].workers[0].state
    };
    for (action, after) in [
        (FleetAction::Pause, WorkerState::Paused),
        (FleetAction::Resume, WorkerState::Queued),
        (FleetAction::Stop, WorkerState::Failed),
    ] {
        vcx.update(|_, cx| view.update(cx, |view, cx| view.press("w1", action, cx)));
        vcx.run_until_parked();
        assert_eq!(state(&source), after, "{action:?}");
    }
}

/// A source that reads workers but takes no controls.
struct ReadOnly(MemoryWorkers);

impl WorkerSource for ReadOnly {
    fn workspaces(&self) -> HostFuture<Vec<Workspace>> {
        self.0.workspaces()
    }
}

#[ui::test]
fn a_source_that_takes_no_controls_says_so(cx: &mut TestAppContext) {
    use futures::FutureExt as _;
    cx.update(ui::init);
    let memory = MemoryWorkers::new(vec![workspace()]);
    let source: Rc<dyn WorkerSource> = Rc::new(ReadOnly(memory.clone()));
    let (view, vcx) =
        cx.add_window_view(|_, cx| WorkersView::new(source, WorkersCopy::default(), cx));
    vcx.run_until_parked();
    // The dashboard draws Stop for every running worker; the source's
    // refusal is what the person reads.
    vcx.update(|_, cx| view.update(cx, |view, cx| view.press("w1", FleetAction::Stop, cx)));
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert_eq!(view.pending_controls(), 0);
        assert!(view.error().is_some(), "the refusal is shown");
    });
    let read = memory.workspaces().now_or_never().expect("at once");
    assert_eq!(read.unwrap()[0].workers[0].state, WorkerState::Running);
}
