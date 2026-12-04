// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The workers view against the memory source: workspaces and their
//! workers as read, a worker's transcript asked for, one with none saying
//! so, and a stop going to the source.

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

#[test]
fn every_state_maps_to_a_dashboard_state() {
    assert_eq!(fleet_state(WorkerState::Queued), FleetState::Waiting);
    assert_eq!(fleet_state(WorkerState::Running), FleetState::Working);
    assert_eq!(fleet_state(WorkerState::Done), FleetState::Done);
    assert_eq!(fleet_state(WorkerState::Failed), FleetState::Failed);
}
