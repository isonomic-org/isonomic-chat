// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Work handed out to workers: the workspaces a coordinator runs, the
//! repositories in each, and the workers it spawned, with where each runs
//! and how far it got. A worker's transcript is a session, opened with the
//! [`ConversationHost`] its source names.

use crate::{ConversationHost, HostError, HostFuture};
use conversation_model::schema::SessionId;
use std::cell::RefCell;
use std::rc::Rc;

/// How far a worker got.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WorkerState {
    /// Waiting for a cell.
    Queued,
    /// At work.
    Running,
    /// Held by the person where it stood; resumes on request.
    Paused,
    /// Finished.
    Done,
    /// Stopped by a failure.
    Failed,
}

/// Where a worker runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cell {
    /// On this machine.
    Local,
    /// On a remote cell, by its name.
    Remote(String),
}

/// One repository in a workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repository {
    /// Its name, as shown.
    pub name: String,
    /// The branch work lands on, if one is set.
    pub branch: Option<String>,
}

/// One spawned worker.
#[derive(Clone, Debug, PartialEq)]
pub struct Worker {
    /// A stable id.
    pub id: String,
    /// What it was asked to do, in a line.
    pub task: String,
    /// The repository it works in, by name.
    pub repository: String,
    /// How far it got.
    pub state: WorkerState,
    /// Where it runs.
    pub cell: Cell,
    /// Its transcript, once it has one.
    pub session: Option<SessionId>,
    /// With `Failed`: plain words about what went wrong, to show as given.
    pub error: Option<String>,
    /// How far along, from 0 to 1, if known.
    pub progress: Option<f32>,
    /// Steps taken so far.
    pub steps: u32,
    /// What it has spent, in cents.
    pub spent_cents: u32,
    /// When it last reported, in milliseconds since the epoch.
    pub reported_at: Option<u64>,
}

impl Worker {
    /// A queued worker on this machine, with nothing done yet.
    pub fn new(
        id: impl Into<String>,
        task: impl Into<String>,
        repository: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            task: task.into(),
            repository: repository.into(),
            state: WorkerState::Queued,
            cell: Cell::Local,
            session: None,
            error: None,
            progress: None,
            steps: 0,
            spent_cents: 0,
            reported_at: None,
        }
    }
}

/// What the person can ask of a worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkerControl {
    /// Hold a running or queued worker where it stands.
    Pause,
    /// Queue a paused or failed worker again.
    Resume,
    /// End a running, queued or paused worker's run; it shows as failed.
    Stop,
}

/// One workspace: its repositories and the workers spawned in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Workspace {
    /// A stable id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its repositories.
    pub repositories: Vec<Repository>,
    /// Its workers, newest first.
    pub workers: Vec<Worker>,
}

impl Workspace {
    /// How many of its workers are in `state`.
    pub fn count(&self, state: WorkerState) -> usize {
        self.workers.iter().filter(|w| w.state == state).count()
    }
}

/// Where the kit reads workspaces and workers. A real source maps these
/// onto the coordinator's interface; [`MemoryWorkers`] keeps them in memory.
pub trait WorkerSource {
    /// Every workspace, with its repositories and workers.
    fn workspaces(&self) -> HostFuture<Vec<Workspace>>;

    /// Pause, resume or stop a worker. A source that cannot refuses.
    fn control(&self, worker: &str, control: WorkerControl) -> HostFuture<()> {
        let _ = (worker, control);
        Box::pin(async { Err(HostError::new("unsupported", "This cannot be done here.")) })
    }

    /// The host that opens workers' transcripts; `None` uses the app's own.
    fn transcripts(&self) -> Option<Rc<dyn ConversationHost>> {
        None
    }
}

/// An in-memory [`WorkerSource`], for the demo, tests and screenshots.
#[derive(Clone, Default)]
pub struct MemoryWorkers {
    workspaces: Rc<RefCell<Vec<Workspace>>>,
    transcripts: Option<Rc<dyn ConversationHost>>,
}

impl MemoryWorkers {
    /// A source holding these workspaces.
    pub fn new(workspaces: Vec<Workspace>) -> Self {
        Self {
            workspaces: Rc::new(RefCell::new(workspaces)),
            transcripts: None,
        }
    }

    /// Open transcripts on `host`.
    pub fn with_transcripts(mut self, host: Rc<dyn ConversationHost>) -> Self {
        self.transcripts = Some(host);
        self
    }

    /// Replace what the next read answers.
    pub fn set(&self, workspaces: Vec<Workspace>) {
        *self.workspaces.borrow_mut() = workspaces;
    }
}

impl WorkerSource for MemoryWorkers {
    fn workspaces(&self) -> HostFuture<Vec<Workspace>> {
        let workspaces = self.workspaces.borrow().clone();
        Box::pin(async move { Ok(workspaces) })
    }

    fn control(&self, worker: &str, control: WorkerControl) -> HostFuture<()> {
        let mut workspaces = self.workspaces.borrow_mut();
        let found = workspaces
            .iter_mut()
            .flat_map(|w| w.workers.iter_mut())
            .find(|w| w.id == worker);
        let answer = match found {
            None => Err(HostError::new("not_found", "No such worker.")),
            Some(worker) => match (control, worker.state) {
                (WorkerControl::Pause, WorkerState::Running | WorkerState::Queued) => {
                    worker.state = WorkerState::Paused;
                    Ok(())
                }
                (WorkerControl::Resume, WorkerState::Paused | WorkerState::Failed) => {
                    worker.state = WorkerState::Queued;
                    worker.error = None;
                    Ok(())
                }
                (
                    WorkerControl::Stop,
                    WorkerState::Running | WorkerState::Queued | WorkerState::Paused,
                ) => {
                    worker.state = WorkerState::Failed;
                    worker.error = Some("Stopped.".into());
                    Ok(())
                }
                _ => Err(HostError::new("refused", "Not in that state.")),
            },
        };
        Box::pin(async move { answer })
    }

    fn transcripts(&self) -> Option<Rc<dyn ConversationHost>> {
        self.transcripts.clone()
    }
}
