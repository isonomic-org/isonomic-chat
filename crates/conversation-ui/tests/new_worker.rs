// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Starting a worker from a workspace, and following workers live: the
//! form's choices and checks, a start asked twice, refusals for open and
//! closed forms, changes the source reports without a read, and a change
//! that lands while a read is on its way (more in `reads`).

extern crate ui as gpui;

#[path = "new_worker/held.rs"]
mod held;
#[path = "new_worker/reads.rs"]
mod reads;

use conversation_host::workers::{
    Cell, Placement, Repository, Worker, WorkerBrief, WorkerState, Workspace,
};
use conversation_host::{MemoryWorkers, WorkerSource};
use conversation_ui::{StartField, WorkersCopy, WorkersEvent, WorkersView};
use held::Held;
use std::cell::RefCell;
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
            thread: None,
            id: "one".into(),
            name: "Solo".into(),
            repositories: vec![repo("engine")],
            workers: vec![Worker {
                state: WorkerState::Running,
                ..Worker::new("w1", "Fix a test", "engine")
            }],
        },
        Workspace {
            thread: None,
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
                repositories: vec!["engine".into()],
                after: Vec::new(),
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
        view.set_repository("engine", true, cx);
        view.start_worker(cx);
    });
    vcx.update(|_, cx| assert_eq!(view.read(cx).start_missing(), Some(StartField::Repository)));
    act(vcx, &view, |view, _, cx| {
        view.set_repository("site", true, cx);
        view.pick_placement(Placement::Remote, cx);
        view.start_worker(cx);
    });
    let workers = workers_of(vcx, &view, "two");
    assert_eq!(workers.len(), 1);
    assert_eq!(workers[0].repository, "site");
    assert!(matches!(workers[0].cell, Cell::Remote(_)));
}

#[ui::test]
fn a_worker_takes_several_repositories_and_workers_to_start_after(cx: &mut TestAppContext) {
    let mut held = workspaces();
    held[1].workers = vec![
        Worker {
            state: WorkerState::Running,
            ..Worker::new("w2", "Write the guide", "site")
        },
        Worker {
            state: WorkerState::Done,
            ..Worker::new("w3", "Draft the outline", "site")
        },
    ];
    let source = MemoryWorkers::new(held);
    let (view, vcx, _) = mount(cx, Rc::new(source.clone()));
    act(vcx, &view, |view, window, cx| {
        view.new_worker("two", window, cx);
        // Chosen in any order, sent in the workspace's.
        view.set_repository("site", true, cx);
        view.set_repository("sdk", true, cx);
        view.set_after("w2", true, cx);
        // A done worker is not one to wait for, nor one of another workspace.
        view.set_after("w3", true, cx);
        view.set_after("w1", true, cx);
        view.fill_brief("Publish the guide", window, cx);
    });
    vcx.update(|_, cx| {
        let brief = view.read(cx).worker_brief(cx).expect("a brief");
        assert_eq!(brief.repositories, ["sdk", "site"]);
        assert_eq!(brief.after, ["w2"]);
    });
    // Left out again, a repository or a worker is not sent.
    act(vcx, &view, |view, _, cx| {
        view.set_repository("sdk", false, cx);
        view.set_after("w2", false, cx);
    });
    vcx.update(|_, cx| {
        let brief = view.read(cx).worker_brief(cx).expect("a brief");
        assert_eq!(brief.repositories, ["site"]);
        assert!(brief.after.is_empty());
    });
    act(vcx, &view, |view, _, cx| {
        view.set_repository("sdk", true, cx);
        view.set_after("w2", true, cx);
    });
    // One that finishes after it was chosen is no longer waited on.
    assert!(source.report("w2", |w| w.state = WorkerState::Done));
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let brief = view.read(cx).worker_brief(cx).expect("a brief");
        assert!(brief.after.is_empty());
    });
    act(vcx, &view, |view, _, cx| view.start_worker(cx));
    let workers = workers_of(vcx, &view, "two");
    assert_eq!(workers.len(), 3);
    assert_eq!(workers[0].repository, "sdk, site");
    // With every repository left out, nothing starts.
    act(vcx, &view, |view, window, cx| {
        view.new_worker("two", window, cx);
        view.fill_brief("Another", window, cx);
        view.start_worker(cx);
    });
    vcx.update(|_, cx| assert_eq!(view.read(cx).start_missing(), Some(StartField::Repository)));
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
    source.answers.borrow_mut().push_back(stale);
    vcx.run_until_parked();
    assert_eq!(workers_of(vcx, &view, "one")[0].state, WorkerState::Paused);
    source.release();
    vcx.run_until_parked();
    assert_eq!(workers_of(vcx, &view, "one")[0].state, WorkerState::Paused);
}

#[ui::test]
fn a_form_on_its_way_takes_no_edits_until_refused(cx: &mut TestAppContext) {
    let source = Held::new(vec![Placement::Local, Placement::Remote]);
    source.refuse.set(true);
    let (view, vcx, _) = mount(cx, Rc::new(source.clone()));
    act(vcx, &view, |view, window, cx| {
        view.new_worker("two", window, cx);
        view.set_repository("sdk", true, cx);
        view.fill_brief("Fix it", window, cx);
        view.start_worker(cx);
        view.set_repository("site", true, cx);
        view.pick_placement(Placement::Remote, cx);
        view.fill_brief("Something else", window, cx);
    });
    let sent = WorkerBrief {
        workspace: "two".into(),
        repositories: vec!["sdk".into()],
        after: Vec::new(),
        placement: Placement::Local,
        brief: "Fix it".into(),
    };
    vcx.update(|_, cx| assert_eq!(view.read(cx).worker_brief(cx), Ok(sent.clone())));
    source.release();
    vcx.run_until_parked();
    // Refused, the form can be changed again.
    act(vcx, &view, |view, window, cx| {
        view.pick_placement(Placement::Remote, cx);
        view.fill_brief("Try remotely", window, cx);
    });
    vcx.update(|_, cx| {
        let brief = view.read(cx).worker_brief(cx).expect("a brief");
        assert_eq!(brief.placement, Placement::Remote);
        assert_eq!(brief.brief, "Try remotely");
    });
}
