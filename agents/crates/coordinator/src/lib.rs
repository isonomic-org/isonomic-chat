// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Project coordinators (W6): one long-lived coordinator per project. It
//! owns the project's repositories and memory, delegates tasks to workers in
//! cells, runs them in parallel and reports back into the project's thread.
//!
//! The actor runtime gives coordinators and workers their mailboxes, topics
//! and runtime spawning. Every coordinator turn still runs on the harness
//! (one event log, one policy, one approval path); the actor runtime never
//! talks to a model or a tool directly. State persists in the engine
//! database, so a coordinator comes back after a restart.
//!
//! The engine supplies three ports ([`Deps`]): [`Workers`] starts a worker
//! for a task (a cell plus the protocol bridge), [`Turns`] wakes the
//! coordinator's harness session when something needs its attention, and
//! [`Store`] persists projects, tasks and memory. [`Coordinators`] is the
//! only handle the engine holds; no actor-runtime type crosses it.

mod actor;
mod ports;
mod runtime;
pub mod tools;

pub use ports::{
    Deps, Limits, MemoryStore, Note, Outcome, Project, Store, StoreError, Turns, Wake, Workers,
};
pub use runtime::{Coordinator, CoordinatorError, Coordinators};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ProjectId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Repository {
    pub url: String,
    pub default_branch: String,
}

/// Where a worker runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Placement {
    /// A cell on this Mac.
    Local,
    /// A microVM on a remote host.
    Remote,
}

/// One delegated piece of work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub project: ProjectId,
    pub brief: String,
    pub repositories: Vec<String>,
    pub placement: Placement,
    /// Tasks it must wait for; the rest run in parallel.
    pub after: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskState {
    Queued,
    /// A worker was asked for; its cell is not running yet.
    Starting,
    Running {
        cell: String,
    },
    Waiting {
        on: String,
    },
    Done {
        summary: String,
    },
    Failed {
        reason: String,
    },
}

impl TaskState {
    /// Done or failed: nothing more will happen to it.
    pub fn is_settled(&self) -> bool {
        matches!(self, Self::Done { .. } | Self::Failed { .. })
    }

    /// A worker holds it (starting, running or waiting).
    pub fn is_active(&self) -> bool {
        matches!(
            self,
            Self::Starting | Self::Running { .. } | Self::Waiting { .. }
        )
    }
}

/// Which queued tasks can start now: every dependency is done.
pub fn ready(tasks: &[(Task, TaskState)]) -> Vec<&Task> {
    let done = |id: &str| {
        tasks
            .iter()
            .any(|(t, s)| t.id == id && matches!(s, TaskState::Done { .. }))
    };
    tasks
        .iter()
        .filter(|(t, s)| matches!(s, TaskState::Queued) && t.after.iter().all(|a| done(a)))
        .map(|(t, _)| t)
        .collect()
}

/// Fails every queued task that depends, directly or through other tasks,
/// on a failed one. Returns the ids it failed, in the order it failed them.
pub fn cascade_failures(tasks: &mut [(Task, TaskState)]) -> Vec<String> {
    let mut failed = Vec::new();
    loop {
        let next = tasks.iter().position(|(t, s)| {
            matches!(s, TaskState::Queued)
                && t.after.iter().any(|a| {
                    tasks
                        .iter()
                        .any(|(d, ds)| &d.id == a && matches!(ds, TaskState::Failed { .. }))
                })
        });
        let Some(i) = next else {
            return failed;
        };
        let dep = tasks[i]
            .0
            .after
            .iter()
            .find(|a| {
                tasks
                    .iter()
                    .any(|(d, ds)| &d.id == *a && matches!(ds, TaskState::Failed { .. }))
            })
            .cloned()
            .unwrap_or_default();
        tasks[i].1 = TaskState::Failed {
            reason: format!("dependency {dep} failed"),
        };
        failed.push(tasks[i].0.id.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: &str, after: &[&str]) -> Task {
        Task {
            id: id.into(),
            project: ProjectId("p".into()),
            brief: String::new(),
            repositories: vec![],
            placement: Placement::Local,
            after: after.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn independent_tasks_start_together() {
        let tasks = vec![
            (task("a", &[]), TaskState::Queued),
            (task("b", &[]), TaskState::Queued),
            (task("c", &["a"]), TaskState::Queued),
        ];
        let ids: Vec<_> = ready(&tasks).iter().map(|t| t.id.clone()).collect();
        assert_eq!(ids, ["a", "b"]);
    }

    #[test]
    fn a_failure_reaches_every_dependent() {
        let mut tasks = vec![
            (task("d", &["c"]), TaskState::Queued),
            (task("a", &[]), TaskState::Failed { reason: "x".into() }),
            (task("b", &[]), TaskState::Queued),
            (task("c", &["a", "b"]), TaskState::Queued),
        ];
        assert_eq!(cascade_failures(&mut tasks), ["c", "d"]);
        assert_eq!(tasks[2].1, TaskState::Queued);
        assert_eq!(
            tasks[0].1,
            TaskState::Failed {
                reason: "dependency c failed".into()
            }
        );
    }
}
