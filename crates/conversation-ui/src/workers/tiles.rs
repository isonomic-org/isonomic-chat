// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a worker's tile on Isonomic UI's dashboard says and does: its
//! status, a worker that asks the person something waiting on them, and
//! where each of the dashboard's buttons goes. The dashboard fixes its
//! words and its buttons per state (requests O23), so a queued worker
//! reads as waiting, with the app's word for queued on its line, and Open
//! on a worker that asks is how the person answers.

use super::{WorkersEvent, WorkersView};
use conversation_host::workers::{Worker, WorkerControl, WorkerState};
use ui::extra::multi_agent_dashboard::{FleetAction, FleetAgent, FleetState};
use ui::prelude::*;

use crate::inference::fill;

/// How a worker's tile reads: its state, with a worker at work or queued
/// that asks the person something waiting on them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WorkerStatus {
    /// Waiting for a cell.
    Queued,
    /// At work.
    Running,
    /// Waiting on the person's answer.
    Waiting,
    /// Held where it stood.
    Paused,
    /// Finished.
    Done,
    /// Stopped by a failure.
    Failed,
}

impl WorkerStatus {
    /// A worker's status.
    pub fn of(worker: &Worker) -> Self {
        match worker.state {
            WorkerState::Running | WorkerState::Queued if worker.question.is_some() => {
                Self::Waiting
            }
            WorkerState::Queued => Self::Queued,
            WorkerState::Running => Self::Running,
            WorkerState::Paused => Self::Paused,
            WorkerState::Done => Self::Done,
            WorkerState::Failed => Self::Failed,
        }
    }

    /// The dashboard's state for it. The dashboard has none for queued: a
    /// queued worker waits, as one that asks does.
    pub fn fleet(self) -> FleetState {
        match self {
            Self::Queued | Self::Waiting => FleetState::Waiting,
            Self::Running => FleetState::Working,
            Self::Paused => FleetState::Paused,
            Self::Done => FleetState::Done,
            Self::Failed => FleetState::Failed,
        }
    }

    /// The status one of the dashboard's filters stands for.
    pub(super) fn of_fleet(state: FleetState) -> Self {
        match state {
            FleetState::Waiting => Self::Waiting,
            FleetState::Working => Self::Running,
            FleetState::Paused => Self::Paused,
            FleetState::Done => Self::Done,
            FleetState::Failed => Self::Failed,
        }
    }
}

impl WorkersView {
    /// A worker as the dashboard draws it. Its line says whether it is
    /// queued, its repository, where it runs, what went wrong and what it
    /// asks.
    pub(super) fn tile(&self, worker: &Worker, cx: &ui::App) -> FleetAgent {
        let status = WorkerStatus::of(worker);
        let mut line = Vec::new();
        if status == WorkerStatus::Queued {
            line.push(self.copy.queued.to_string());
        }
        line.push(worker.repository.clone());
        line.push(self.cell_words(&worker.cell).to_string());
        line.extend(worker.error.clone());
        line.extend(
            worker
                .question
                .as_ref()
                .map(|question| fill(&self.copy.asks, "question", question).to_string()),
        );
        let tile = FleetAgent::new(worker.id.clone(), worker.task.clone(), line.join(" · "))
            .state(status.fleet())
            .usage(
                worker.steps,
                worker.spent_cents,
                self.ago(worker.reported_at, cx),
            );
        match worker.progress {
            Some(progress) => tile.progress(progress),
            None => tile,
        }
    }

    /// One of a tile's buttons was pressed. Open on a worker that asks
    /// the person something is how they answer; pause, resume and stop go
    /// to the source, whose refusal is shown.
    pub fn press(&mut self, worker: &str, action: FleetAction, cx: &mut Context<Self>) {
        match action {
            FleetAction::Open => {
                let asks = self
                    .worker(worker)
                    .is_some_and(|w| w.question.is_some() && w.session.is_some());
                if asks {
                    self.answer(worker, cx);
                } else {
                    self.open(worker, cx);
                }
            }
            FleetAction::Pause => self.control(worker, WorkerControl::Pause, cx),
            FleetAction::Resume => self.control(worker, WorkerControl::Resume, cx),
            FleetAction::Stop => self.control(worker, WorkerControl::Stop, cx),
        }
    }

    /// Ask to answer what a worker asks, in its transcript. One with no
    /// transcript says so.
    pub fn answer(&mut self, worker: &str, cx: &mut Context<Self>) {
        match self.worker(worker).and_then(|w| w.session.clone()) {
            Some(session) => cx.emit(WorkersEvent::Answer(session)),
            None => {
                self.show_error(self.copy.no_transcript.clone(), self.reads);
                cx.notify();
            }
        }
    }
}
