// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the engine plugs into a coordinator: workers, turns and storage.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use cell::CellId;
use serde::{Deserialize, Serialize};

use crate::{ProjectId, Repository, Task, TaskState};

/// How many workers a project may run at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    pub max_workers: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self { max_workers: 4 }
    }
}

/// A project as the coordinator keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub id: ProjectId,
    pub name: String,
    pub repositories: Vec<Repository>,
    pub limits: Limits,
}

/// One thing the coordinator remembers about its project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub text: String,
}

/// How a worker's task ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Done { summary: String },
    Failed { reason: String },
}

impl From<Outcome> for TaskState {
    fn from(o: Outcome) -> Self {
        match o {
            Outcome::Done { summary } => TaskState::Done { summary },
            Outcome::Failed { reason } => TaskState::Failed { reason },
        }
    }
}

/// Starts and talks to workers. The engine backs it with a cell driver and
/// the protocol bridge; each worker runs one task in its own cell.
#[async_trait]
pub trait Workers: Send + Sync + 'static {
    /// Make and boot a cell for `task` and start its worker in it.
    async fn start(&self, task: &Task) -> Result<CellId, String>;
    /// Wait until the worker on `task` finishes.
    async fn finished(&self, task: &Task) -> Outcome;
    /// Hand a message to the worker running `task`.
    async fn message(&self, task: &str, text: &str) -> Result<(), String>;
}

/// Why a coordinator is woken for a turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wake {
    /// The engine restarted; these tasks lost their workers and were queued
    /// again.
    Resumed { requeued: Vec<String> },
    /// A task finished or failed.
    Settled { task: String, state: TaskState },
    /// Every task of the project has settled.
    AllSettled,
}

/// Runs a coordinator turn. The engine runs it as a harness session with
/// the coordinator preset (see [`crate::tools`]); its tool calls come back
/// through [`crate::Coordinator`]. Turns of one project never overlap: the
/// next wake waits for the previous one to return.
#[async_trait]
pub trait Turns: Send + Sync + 'static {
    async fn wake(&self, project: &ProjectId, why: Wake);
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("store: {0}")]
pub struct StoreError(pub String);

/// Persistence for projects, tasks and memory. The engine database backs it.
#[async_trait]
pub trait Store: Send + Sync + 'static {
    async fn save_project(&self, project: &Project) -> Result<(), StoreError>;
    async fn project(&self, id: &ProjectId) -> Result<Option<Project>, StoreError>;
    async fn projects(&self) -> Result<Vec<ProjectId>, StoreError>;
    /// Insert or replace a task's state; tasks keep the order they were
    /// first saved in.
    async fn save_task(&self, task: &Task, state: &TaskState) -> Result<(), StoreError>;
    async fn tasks(&self, project: &ProjectId) -> Result<Vec<(Task, TaskState)>, StoreError>;
    async fn add_note(&self, project: &ProjectId, note: &Note) -> Result<(), StoreError>;
    async fn notes(&self, project: &ProjectId) -> Result<Vec<Note>, StoreError>;
}

/// The ports a coordinator runs with.
#[derive(Clone)]
pub struct Deps {
    pub workers: Arc<dyn Workers>,
    pub turns: Arc<dyn Turns>,
    pub store: Arc<dyn Store>,
}

#[derive(Default)]
struct Book {
    projects: BTreeMap<ProjectId, Project>,
    tasks: BTreeMap<ProjectId, Vec<(Task, TaskState)>>,
    notes: BTreeMap<ProjectId, Vec<Note>>,
}

/// An in-memory [`Store`] for tests and for running without a database.
#[derive(Default)]
pub struct MemoryStore {
    book: Mutex<Book>,
}

#[async_trait]
impl Store for MemoryStore {
    async fn save_project(&self, project: &Project) -> Result<(), StoreError> {
        let mut b = self.book.lock().unwrap();
        b.projects.insert(project.id.clone(), project.clone());
        Ok(())
    }

    async fn project(&self, id: &ProjectId) -> Result<Option<Project>, StoreError> {
        Ok(self.book.lock().unwrap().projects.get(id).cloned())
    }

    async fn projects(&self) -> Result<Vec<ProjectId>, StoreError> {
        Ok(self.book.lock().unwrap().projects.keys().cloned().collect())
    }

    async fn save_task(&self, task: &Task, state: &TaskState) -> Result<(), StoreError> {
        let mut b = self.book.lock().unwrap();
        let list = b.tasks.entry(task.project.clone()).or_default();
        match list.iter_mut().find(|(t, _)| t.id == task.id) {
            Some(entry) => *entry = (task.clone(), state.clone()),
            None => list.push((task.clone(), state.clone())),
        }
        Ok(())
    }

    async fn tasks(&self, project: &ProjectId) -> Result<Vec<(Task, TaskState)>, StoreError> {
        let b = self.book.lock().unwrap();
        Ok(b.tasks.get(project).cloned().unwrap_or_default())
    }

    async fn add_note(&self, project: &ProjectId, note: &Note) -> Result<(), StoreError> {
        let mut b = self.book.lock().unwrap();
        b.notes
            .entry(project.clone())
            .or_default()
            .push(note.clone());
        Ok(())
    }

    async fn notes(&self, project: &ProjectId) -> Result<Vec<Note>, StoreError> {
        let b = self.book.lock().unwrap();
        Ok(b.notes.get(project).cloned().unwrap_or_default())
    }
}
