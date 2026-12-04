// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The workers view against the memory source: workspaces and their
//! workers as read, a worker's transcript asked for, one with none saying
//! so, and a stop, a pause and a resume going to the source.

extern crate ui as gpui;

use conversation_host::MemoryWorkers;
use conversation_host::workers::{Cell, Repository, Worker, WorkerControl, WorkerState, Workspace};
use conversation_model::schema::SessionId;
use conversation_ui::{WorkersCopy, WorkersEvent, WorkersView, fleet_state};
use std::cell::RefCell;
use std::rc::Rc;
use ui::extra::multi_agent_dashboard::FleetState;
use ui::{Entity, TestAppContext, VisualTestContext};

fn workspace() -> Workspace {
    Workspace {
        id: "ws".into(),
        name: "Release".into(),
        repositories: vec![Repository {
            name: "engine".into(),
            branch: Some("main".into()),
        }],
        workers: vec![
            Worker {
                state: WorkerState::Running,
                session: Some(SessionId::new("ses_9")),
                ..Worker::new("w1", "Fix a test", "engine")
            },
            Worker {
                cell: Cell::Remote("eu-1".into()),
                ..Worker::new("w2", "Write docs", "engine")
            },
        ],
    }
}

fn mount<'a>(
    cx: &'a mut TestAppContext,
    source: &MemoryWorkers,
) -> (
    Entity<WorkersView>,
    &'a mut VisualTestContext,
    Rc<RefCell<Vec<WorkersEvent>>>,
) {
    cx.update(ui::init);
    let shared = Rc::new(source.clone());
    let (view, vcx) =
        cx.add_window_view(|_, cx| WorkersView::new(shared, WorkersCopy::default(), cx));
    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = events.clone();
    vcx.update(|_, cx| {
        cx.subscribe(&view, move |_, event: &WorkersEvent, _| {
            seen.borrow_mut().push(event.clone())
        })
        .detach()
    });
    vcx.run_until_parked();
    (view, vcx, events)
}

#[ui::test]
fn workspaces_come_from_the_source_and_open_a_transcript(cx: &mut TestAppContext) {
    let source = MemoryWorkers::new(vec![workspace()]);
    let (view, vcx, events) = mount(cx, &source);
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert!(view.is_loaded());
        assert_eq!(view.workspaces(), [workspace()]);
        assert_eq!(view.workspaces()[0].count(WorkerState::Running), 1);
        assert_eq!(
            view.cell_words(&Cell::Remote("eu-1".into())),
            "Remote: eu-1"
        );
        assert_eq!(view.cell_words(&Cell::Local), "Local");
    });
    vcx.update(|_, cx| view.update(cx, |view, cx| view.open("w1", cx)));
    assert_eq!(
        events.borrow().as_slice(),
        [WorkersEvent::OpenTranscript(SessionId::new("ses_9"))]
    );
    // One with no transcript says so and asks for nothing.
    vcx.update(|_, cx| view.update(cx, |view, cx| view.open("w2", cx)));
    assert_eq!(events.borrow().len(), 1);
    vcx.update(|_, cx| {
        assert_eq!(
            view.read(cx).error().map(|e| e.to_string()),
            Some(WorkersCopy::default().no_transcript.to_string())
        )
    });
}

#[ui::test]
fn a_stop_goes_to_the_source_and_the_view_reads_again(cx: &mut TestAppContext) {
    let source = MemoryWorkers::new(vec![workspace()]);
    let (view, vcx, _) = mount(cx, &source);
    vcx.update(|_, cx| view.update(cx, |view, cx| view.control("w1", WorkerControl::Stop, cx)));
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let worker = &view.read(cx).workspaces()[0].workers[0];
        assert_eq!(worker.state, WorkerState::Failed);
    });
}

#[ui::test]
fn a_pause_holds_a_worker_and_a_resume_queues_it_again(cx: &mut TestAppContext) {
    let source = MemoryWorkers::new(vec![workspace()]);
    let (view, vcx, _) = mount(cx, &source);
    let state = |vcx: &mut VisualTestContext| {
        vcx.update(|_, cx| view.read(cx).workspaces()[0].workers[0].state)
    };
    let control = |vcx: &mut VisualTestContext, control| {
        vcx.update(|_, cx| view.update(cx, |view, cx| view.control("w1", control, cx)));
        vcx.run_until_parked();
    };
    control(vcx, WorkerControl::Pause);
    assert_eq!(state(vcx), WorkerState::Paused);
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert_eq!(view.workspaces()[0].count(WorkerState::Paused), 1);
        assert!(view.error().is_none());
    });
    // Pausing twice is refused and says so; the worker stays paused.
    control(vcx, WorkerControl::Pause);
    assert_eq!(state(vcx), WorkerState::Paused);
    vcx.update(|_, cx| assert!(view.read(cx).error().is_some()));
    control(vcx, WorkerControl::Resume);
    assert_eq!(state(vcx), WorkerState::Queued);
    // A stopped worker resumes too, its error cleared.
    control(vcx, WorkerControl::Stop);
    assert_eq!(state(vcx), WorkerState::Failed);
    control(vcx, WorkerControl::Resume);
    vcx.update(|_, cx| {
        let worker = &view.read(cx).workspaces()[0].workers[0];
        assert_eq!(worker.state, WorkerState::Queued);
        assert_eq!(worker.error, None);
    });
    // A paused worker can be stopped.
    control(vcx, WorkerControl::Pause);
    control(vcx, WorkerControl::Stop);
    assert_eq!(state(vcx), WorkerState::Failed);
}

#[test]
fn only_a_paused_or_failed_worker_resumes() {
    use conversation_host::WorkerSource as _;
    use futures::FutureExt as _;
    for (from, resumes) in [
        (WorkerState::Queued, false),
        (WorkerState::Running, false),
        (WorkerState::Paused, true),
        (WorkerState::Done, false),
        (WorkerState::Failed, true),
    ] {
        let mut ws = workspace();
        ws.workers[0].state = from;
        let source = MemoryWorkers::new(vec![ws]);
        let answer = source
            .control("w1", WorkerControl::Resume)
            .now_or_never()
            .expect("the memory source answers at once");
        assert_eq!(answer.is_ok(), resumes, "resume from {from:?}");
    }
}

#[test]
fn every_state_maps_to_a_dashboard_state() {
    assert_eq!(fleet_state(WorkerState::Queued), FleetState::Waiting);
    assert_eq!(fleet_state(WorkerState::Running), FleetState::Working);
    assert_eq!(fleet_state(WorkerState::Paused), FleetState::Paused);
    assert_eq!(fleet_state(WorkerState::Done), FleetState::Done);
    assert_eq!(fleet_state(WorkerState::Failed), FleetState::Failed);
}
