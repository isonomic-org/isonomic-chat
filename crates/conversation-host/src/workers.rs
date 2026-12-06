// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Work handed out to workers: the workspaces a coordinator runs, the
//! repositories in each, and the workers it spawned, with where each runs
//! and how far it got. A worker's transcript is a session, opened with the
//! [`ConversationHost`] its source names.
//!
//! A new worker starts from a [`WorkerBrief`]: the task's brief, the
//! repositories it works in, the workers it waits for and where it is
//! placed, as the coordinator takes a task. While it runs, the source reports its state as it changes.
//!
//! A worker can wait on the person: [`Worker::question`] says what it
//! asks, and the person answers in its transcript, on the question card.
//!
//! Each workspace can name its coordinator's thread
//! ([`Workspace::thread`]): a session on the same host as the transcripts,
//! where the person talks to the coordinator and the coordinator reports.

mod answers;

use crate::{ConversationHost, HostError, HostFuture};
use conversation_model::schema::SessionId;
use futures::channel::mpsc;
use futures::stream::LocalBoxStream;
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

/// Where a new worker is placed, as the coordinator places a task: a cell
/// on this machine or one on a remote host. Which remote cell it lands on
/// is the coordinator's choice; the worker's [`Cell`] says which.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Placement {
    /// A cell on this machine.
    Local,
    /// A cell on a remote host.
    Remote,
}

/// A worker to start in a workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerBrief {
    /// The workspace it is started in, by id.
    pub workspace: String,
    /// The repositories it works in, by name, at least one.
    pub repositories: Vec<String>,
    /// The workers of the same workspace it starts after, by id: it waits
    /// until each is done. Empty starts it as soon as a cell is free.
    pub after: Vec<String>,
    /// Where it runs.
    pub placement: Placement,
    /// What it is asked to do, in the person's words.
    pub brief: String,
}

impl WorkerBrief {
    /// The brief's first line, as a worker's task.
    pub fn task_line(&self) -> String {
        self.brief
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or_default()
            .to_string()
    }
}

/// What a source reports as it happens.
#[derive(Clone, Debug, PartialEq)]
pub enum WorkerChange {
    /// A worker of `workspace` is new or changed: its state, cell,
    /// progress or anything else.
    Updated {
        /// Its workspace, by id.
        workspace: String,
        /// The worker as it is now.
        worker: Box<Worker>,
    },
    /// Something else changed: read the workspaces again.
    Stale,
}

/// The changes a source reports, in the order they happened.
pub type WorkerChanges = LocalBoxStream<'static, WorkerChange>;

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
    /// The repository it works in, by name; with several, their names
    /// joined as shown.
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
    /// A question it waits on the person for, in its words. The person
    /// answers it in the worker's transcript; the source then clears it.
    pub question: Option<String>,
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
            question: None,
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

impl WorkerControl {
    /// Every control, in the order a worker's actions show them.
    pub const ALL: [WorkerControl; 3] = [Self::Pause, Self::Resume, Self::Stop];

    /// Whether the control can be asked of a worker in `state`.
    pub fn fits(self, state: WorkerState) -> bool {
        use WorkerState::*;
        match self {
            Self::Pause => matches!(state, Running | Queued),
            Self::Resume => matches!(state, Paused | Failed),
            Self::Stop => matches!(state, Running | Queued | Paused),
        }
    }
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
    /// The coordinator's thread, once it has one: the session where the
    /// person and the coordinator talk about the workspace's work. Unlike
    /// a worker's transcript, the person writes in it.
    pub thread: Option<SessionId>,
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

    /// The controls the source takes for `worker` as it is now, in the
    /// order to offer them. A source that takes none, as by default,
    /// offers none: only what it supports is shown.
    fn controls(&self, worker: &Worker) -> Vec<WorkerControl> {
        let _ = worker;
        Vec::new()
    }

    /// The host that opens workers' transcripts; `None` uses the app's own.
    fn transcripts(&self) -> Option<Rc<dyn ConversationHost>> {
        None
    }

    /// Where new workers can be placed, first the one to offer first. A
    /// source that cannot start workers offers none.
    fn placements(&self) -> Vec<Placement> {
        Vec::new()
    }

    /// Start a worker; the answer is the worker as queued. A source that
    /// cannot refuses.
    fn start(&self, brief: WorkerBrief) -> HostFuture<Worker> {
        let _ = brief;
        Box::pin(async { Err(HostError::new("unsupported", "This cannot be done here.")) })
    }

    /// Changes from now on, as they happen; `None` when the source reports
    /// none, and its workers are read again only when asked.
    fn changes(&self) -> Option<WorkerChanges> {
        None
    }
}

/// An in-memory [`WorkerSource`], for the demo, tests and screenshots. It
/// places workers locally or remotely and reports every change it makes.
#[derive(Clone, Default)]
pub struct MemoryWorkers {
    workspaces: Rc<RefCell<Vec<Workspace>>>,
    transcripts: Option<Rc<dyn ConversationHost>>,
    listeners: Rc<RefCell<Vec<mpsc::UnboundedSender<WorkerChange>>>>,
    started: Rc<RefCell<u32>>,
}

impl MemoryWorkers {
    /// A source holding these workspaces.
    pub fn new(workspaces: Vec<Workspace>) -> Self {
        Self {
            workspaces: Rc::new(RefCell::new(workspaces)),
            ..Self::default()
        }
    }

    /// Tell every listener of `change`; a listener gone is forgotten.
    fn tell(&self, change: WorkerChange) {
        self.listeners
            .borrow_mut()
            .retain(|listener| listener.unbounded_send(change.clone()).is_ok());
    }

    /// Change a worker as its coordinator would, and report it: `change`
    /// gets the worker as it is. Answers whether the worker was found.
    pub fn report(&self, worker: &str, change: impl FnOnce(&mut Worker)) -> bool {
        let found = {
            let mut workspaces = self.workspaces.borrow_mut();
            workspaces
                .iter_mut()
                .find_map(|workspace| {
                    let found = workspace.workers.iter_mut().find(|w| w.id == worker)?;
                    Some((workspace.id.clone(), found))
                })
                .map(|(workspace, found)| {
                    change(found);
                    (workspace, found.clone())
                })
        };
        let Some((workspace, worker)) = found else {
            return false;
        };
        self.tell(WorkerChange::Updated {
            workspace,
            worker: Box::new(worker),
        });
        true
    }

    /// How many are listening for changes.
    pub fn listeners(&self) -> usize {
        self.listeners.borrow().len()
    }

    /// Open transcripts on `host`. An answer given there to a question in
    /// a worker's session clears that worker's question, and is reported,
    /// as a coordinator would once the worker has its answer.
    pub fn with_transcripts(mut self, host: Rc<dyn ConversationHost>) -> Self {
        let answers = answers::Answers::new(host, self.clone());
        self.transcripts = Some(Rc::new(answers));
        self
    }

    /// The worker with `session` has its answer: its question is cleared
    /// and reported. Answers whether a worker was waiting on one.
    pub fn answered_in(&self, session: &SessionId) -> bool {
        let asking = self
            .workspaces
            .borrow()
            .iter()
            .flat_map(|w| w.workers.iter())
            .find(|w| w.session.as_ref() == Some(session) && w.question.is_some())
            .map(|w| w.id.clone());
        asking.is_some_and(|id| self.report(&id, |w| w.question = None))
    }

    /// Replace what the next read answers, and say the workspaces changed.
    pub fn set(&self, workspaces: Vec<Workspace>) {
        *self.workspaces.borrow_mut() = workspaces;
        self.tell(WorkerChange::Stale);
    }

    /// Start a worker at once, as [`WorkerSource::start`] would.
    pub fn start_now(&self, brief: WorkerBrief) -> Result<Worker, HostError> {
        let task = brief.task_line();
        if task.is_empty() {
            return Err(HostError::new("missing", "A brief is required."));
        }
        let worker = {
            let mut workspaces = self.workspaces.borrow_mut();
            let Some(workspace) = workspaces.iter_mut().find(|w| w.id == brief.workspace) else {
                return Err(HostError::new("not_found", "No such workspace."));
            };
            if brief.repositories.is_empty() {
                return Err(HostError::new("missing", "A repository is required."));
            }
            if !brief
                .repositories
                .iter()
                .all(|name| workspace.repositories.iter().any(|r| &r.name == name))
            {
                return Err(HostError::new(
                    "not_found",
                    "That repository is not in this workspace.",
                ));
            }
            if !brief
                .after
                .iter()
                .all(|id| workspace.workers.iter().any(|w| &w.id == id))
            {
                return Err(HostError::new(
                    "not_found",
                    "A worker to start after is not in this workspace.",
                ));
            }
            let mut started = self.started.borrow_mut();
            *started += 1;
            let cell = match brief.placement {
                Placement::Local => Cell::Local,
                Placement::Remote => Cell::Remote(format!("remote-{}", *started)),
            };
            let worker = Worker {
                cell,
                ..Worker::new(
                    format!("started-{}", *started),
                    task,
                    brief.repositories.join(", "),
                )
            };
            workspace.workers.insert(0, worker.clone());
            worker
        };
        self.tell(WorkerChange::Updated {
            workspace: brief.workspace,
            worker: Box::new(worker.clone()),
        });
        Ok(worker)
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
            Some(worker) if !control.fits(worker.state) => {
                Err(HostError::new("refused", "Not in that state."))
            }
            Some(worker) => {
                match control {
                    WorkerControl::Pause => worker.state = WorkerState::Paused,
                    WorkerControl::Resume => {
                        worker.state = WorkerState::Queued;
                        worker.error = None;
                    }
                    WorkerControl::Stop => {
                        worker.state = WorkerState::Failed;
                        worker.error = Some("Stopped.".into());
                    }
                }
                Ok(())
            }
        };
        drop(workspaces);
        if answer.is_ok() {
            self.report(worker, |_| {});
        }
        Box::pin(async move { answer })
    }

    fn controls(&self, worker: &Worker) -> Vec<WorkerControl> {
        WorkerControl::ALL
            .into_iter()
            .filter(|control| control.fits(worker.state))
            .collect()
    }

    fn transcripts(&self) -> Option<Rc<dyn ConversationHost>> {
        self.transcripts.clone()
    }

    fn placements(&self) -> Vec<Placement> {
        vec![Placement::Local, Placement::Remote]
    }

    fn start(&self, brief: WorkerBrief) -> HostFuture<Worker> {
        let started = self.start_now(brief);
        Box::pin(async move { started })
    }

    fn changes(&self) -> Option<WorkerChanges> {
        let (send, receive) = mpsc::unbounded();
        self.listeners.borrow_mut().push(send);
        Some(Box::pin(receive))
    }
}
