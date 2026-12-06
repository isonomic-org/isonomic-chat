// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The workers view against the memory source: workspaces and their
//! workers as read, a worker's transcript asked for, one with none saying
//! so, a stop, a pause and a resume going to the source, actions run side
//! by side, a refusal outliving a read already on its way, filters kept
//! per workspace, and how long ago a worker reported.

extern crate ui as gpui;

use conversation_host::workers::{Cell, Repository, Worker, WorkerControl, WorkerState, Workspace};
use conversation_host::{HostFuture, MemoryWorkers, WorkerSource};
use conversation_model::schema::SessionId;
use conversation_ui::{WorkersCopy, WorkersEvent, WorkersView, fleet_state};
use futures::channel::oneshot;
use std::cell::RefCell;
use std::rc::Rc;
use ui::extra::multi_agent_dashboard::FleetState;
use ui::{Entity, TestAppContext, VisualTestContext};

fn workspace() -> Workspace {
    Workspace {
        thread: None,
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

/// A memory source whose pause, resume and stop answer only when
/// released, counting the answers that reach the view; while `hold_reads`
/// is set, reads wait in `reads` too.
#[derive(Clone, Default)]
struct Held {
    memory: MemoryWorkers,
    gates: Rc<RefCell<Vec<oneshot::Sender<()>>>>,
    answered: Rc<std::cell::Cell<usize>>,
    hold_reads: Rc<std::cell::Cell<bool>>,
    reads: Rc<RefCell<Vec<oneshot::Sender<()>>>>,
}

impl WorkerSource for Held {
    fn workspaces(&self) -> HostFuture<Vec<Workspace>> {
        let answer = self.memory.workspaces();
        if !self.hold_reads.get() {
            return answer;
        }
        let (send, gate) = oneshot::channel();
        self.reads.borrow_mut().push(send);
        Box::pin(async move {
            let _ = gate.await;
            answer.await
        })
    }

    fn control(&self, worker: &str, control: WorkerControl) -> HostFuture<()> {
        let (send, gate) = oneshot::channel();
        self.gates.borrow_mut().push(send);
        let answer = self.memory.control(worker, control);
        let answered = self.answered.clone();
        Box::pin(async move {
            let _ = gate.await;
            let answer = answer.await;
            answered.set(answered.get() + 1);
            answer
        })
    }
}

#[ui::test]
fn actions_started_together_are_all_answered(cx: &mut TestAppContext) {
    let source = Held {
        memory: MemoryWorkers::new(vec![workspace()]),
        ..Default::default()
    };
    cx.update(ui::init);
    let shared: Rc<dyn WorkerSource> = Rc::new(source.clone());
    let (view, vcx) =
        cx.add_window_view(|_, cx| WorkersView::new(shared, WorkersCopy::default(), cx));
    vcx.run_until_parked();
    // Two on one worker and one on another: no later one drops an earlier.
    vcx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.control("w1", WorkerControl::Pause, cx);
            view.control("w1", WorkerControl::Stop, cx);
            view.control("w2", WorkerControl::Pause, cx);
        })
    });
    vcx.update(|_, cx| assert_eq!(view.read(cx).pending_controls(), 3));
    for gate in source.gates.borrow_mut().drain(..) {
        let _ = gate.send(());
    }
    vcx.run_until_parked();
    assert_eq!(source.answered.get(), 3);
    vcx.update(|_, cx| {
        let view = view.read(cx);
        // Each answered action leaves; the view read what they did.
        assert_eq!(view.pending_controls(), 0);
        let states: Vec<WorkerState> = view.workspaces()[0]
            .workers
            .iter()
            .map(|w| w.state)
            .collect();
        assert_eq!(states, [WorkerState::Failed, WorkerState::Paused]);
    });
}

#[ui::test]
fn a_filter_is_kept_per_workspace(cx: &mut TestAppContext) {
    let mut other = workspace();
    other.id = "other".into();
    let source = MemoryWorkers::new(vec![workspace(), other]);
    let (view, vcx, _) = mount(cx, &source);
    let set = |vcx: &mut VisualTestContext, ws: &str, state| {
        vcx.update(|_, cx| view.update(cx, |view, cx| view.set_filter(ws, state, cx)))
    };
    vcx.update(|_, cx| assert_eq!(view.read(cx).filter("ws"), None));
    set(vcx, "ws", Some(FleetState::Working));
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert_eq!(view.filter("ws"), Some(FleetState::Working));
        assert_eq!(view.filter("other"), None);
    });
    set(vcx, "other", Some(FleetState::Paused));
    set(vcx, "ws", None);
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert_eq!(view.filter("ws"), None);
        assert_eq!(view.filter("other"), Some(FleetState::Paused));
    });
}

#[ui::test]
fn a_report_is_told_in_seconds_minutes_or_hours_ago(cx: &mut TestAppContext) {
    let source = MemoryWorkers::new(vec![workspace()]);
    let (view, vcx, _) = mount(cx, &source);
    let now: u64 = 1_000_000_000;
    vcx.update(|_, cx| view.update(cx, |view, cx| view.set_clock(Rc::new(move || now), cx)));
    let words = |vcx: &mut VisualTestContext, at: Option<u64>| {
        vcx.update(|_, cx| view.read(cx).reported_words(at).to_string())
    };
    let secs = |n: u64| Some(now - n * 1000);
    assert_eq!(words(vcx, None), "not yet");
    assert_eq!(words(vcx, secs(0)), "just now");
    assert_eq!(words(vcx, secs(4)), "just now");
    // A report from a clock running ahead is just now, not a negative age.
    assert_eq!(words(vcx, Some(now + 60_000)), "just now");
    assert_eq!(words(vcx, secs(5)), "5s ago");
    assert_eq!(words(vcx, secs(59)), "59s ago");
    assert_eq!(words(vcx, secs(60)), "1m ago");
    assert_eq!(words(vcx, secs(3599)), "59m ago");
    assert_eq!(words(vcx, secs(3600)), "1h ago");
    assert_eq!(words(vcx, secs(26 * 3600)), "26h ago");
}

#[ui::test]
fn a_refusal_during_a_read_is_kept_until_the_next_read(cx: &mut TestAppContext) {
    let source = Held {
        memory: MemoryWorkers::new(vec![workspace()]),
        ..Default::default()
    };
    cx.update(ui::init);
    let shared: Rc<dyn WorkerSource> = Rc::new(source.clone());
    let (view, vcx) =
        cx.add_window_view(|_, cx| WorkersView::new(shared, WorkersCopy::default(), cx));
    vcx.run_until_parked();
    source.hold_reads.set(true);
    vcx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.control("w1", WorkerControl::Pause, cx);
            view.control("nobody", WorkerControl::Pause, cx);
        })
    });
    // The pause lands and starts a read; the refusal lands while it runs.
    let _ = source.gates.borrow_mut().remove(0).send(());
    vcx.run_until_parked();
    assert_eq!(source.reads.borrow().len(), 1);
    let _ = source.gates.borrow_mut().remove(0).send(());
    vcx.run_until_parked();
    let error = |vcx: &mut VisualTestContext| {
        vcx.update(|_, cx| view.read(cx).error().map(|e| e.to_string()))
    };
    assert_eq!(error(vcx), Some("No such worker.".into()));
    // The read that began before the refusal leaves it shown.
    let _ = source.reads.borrow_mut().remove(0).send(());
    vcx.run_until_parked();
    assert_eq!(error(vcx), Some("No such worker.".into()));
    vcx.update(|_, cx| {
        assert_eq!(
            view.read(cx).workspaces()[0].workers[0].state,
            WorkerState::Paused
        )
    });
    // The next read clears it.
    source.hold_reads.set(false);
    vcx.update(|_, cx| view.update(cx, |view, cx| view.reload(cx)));
    vcx.run_until_parked();
    assert_eq!(error(vcx), None);
}

#[ui::test]
fn a_waiting_action_redraws_when_it_starts_and_when_it_ends(cx: &mut TestAppContext) {
    let source = Held {
        memory: MemoryWorkers::new(vec![workspace()]),
        ..Default::default()
    };
    cx.update(ui::init);
    let shared: Rc<dyn WorkerSource> = Rc::new(source.clone());
    let (view, vcx) =
        cx.add_window_view(|_, cx| WorkersView::new(shared, WorkersCopy::default(), cx));
    vcx.run_until_parked();
    let notified = Rc::new(std::cell::Cell::new(0));
    let count = notified.clone();
    vcx.update(|_, cx| {
        cx.observe(&view, move |_, _| count.set(count.get() + 1))
            .detach()
    });
    vcx.update(|_, cx| view.update(cx, |view, cx| view.control("w1", WorkerControl::Pause, cx)));
    vcx.run_until_parked();
    assert_eq!(notified.get(), 1, "the wait shows at once");
    // With the read that follows held, the end of the wait still shows.
    source.hold_reads.set(true);
    for gate in source.gates.borrow_mut().drain(..) {
        let _ = gate.send(());
    }
    vcx.run_until_parked();
    assert_eq!(notified.get(), 2, "the end of the wait shows");
    vcx.update(|_, cx| assert_eq!(view.read(cx).pending_controls(), 0));
}
