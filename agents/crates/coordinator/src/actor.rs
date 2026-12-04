// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The actors behind [`crate::Coordinators`]: one coordinator per project
//! and one child worker actor per running task. Nothing here leaves the
//! crate, so the actor runtime can be swapped without touching the engine.
//!
//! Workers report over the project's report topic; the coordinator, which
//! holds its children's addresses, delegates to them directly. The
//! runtime's topics have no unsubscribe, so only the long-lived
//! coordinator subscribes to one.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use autoagents_core::actor::{ActorMessage, CloneableMessage, Topic};
use autoagents_core::ractor::{Actor, ActorId, ActorProcessingErr, ActorRef, SupervisionEvent};
use autoagents_core::runtime::{SingleThreadedRuntime, TypedRuntime};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

use crate::ports::{Deps, Note, Project, Wake};
use crate::{Task, TaskState, cascade_failures, ready};

/// A one-shot answer that can ride in a cloneable message.
pub(crate) struct Reply<T>(Arc<Mutex<Option<oneshot::Sender<T>>>>);

impl<T> Clone for Reply<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> Reply<T> {
    pub(crate) fn new() -> (Self, oneshot::Receiver<T>) {
        let (tx, rx) = oneshot::channel();
        (Self(Arc::new(Mutex::new(Some(tx)))), rx)
    }

    fn send(&self, value: T) {
        if let Some(tx) = self.0.lock().unwrap().take() {
            let _ = tx.send(value);
        }
    }
}

#[derive(Clone)]
pub(crate) enum CoordinatorMsg {
    AddTask(Task),
    Report {
        task: String,
        state: TaskState,
    },
    Message {
        to: Option<String>,
        text: String,
    },
    Remember(Note),
    Status(Reply<Vec<(Task, TaskState)>>),
    /// Start whatever is ready.
    Kick,
}

impl ActorMessage for CoordinatorMsg {}
impl CloneableMessage for CoordinatorMsg {}

pub(crate) type Reports = Topic<CoordinatorMsg>;

pub(crate) struct CoordinatorArgs {
    pub project: Project,
    pub tasks: Vec<(Task, TaskState)>,
    pub requeued: Vec<String>,
    pub deps: Deps,
    pub runtime: Arc<SingleThreadedRuntime>,
    pub reports: Reports,
}

pub(crate) struct CoordinatorState {
    project: Project,
    tasks: Vec<(Task, TaskState)>,
    workers: BTreeMap<String, ActorRef<WorkerMsg>>,
    by_actor: HashMap<ActorId, String>,
    deps: Deps,
    runtime: Arc<SingleThreadedRuntime>,
    reports: Reports,
    /// Wakes go through one queue so a project's turns never overlap.
    turns: mpsc::UnboundedSender<Wake>,
    turn_loop: JoinHandle<()>,
    /// `AllSettled` was sent and nothing was added since.
    announced: bool,
}

pub(crate) struct CoordinatorActor;

#[async_trait]
impl Actor for CoordinatorActor {
    type Msg = CoordinatorMsg;
    type State = CoordinatorState;
    type Arguments = CoordinatorArgs;

    async fn pre_start(
        &self,
        _myself: ActorRef<CoordinatorMsg>,
        args: CoordinatorArgs,
    ) -> Result<CoordinatorState, ActorProcessingErr> {
        let quiet = !args.tasks.is_empty() && args.tasks.iter().all(|(_, s)| s.is_settled());
        let (tx, mut rx) = mpsc::unbounded_channel::<Wake>();
        let turns = Arc::clone(&args.deps.turns);
        let id = args.project.id.clone();
        let turn_loop = tokio::spawn(async move {
            while let Some(why) = rx.recv().await {
                turns.wake(&id, why).await;
            }
        });
        if !args.requeued.is_empty() {
            let _ = tx.send(Wake::Resumed {
                requeued: args.requeued,
            });
        }
        Ok(CoordinatorState {
            project: args.project,
            tasks: args.tasks,
            workers: BTreeMap::new(),
            by_actor: HashMap::new(),
            deps: args.deps,
            runtime: args.runtime,
            reports: args.reports,
            turns: tx,
            turn_loop,
            announced: quiet,
        })
    }

    async fn post_stop(
        &self,
        myself: ActorRef<CoordinatorMsg>,
        state: &mut CoordinatorState,
    ) -> Result<(), ActorProcessingErr> {
        myself.stop_children(None);
        state.turn_loop.abort();
        Ok(())
    }

    async fn handle(
        &self,
        myself: ActorRef<CoordinatorMsg>,
        msg: CoordinatorMsg,
        s: &mut CoordinatorState,
    ) -> Result<(), ActorProcessingErr> {
        match msg {
            CoordinatorMsg::AddTask(mut task) => {
                if s.tasks.iter().all(|(t, _)| t.id != task.id) {
                    task.project = s.project.id.clone();
                    s.deps.store.save_task(&task, &TaskState::Queued).await?;
                    s.tasks.push((task, TaskState::Queued));
                    s.announced = false;
                }
            }
            CoordinatorMsg::Report { task, state } => {
                s.settle(&task, state).await?;
            }
            CoordinatorMsg::Message { to, text } => {
                for (id, worker) in &s.workers {
                    if to.as_deref().is_none_or(|t| t == id) {
                        let _ = worker.cast(WorkerMsg::Note(text.clone()));
                    }
                }
            }
            CoordinatorMsg::Remember(note) => {
                s.deps.store.add_note(&s.project.id, &note).await?;
            }
            CoordinatorMsg::Status(reply) => reply.send(s.tasks.clone()),
            CoordinatorMsg::Kick => {}
        }
        s.schedule(&myself).await
    }

    async fn handle_supervisor_evt(
        &self,
        myself: ActorRef<CoordinatorMsg>,
        event: SupervisionEvent,
        s: &mut CoordinatorState,
    ) -> Result<(), ActorProcessingErr> {
        match event {
            SupervisionEvent::ActorTerminated(who, _, _) => {
                s.by_actor.remove(&who.get_id());
            }
            SupervisionEvent::ActorFailed(who, err) => {
                if let Some(task) = s.by_actor.remove(&who.get_id()) {
                    let reason = format!("worker crashed: {err}");
                    s.settle(&task, TaskState::Failed { reason }).await?;
                    s.schedule(&myself).await?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

impl CoordinatorState {
    async fn save(&self, i: usize) -> Result<(), ActorProcessingErr> {
        let (task, state) = &self.tasks[i];
        Ok(self.deps.store.save_task(task, state).await?)
    }

    /// Apply a worker's report. Settled tasks stay settled; a late
    /// "running" never overwrites a result.
    async fn settle(&mut self, id: &str, state: TaskState) -> Result<(), ActorProcessingErr> {
        let Some(i) = self.tasks.iter().position(|(t, _)| t.id == id) else {
            return Ok(());
        };
        if self.tasks[i].1.is_settled() {
            return Ok(());
        }
        self.tasks[i].1 = state.clone();
        self.save(i).await?;
        if state.is_settled() {
            self.workers.remove(id);
            let _ = self.turns.send(Wake::Settled {
                task: id.to_owned(),
                state,
            });
        }
        Ok(())
    }

    async fn schedule(
        &mut self,
        myself: &ActorRef<CoordinatorMsg>,
    ) -> Result<(), ActorProcessingErr> {
        for id in cascade_failures(&mut self.tasks) {
            let i = self.tasks.iter().position(|(t, _)| t.id == id).unwrap();
            self.save(i).await?;
            let state = self.tasks[i].1.clone();
            let _ = self.turns.send(Wake::Settled { task: id, state });
        }
        let active = self.tasks.iter().filter(|(_, s)| s.is_active()).count();
        let free = self.project.limits.max_workers.saturating_sub(active);
        let starting: Vec<Task> = ready(&self.tasks).into_iter().take(free).cloned().collect();
        let mut settled_now = false;
        for task in starting {
            let i = self
                .tasks
                .iter()
                .position(|(t, _)| t.id == task.id)
                .unwrap();
            self.tasks[i].1 = TaskState::Starting;
            self.save(i).await?;
            let args = WorkerArgs {
                task: task.clone(),
                deps: self.deps.clone(),
                runtime: Arc::clone(&self.runtime),
                reports: self.reports.clone(),
            };
            match Actor::spawn_linked(None, WorkerActor, args, myself.get_cell()).await {
                Ok((worker, _)) => {
                    self.by_actor.insert(worker.get_id(), task.id.clone());
                    self.workers.insert(task.id, worker);
                }
                Err(e) => {
                    let reason = format!("could not start the worker: {e}");
                    self.settle(&task.id, TaskState::Failed { reason }).await?;
                    settled_now = true;
                }
            }
        }
        if settled_now {
            return Box::pin(self.schedule(myself)).await;
        }
        let all_settled = !self.tasks.is_empty() && self.tasks.iter().all(|(_, s)| s.is_settled());
        // Once per quiet period: the next task added re-arms it.
        if all_settled && !self.announced {
            self.announced = true;
            let _ = self.turns.send(Wake::AllSettled);
        }
        Ok(())
    }
}

#[derive(Clone)]
pub(crate) enum WorkerMsg {
    Note(String),
    Exit,
}

pub(crate) struct WorkerArgs {
    task: Task,
    deps: Deps,
    runtime: Arc<SingleThreadedRuntime>,
    reports: Reports,
}

pub(crate) struct WorkerState {
    task: String,
    deps: Deps,
    run: JoinHandle<()>,
}

/// One running task. Its run (start, then wait) happens off the mailbox so
/// messages still reach the worker while it works.
pub(crate) struct WorkerActor;

#[async_trait]
impl Actor for WorkerActor {
    type Msg = WorkerMsg;
    type State = WorkerState;
    type Arguments = WorkerArgs;

    async fn pre_start(
        &self,
        myself: ActorRef<WorkerMsg>,
        args: WorkerArgs,
    ) -> Result<WorkerState, ActorProcessingErr> {
        let WorkerArgs {
            task,
            deps,
            runtime,
            reports,
        } = args;
        let workers = Arc::clone(&deps.workers);
        let id = task.id.clone();
        let run = tokio::spawn(async move {
            let report = |state| CoordinatorMsg::Report {
                task: task.id.clone(),
                state,
            };
            let end = match workers.start(&task).await {
                Ok(cell) => {
                    let running = TaskState::Running { cell: cell.0 };
                    let _ = runtime.publish(&reports, report(running)).await;
                    workers.finished(&task).await.into()
                }
                Err(reason) => TaskState::Failed { reason },
            };
            let _ = runtime.publish(&reports, report(end)).await;
            let _ = myself.cast(WorkerMsg::Exit);
        });
        Ok(WorkerState {
            task: id,
            deps,
            run,
        })
    }

    async fn post_stop(
        &self,
        _myself: ActorRef<WorkerMsg>,
        state: &mut WorkerState,
    ) -> Result<(), ActorProcessingErr> {
        state.run.abort();
        Ok(())
    }

    async fn handle(
        &self,
        myself: ActorRef<WorkerMsg>,
        msg: WorkerMsg,
        state: &mut WorkerState,
    ) -> Result<(), ActorProcessingErr> {
        match msg {
            // A message to a worker that cannot take it is dropped; the
            // coordinator sees the worker's state through status instead.
            WorkerMsg::Note(text) => {
                let _ = state.deps.workers.message(&state.task, &text).await;
            }
            WorkerMsg::Exit => myself.stop(None),
        }
        Ok(())
    }
}
