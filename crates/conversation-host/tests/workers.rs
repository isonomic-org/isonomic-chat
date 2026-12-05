// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The memory workers source: what a start needs, where it places the
//! worker, and the changes it reports.

use conversation_host::workers::{
    Cell, Placement, Repository, WorkerBrief, WorkerChange, WorkerControl, WorkerState, Workspace,
};
use conversation_host::{MemoryWorkers, WorkerSource};
use futures::StreamExt as _;
use futures::executor::block_on;

fn source() -> MemoryWorkers {
    MemoryWorkers::new(vec![Workspace {
        thread: None,
        id: "ws".into(),
        name: "Release".into(),
        repositories: vec![Repository {
            name: "engine".into(),
            branch: None,
        }],
        workers: Vec::new(),
    }])
}

fn brief(text: &str) -> WorkerBrief {
    WorkerBrief {
        workspace: "ws".into(),
        repository: "engine".into(),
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
        repository: "site".into(),
        ..brief("Fix it")
    };
    assert_eq!(source.start_now(unknown).unwrap_err().code, "not_found");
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
    assert_eq!(read[0].workers, std::slice::from_ref(&worker));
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
