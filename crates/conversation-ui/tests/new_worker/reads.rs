// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads asked for while one is on its way: a `Stale` or a worker in a
//! workspace not read yet waits for the read in flight and asks for one
//! more, however many come; a start that lands during a read outlives it,
//! and so does a change that lands during a read that fails.

use super::{Held, act, mount, workers_of, workspaces};
use conversation_host::workers::{Placement, Worker, WorkerChange, WorkerState, Workspace};
use conversation_ui::WorkersEvent;
use std::rc::Rc;
use ui::TestAppContext;

fn third(workers: Vec<Worker>) -> Workspace {
    Workspace {
        thread: None,
        id: "three".into(),
        name: "Trio".into(),
        repositories: Vec::new(),
        workers,
    }
}

#[ui::test]
fn stale_during_a_read_reads_once_more_after_it_lands(cx: &mut TestAppContext) {
    let source = Held::new(vec![Placement::Local]);
    let (view, vcx, _) = mount(cx, Rc::new(source.clone()));
    assert_eq!(source.reads.get(), 1);
    source.hold_reads.set(true);
    act(vcx, &view, |view, _, cx| view.reload(cx));
    let mut fewer = workspaces();
    fewer.pop();
    source.memory.set(fewer.clone());
    source.memory.set(fewer);
    vcx.run_until_parked();
    assert_eq!(source.reads.get(), 2, "the read in flight is not dropped");

    // It answers as the source was; the read after it, as it is now.
    source.answers.borrow_mut().push_back(workspaces());
    source.hold_reads.set(false);
    source.release();
    vcx.run_until_parked();
    assert_eq!(source.reads.get(), 3, "one more read for both");
    vcx.update(|_, cx| assert_eq!(view.read(cx).workspaces().len(), 1));
}

#[ui::test]
fn a_worker_in_an_unknown_workspace_waits_for_the_read_in_flight(cx: &mut TestAppContext) {
    let source = Held::new(vec![Placement::Local]);
    let (view, vcx, _) = mount(cx, Rc::new(source.clone()));
    source.hold_reads.set(true);
    act(vcx, &view, |view, _, cx| view.reload(cx));
    for id in ["w8", "w9"] {
        source.tell(WorkerChange::Updated {
            workspace: "three".into(),
            worker: Box::new(Worker::new(id, "Tidy up", "site")),
        });
    }
    vcx.run_until_parked();
    assert_eq!(source.reads.get(), 2, "no read for each change");

    let mut now = workspaces();
    now.push(third(vec![
        Worker::new("w9", "Tidy up", "site"),
        Worker::new("w8", "Tidy up", "site"),
    ]));
    source.answers.borrow_mut().extend([workspaces(), now]);
    source.release();
    vcx.run_until_parked();
    assert_eq!(source.reads.get(), 3, "one more read, after the first");
    source.release();
    vcx.run_until_parked();
    let ids: Vec<String> = workers_of(vcx, &view, "three")
        .into_iter()
        .map(|w| w.id)
        .collect();
    assert_eq!(ids, ["w9", "w8"]);
    assert_eq!(source.reads.get(), 3);
}

#[ui::test]
fn a_start_that_lands_during_a_read_outlives_it(cx: &mut TestAppContext) {
    let source = Held::new(vec![Placement::Local]);
    // Only the start's answer tells the view of the new worker.
    source.silent.set(true);
    let (view, vcx, events) = mount(cx, Rc::new(source.clone()));
    vcx.update(|_, cx| assert!(!view.read(cx).is_live()));
    act(vcx, &view, |view, window, cx| {
        view.new_worker("one", window, cx);
        view.fill_brief("Bump the pin", window, cx);
        view.start_worker(cx);
    });
    source.hold_reads.set(true);
    act(vcx, &view, |view, _, cx| view.reload(cx));
    // The read is answered as the source was before the start.
    source.answers.borrow_mut().push_back(workspaces());
    source.release_at(0);
    vcx.run_until_parked();
    let started = workers_of(vcx, &view, "one");
    assert_eq!(started.len(), 2);
    assert!(matches!(&events.borrow()[..], [WorkersEvent::Started(id)] if *id == started[0].id));

    source.release();
    vcx.run_until_parked();
    let after = workers_of(vcx, &view, "one");
    assert_eq!(after, started, "the read does not take the new worker away");
    assert_eq!(after[0].state, WorkerState::Queued);
}

#[ui::test]
fn a_change_during_a_failed_read_stays_shown(cx: &mut TestAppContext) {
    let source = Held::new(vec![Placement::Local]);
    let (view, vcx, _) = mount(cx, Rc::new(source.clone()));
    source.hold_reads.set(true);
    source.fail_reads.set(true);
    act(vcx, &view, |view, _, cx| view.reload(cx));
    source
        .memory
        .report("w1", |w| w.state = WorkerState::Paused);
    vcx.run_until_parked();
    source.release();
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let view = view.read(cx);
        assert_eq!(
            view.error().map(|e| e.as_ref()),
            Some("The coordinator is away.")
        );
    });
    assert_eq!(workers_of(vcx, &view, "one")[0].state, WorkerState::Paused);

    // The next read answers as the source is now: the worker was resumed
    // since, and nothing from the failed read is laid over it.
    source.fail_reads.set(false);
    let mut now = workspaces();
    now[0].workers[0].state = WorkerState::Running;
    source.answers.borrow_mut().push_back(now);
    act(vcx, &view, |view, _, cx| view.reload(cx));
    source.release();
    vcx.run_until_parked();
    vcx.update(|_, cx| assert_eq!(view.read(cx).error(), None));
    assert_eq!(workers_of(vcx, &view, "one")[0].state, WorkerState::Running);
}
