// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The memory workers source: what a start needs, where it places the
//! worker, the controls it offers by state, and the changes it reports.

use conversation_host::workers::{
    Cell, Placement, Repository, Worker, WorkerBrief, WorkerChange, WorkerControl, WorkerState,
    Workspace,
};
use conversation_host::{MemoryWorkers, WorkerSource};
use futures::StreamExt as _;
use futures::executor::block_on;

fn source() -> MemoryWorkers {
    MemoryWorkers::new(vec![Workspace {
        thread: None,
        id: "ws".into(),
        name: "Release".into(),
        repositories: ["engine", "sdk"]
            .map(|name| Repository {
                name: name.into(),
                branch: None,
            })
            .into(),
        workers: vec![Worker::new("w1", "Fix a test", "engine")],
    }])
}

fn brief(text: &str) -> WorkerBrief {
    WorkerBrief {
        workspace: "ws".into(),
        repositories: vec!["engine".into()],
        after: Vec::new(),
        placement: Placement::Remote,
        brief: text.into(),
    }
}

#[test]
fn a_start_needs_a_brief_a_workspace_and_one_of_its_repositories() {
    let source = source();
    assert_eq!(source.start_now(brief(" \n ")).unwrap_err().code, "missing");
    let elsewhere = WorkerBrief {
        workspace: "other".into(),
        ..brief("Fix it")
    };
    assert_eq!(source.start_now(elsewhere).unwrap_err().code, "not_found");
    let unknown = WorkerBrief {
        repositories: vec!["engine".into(), "site".into()],
        ..brief("Fix it")
    };
    assert_eq!(source.start_now(unknown).unwrap_err().code, "not_found");
    let none = WorkerBrief {
        repositories: Vec::new(),
        ..brief("Fix it")
    };
    assert_eq!(source.start_now(none).unwrap_err().code, "missing");
    let stranger = WorkerBrief {
        after: vec!["w9".into()],
        ..brief("Fix it")
    };
    assert_eq!(source.start_now(stranger).unwrap_err().code, "not_found");
}

#[test]
fn a_start_takes_several_repositories_and_workers_to_start_after() {
    let source = source();
    let both = WorkerBrief {
        repositories: vec!["engine".into(), "sdk".into()],
        after: vec!["w1".into()],
        ..brief("Bump the pin")
    };
    let worker = source.start_now(both).unwrap();
    assert_eq!(worker.repository, "engine, sdk");
    assert_eq!(worker.state, WorkerState::Queued);
}

#[test]
fn the_memory_source_offers_the_controls_that_fit_each_state() {
    let source = source();
    let offered = |state| {
        source.controls(&Worker {
            state,
            ..Worker::new("w", "x", "engine")
        })
    };
    use WorkerControl::*;
    assert_eq!(offered(WorkerState::Queued), [Pause, Stop]);
    assert_eq!(offered(WorkerState::Running), [Pause, Stop]);
    assert_eq!(offered(WorkerState::Paused), [Resume, Stop]);
    assert_eq!(offered(WorkerState::Failed), [Resume]);
    assert!(offered(WorkerState::Done).is_empty());
}

#[test]
fn a_started_worker_is_queued_first_where_it_was_placed_and_reported() {
    let source = source();
    let mut changes = source.changes().expect("the memory source reports");
    let worker = block_on(source.start(brief("\n Fix the test\nand say how"))).unwrap();
    assert_eq!(worker.task, "Fix the test");
    assert_eq!(worker.state, WorkerState::Queued);
    assert!(matches!(worker.cell, Cell::Remote(_)));
    let read = block_on(source.workspaces()).unwrap();
    assert_eq!(read[0].workers[0], worker);
    assert_eq!(
        block_on(changes.next()),
        Some(WorkerChange::Updated {
            workspace: "ws".into(),
            worker: Box::new(worker.clone()),
        })
    );
    // A control is reported too.
    block_on(source.control(&worker.id, WorkerControl::Pause)).unwrap();
    let Some(WorkerChange::Updated { worker: paused, .. }) = block_on(changes.next()) else {
        panic!("a change is reported");
    };
    assert_eq!(paused.state, WorkerState::Paused);
}
