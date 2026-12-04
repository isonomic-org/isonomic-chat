// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Starting a worker from a workspace, and following workers live: the
//! form's choices and checks, a start asked twice, refusals for open and
//! closed forms, changes the source reports without a read, and a change
//! that lands while a read is on its way.

extern crate ui as gpui;

use conversation_host::workers::{
    Cell, Placement, Repository, Worker, WorkerBrief, WorkerChanges, WorkerState, Workspace,
};
use conversation_host::{HostError, HostFuture, MemoryWorkers, WorkerSource};
use conversation_ui::{StartField, WorkersCopy, WorkersEvent, WorkersView};
use futures::channel::oneshot;
use std::cell::{Cell as Flag, RefCell};
use std::rc::Rc;
use ui::{Entity, TestAppContext, VisualTestContext};

fn repo(name: &str) -> Repository {
    Repository {
        name: name.into(),
        branch: None,
    }
}

fn workspaces() -> Vec<Workspace> {
    vec![
        Workspace {
            id: "one".into(),
            name: "Solo".into(),
            repositories: vec![repo("engine")],
            workers: vec![Worker {
                state: WorkerState::Running,
                ..Worker::new("w1", "Fix a test", "engine")
            }],
        },
        Workspace {
            id: "two".into(),
            name: "Pair".into(),
            repositories: vec![repo("sdk"), repo("site")],
            workers: Vec::new(),
        },
    ]
}

type Events = Rc<RefCell<Vec<WorkersEvent>>>;

fn mount(
    cx: &mut TestAppContext,
    source: Rc<dyn WorkerSource>,
) -> (Entity<WorkersView>, &mut VisualTestContext, Events) {
    cx.update(ui::init);
    let (view, vcx) =
        cx.add_window_view(|_, cx| WorkersView::new(source, WorkersCopy::default(), cx));
    let events = Events::default();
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

fn act(
    vcx: &mut VisualTestContext,
    view: &Entity<WorkersView>,
    f: impl FnOnce(&mut WorkersView, &mut ui::Window, &mut ui::Context<WorkersView>),
) {
    vcx.update(|window, cx| view.update(cx, |view, cx| f(view, window, cx)));
    vcx.run_until_parked();
}

fn workers_of(vcx: &mut VisualTestContext, view: &Entity<WorkersView>, ws: &str) -> Vec<Worker> {
    vcx.update(|_, cx| {
        view.read(cx)
            .workspaces()
            .iter()
            .find(|w| w.id == ws)
            .map(|w| w.workers.clone())
            .unwrap_or_default()
    })
}

#[ui::test]
fn a_worker_starts_from_its_workspace_with_a_trimmed_brief(cx: &mut TestAppContext) {
    let source = MemoryWorkers::new(workspaces());
    let (view, vcx, events) = mount(cx, Rc::new(source.clone()));
    act(vcx, &view, |view, window, cx| {
        assert_eq!(view.placements(), [Placement::Local, Placement::Remote]);
        view.new_worker("one", window, cx);
    });
    // One repository is chosen for the person; so is the first placement.
    vcx.update(|_, cx| assert_eq!(view.read(cx).new_worker_in(), Some("one")));
    // A brief of spaces only starts nothing.
    act(vcx, &view, |view, window, cx| {
        view.fill_brief("  \n ", window, cx);
        view.start_worker(cx);
    });
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert_eq!(view.start_missing(), Some(StartField::Brief));
        assert_eq!(view.pending_starts(), 0);
    });
    act(vcx, &view, |view, window, cx| {
        view.fill_brief("\n  Bump the harness pin \nThen run the suite.", window, cx);
        let brief = view.worker_brief(cx).unwrap();
        assert_eq!(
            brief,
            WorkerBrief {
                workspace: "one".into(),
                repository: "engine".into(),
                placement: Placement::Local,
                brief: "Bump the harness pin \nThen run the suite.".into(),
            }
        );
        view.start_worker(cx);
    });
    let workers = workers_of(vcx, &view, "one");
    assert_eq!(workers.len(), 2);
    let started = &workers[0];
    assert_eq!(started.task, "Bump the harness pin");
    assert_eq!(started.state, WorkerState::Queued);
    assert_eq!(started.cell, Cell::Local);
    vcx.update(|_, cx| assert_eq!(view.read(cx).new_worker_in(), None));
    assert_eq!(
        events.borrow().as_slice(),
        [WorkersEvent::Started(started.id.clone())]
    );
}

#[ui::test]
fn a_repository_must_be_chosen_and_only_offered_choices_count(cx: &mut TestAppContext) {
    let source = MemoryWorkers::new(workspaces());
    let (view, vcx, _) = mount(cx, Rc::new(source.clone()));
    act(vcx, &view, |view, window, cx| {
        view.new_worker("two", window, cx);
        view.fill_brief("Write the guide", window, cx);
        view.start_worker(cx);
    });
    vcx.update(|_, cx| assert_eq!(view.read(cx).start_missing(), Some(StartField::Repository)));
    act(vcx, &view, |view, _, cx| {
        // Another workspace's repository is not one to choose.
        view.pick_repository("engine", cx);
        view.start_worker(cx);
    });
    vcx.update(|_, cx| assert_eq!(view.read(cx).start_missing(), Some(StartField::Repository)));
    act(vcx, &view, |view, _, cx| {
        view.pick_repository("site", cx);
        view.pick_placement(Placement::Remote, cx);
        view.start_worker(cx);
    });
    let workers = workers_of(vcx, &view, "two");
    assert_eq!(workers.len(), 1);
    assert_eq!(workers[0].repository, "site");
    assert!(matches!(workers[0].cell, Cell::Remote(_)));
}

#[ui::test]
fn a_source_that_cannot_start_workers_offers_no_form(cx: &mut TestAppContext) {
    let source = Held::new(Vec::new());
    let (view, vcx, _) = mount(cx, Rc::new(source));
    act(vcx, &view, |view, window, cx| {
        view.new_worker("one", window, cx)
    });
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert!(view.placements().is_empty());
        assert_eq!(view.new_worker_in(), None);
    });
}

#[ui::test]
fn a_start_asked_again_while_on_its_way_runs_once(cx: &mut TestAppContext) {
    let source = Held::new(vec![Placement::Local]);
    let (view, vcx, _) = mount(cx, Rc::new(source.clone()));
    act(vcx, &view, |view, window, cx| {
        view.new_worker("one", window, cx);
        view.fill_brief("Fix it", window, cx);
        view.start_worker(cx);
        view.start_worker(cx);
    });
    assert_eq!(source.gates.borrow().len(), 1);
    vcx.update(|_, cx| assert!(view.read(cx).is_starting()));
    source.release();
    vcx.run_until_parked();
    assert_eq!(workers_of(vcx, &view, "one").len(), 2);
    vcx.update(|_, cx| assert_eq!(view.read(cx).pending_starts(), 0));
}

#[ui::test]
fn a_refusal_shows_on_its_form_or_else_on_the_view(cx: &mut TestAppContext) {
    let source = Held::new(vec![Placement::Local]);
    source.refuse.set(true);
    let (view, vcx, _) = mount(cx, Rc::new(source.clone()));
    act(vcx, &view, |view, window, cx| {
        view.new_worker("one", window, cx);
        view.fill_brief("Fix it", window, cx);
        view.start_worker(cx);
    });
    source.release();
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert_eq!(
            view.start_error().map(|e| e.as_ref()),
            Some("No cell is free.")
        );
        assert!(!view.is_starting(), "it can be asked again");
        assert_eq!(view.error(), None);
    });
    // Asked again and closed while on its way: the view says so.
    act(vcx, &view, |view, _, cx| {
        view.start_worker(cx);
        view.cancel_new_worker(cx);
    });
    source.release();
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert_eq!(view.new_worker_in(), None);
        assert_eq!(view.error().map(|e| e.as_ref()), Some("No cell is free."));
    });
}

#[ui::test]
fn workers_change_live_without_a_read(cx: &mut TestAppContext) {
    let source = MemoryWorkers::new(workspaces());
    let (view, vcx, _) = mount(cx, Rc::new(source.clone()));
    vcx.update(|_, cx| assert!(view.read(cx).is_live()));
    assert_eq!(source.listeners(), 1);
    assert!(source.report("w1", |w| {
        w.progress = Some(0.5);
        w.steps = 12;
        w.cell = Cell::Remote("eu-2".into());
    }));
    vcx.run_until_parked();
    let w1 = workers_of(vcx, &view, "one").remove(0);
    assert_eq!(w1.progress, Some(0.5));
    assert_eq!(w1.steps, 12);
    assert_eq!(w1.cell, Cell::Remote("eu-2".into()));
    assert!(source.report("w1", |w| w.state = WorkerState::Done));
    vcx.run_until_parked();
    assert_eq!(workers_of(vcx, &view, "one")[0].state, WorkerState::Done);
    // Anything else calls for a read.
    let mut changed = workspaces();
    changed.pop();
    source.set(changed);
    vcx.run_until_parked();
    vcx.update(|_, cx| assert_eq!(view.read(cx).workspaces().len(), 1));
}

#[ui::test]
fn a_change_during_a_read_outlives_it(cx: &mut TestAppContext) {
    let source = Held::new(vec![Placement::Local]);
    let (view, vcx, _) = mount(cx, Rc::new(source.clone()));
    source.hold_reads.set(true);
    act(vcx, &view, |view, _, cx| view.reload(cx));
    // The read was answered before the change, but lands after it.
    source
        .memory
        .report("w1", |w| w.state = WorkerState::Paused);
    let stale = workspaces();
    *source.answer.borrow_mut() = Some(stale);
    vcx.run_until_parked();
    assert_eq!(workers_of(vcx, &view, "one")[0].state, WorkerState::Paused);
    source.release();
    vcx.run_until_parked();
    assert_eq!(workers_of(vcx, &view, "one")[0].state, WorkerState::Paused);
}

/// A memory source whose starts (and, while set, reads) wait until
/// released, offering the placements it is made with.
#[derive(Clone)]
struct Held {
    memory: MemoryWorkers,
    placements: Vec<Placement>,
    gates: Rc<RefCell<Vec<oneshot::Sender<()>>>>,
    refuse: Rc<Flag<bool>>,
    hold_reads: Rc<Flag<bool>>,
    /// What a held read answers, if set: the source as it was.
    answer: Rc<RefCell<Option<Vec<Workspace>>>>,
}

impl Held {
    fn new(placements: Vec<Placement>) -> Self {
        Self {
            memory: MemoryWorkers::new(workspaces()),
            placements,
            gates: Rc::default(),
            refuse: Rc::default(),
            hold_reads: Rc::default(),
            answer: Rc::default(),
        }
    }

    fn gate(&self) -> oneshot::Receiver<()> {
        let (send, receive) = oneshot::channel();
        self.gates.borrow_mut().push(send);
        receive
    }

    fn release(&self) {
        for gate in self.gates.borrow_mut().drain(..) {
            let _ = gate.send(());
        }
    }
}

impl WorkerSource for Held {
    fn workspaces(&self) -> HostFuture<Vec<Workspace>> {
        if !self.hold_reads.get() {
            return self.memory.workspaces();
        }
        let gate = self.gate();
        let answer = self.answer.clone();
        Box::pin(async move {
            let _ = gate.await;
            Ok(answer.borrow_mut().take().unwrap_or_default())
        })
    }

    fn placements(&self) -> Vec<Placement> {
        self.placements.clone()
    }

    fn start(&self, brief: WorkerBrief) -> HostFuture<Worker> {
        let gate = self.gate();
        let answer = if self.refuse.get() {
            Err(HostError::new("refused", "No cell is free."))
        } else {
            self.memory.start_now(brief)
        };
        Box::pin(async move {
            let _ = gate.await;
            answer
        })
    }

    fn changes(&self) -> Option<WorkerChanges> {
        self.memory.changes()
    }
}
