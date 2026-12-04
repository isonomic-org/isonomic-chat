// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The runtime seam: the engine holds [`Coordinators`] and [`Coordinator`]
//! handles; the actor runtime behind them stays private to this crate.
//!
//! Resume rule: when a project opens, every task its store shows as
//! starting, running or waiting lost its worker with the engine, so it is
//! queued again and starts over in a new cell (persistent volumes keep the
//! worker's checkout). The coordinator is woken with [`crate::Wake::Resumed`]
//! naming those tasks. Done and failed tasks are never run again.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use autoagents_core::actor::Topic;
use autoagents_core::ractor::{Actor, ActorRef};
use autoagents_core::runtime::{SingleThreadedRuntime, TypedRuntime};

use crate::actor::{CoordinatorActor, CoordinatorArgs, CoordinatorMsg, Reply};
use crate::ports::{Deps, Note, Project, StoreError};
use crate::{ProjectId, Task, TaskState};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CoordinatorError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("no project {0:?}")]
    UnknownProject(ProjectId),
    #[error("the actor runtime failed: {0}")]
    Runtime(String),
    /// The coordinator stopped (closed, or its store failed).
    #[error("the coordinator is not running")]
    Closed,
}

/// Every open coordinator in this engine.
pub struct Coordinators {
    deps: Deps,
    runtime: Arc<SingleThreadedRuntime>,
    open: Mutex<BTreeMap<ProjectId, Coordinator>>,
    generation: AtomicU64,
}

impl Coordinators {
    pub fn new(deps: Deps) -> Self {
        Self {
            deps,
            runtime: SingleThreadedRuntime::new(None),
            open: Mutex::new(BTreeMap::new()),
            generation: AtomicU64::new(0),
        }
    }

    /// Open (or create) a project's coordinator, resuming from the store.
    pub async fn open(&self, project: Project) -> Result<Coordinator, CoordinatorError> {
        if let Some(c) = self.open.lock().unwrap().get(&project.id) {
            return Ok(c.clone());
        }
        let store = &self.deps.store;
        store.save_project(&project).await?;
        let mut tasks = store.tasks(&project.id).await?;
        let mut requeued = Vec::new();
        for (task, state) in &mut tasks {
            if state.is_active() {
                *state = TaskState::Queued;
                store.save_task(task, state).await?;
                requeued.push(task.id.clone());
            }
        }
        // A fresh topic per opening: the runtime cannot unsubscribe, so a
        // closed coordinator's subscription must never be reused.
        let n = self.generation.fetch_add(1, Ordering::Relaxed);
        let reports =
            Topic::<CoordinatorMsg>::new(format!("coordinator/{}/reports/{n}", project.id.0));
        let id = project.id.clone();
        let args = CoordinatorArgs {
            project,
            tasks,
            requeued,
            deps: self.deps.clone(),
            runtime: Arc::clone(&self.runtime),
            reports: reports.clone(),
        };
        let (actor, _) = Actor::spawn(None, CoordinatorActor, args)
            .await
            .map_err(|e| CoordinatorError::Runtime(e.to_string()))?;
        self.runtime
            .subscribe(&reports, actor.clone())
            .await
            .map_err(|e| CoordinatorError::Runtime(e.to_string()))?;
        let c = Coordinator {
            project: id.clone(),
            actor,
        };
        c.cast(CoordinatorMsg::Kick)?;
        self.open.lock().unwrap().insert(id, c.clone());
        Ok(c)
    }

    /// Reopen every project the store knows, after an engine restart.
    pub async fn resume_all(&self) -> Result<Vec<Coordinator>, CoordinatorError> {
        let mut out = Vec::new();
        for id in self.deps.store.projects().await? {
            let project = self
                .deps
                .store
                .project(&id)
                .await?
                .ok_or(CoordinatorError::UnknownProject(id))?;
            out.push(self.open(project).await?);
        }
        Ok(out)
    }

    pub fn get(&self, id: &ProjectId) -> Option<Coordinator> {
        self.open.lock().unwrap().get(id).cloned()
    }

    /// Stop a coordinator and its workers. Its state stays in the store.
    pub async fn close(&self, id: &ProjectId) {
        let c = self.open.lock().unwrap().remove(id);
        if let Some(c) = c {
            let _ = c.actor.stop_and_wait(None, None).await;
        }
    }

    /// Stop every coordinator, as the engine does on quit.
    pub async fn shutdown(&self) {
        let ids: Vec<ProjectId> = self.open.lock().unwrap().keys().cloned().collect();
        for id in ids {
            self.close(&id).await;
        }
    }
}

/// One project's coordinator. The engine maps the coordinator preset's tool
/// calls onto these methods.
#[derive(Clone)]
pub struct Coordinator {
    project: ProjectId,
    actor: ActorRef<CoordinatorMsg>,
}

impl Coordinator {
    pub fn project(&self) -> &ProjectId {
        &self.project
    }

    fn cast(&self, msg: CoordinatorMsg) -> Result<(), CoordinatorError> {
        self.actor.cast(msg).map_err(|_| CoordinatorError::Closed)
    }

    /// Queue a task (`spawn_worker`). It starts once its dependencies are
    /// done and a worker slot is free. A repeated id is ignored.
    pub fn add_task(&self, task: Task) -> Result<(), CoordinatorError> {
        self.cast(CoordinatorMsg::AddTask(task))
    }

    /// Message one running worker, or all of them when `to` is `None`
    /// (`message_worker`).
    pub fn message(&self, to: Option<&str>, text: &str) -> Result<(), CoordinatorError> {
        self.cast(CoordinatorMsg::Message {
            to: to.map(str::to_owned),
            text: text.to_owned(),
        })
    }

    /// Keep a note in the project's memory.
    pub fn remember(&self, text: &str) -> Result<(), CoordinatorError> {
        self.cast(CoordinatorMsg::Remember(Note {
            text: text.to_owned(),
        }))
    }

    /// Every task and its state, in the order they were added
    /// (`worker_status`).
    pub async fn status(&self) -> Result<Vec<(Task, TaskState)>, CoordinatorError> {
        let (reply, rx) = Reply::new();
        self.cast(CoordinatorMsg::Status(reply))?;
        rx.await.map_err(|_| CoordinatorError::Closed)
    }
}
