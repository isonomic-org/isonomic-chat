// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a worker's tile says and offers: its status, in the app's words,
//! and the actions the source supports for it as it is now, with Answer
//! for a worker that asks the person something.

use super::{WorkersEvent, WorkersView};
use conversation_host::workers::{Worker, WorkerControl, WorkerState};
use ui::SharedString;
use ui::extra::common::Tone;
use ui::prelude::*;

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
    /// Every status, in the order the filter counts them.
    pub const ALL: [WorkerStatus; 6] = [
        Self::Running,
        Self::Waiting,
        Self::Queued,
        Self::Paused,
        Self::Failed,
        Self::Done,
    ];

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

    pub(super) fn tone(self) -> Tone {
        match self {
            Self::Running => Tone::Info,
            Self::Waiting => Tone::Warning,
            Self::Queued | Self::Paused => Tone::Neutral,
            Self::Done => Tone::Success,
            Self::Failed => Tone::Danger,
        }
    }
}

/// Something a tile offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkerAction {
    /// Answer what the worker asks, in its transcript.
    Answer,
    /// Show its transcript.
    Open,
    /// One of the source's controls.
    Control(WorkerControl),
}

impl WorkersView {
    /// A status in the app's words.
    pub fn status_words(&self, status: WorkerStatus) -> SharedString {
        let copy = &self.copy;
        match status {
            WorkerStatus::Queued => copy.queued.clone(),
            WorkerStatus::Running => copy.running.clone(),
            WorkerStatus::Waiting => copy.waiting.clone(),
            WorkerStatus::Paused => copy.paused.clone(),
            WorkerStatus::Done => copy.done.clone(),
            WorkerStatus::Failed => copy.failed.clone(),
        }
    }

    /// An action in the app's words.
    pub fn action_words(&self, action: WorkerAction) -> SharedString {
        let copy = &self.copy;
        match action {
            WorkerAction::Answer => copy.answer.clone(),
            WorkerAction::Open => copy.open.clone(),
            WorkerAction::Control(WorkerControl::Pause) => copy.pause.clone(),
            WorkerAction::Control(WorkerControl::Resume) => copy.resume.clone(),
            WorkerAction::Control(WorkerControl::Stop) => copy.stop.clone(),
        }
    }

    /// What a worker's tile offers, first the one to press first: Answer
    /// for a worker asking something, else Open once it has a transcript,
    /// then the controls the source takes for it now. A source that takes
    /// none offers none.
    pub fn actions(&self, worker: &Worker) -> Vec<WorkerAction> {
        let look = match (&worker.session, &worker.question) {
            (Some(_), Some(_)) => Some(WorkerAction::Answer),
            (Some(_), None) => Some(WorkerAction::Open),
            (None, _) => None,
        };
        look.into_iter()
            .chain(
                self.source
                    .controls(worker)
                    .into_iter()
                    .map(WorkerAction::Control),
            )
            .collect()
    }

    /// Do what a tile offers. An action the tile does not offer now, as
    /// the worker changed since it was drawn, does nothing.
    pub fn act(&mut self, worker: &str, action: WorkerAction, cx: &mut Context<Self>) {
        let Some(found) = self.worker(worker) else {
            return;
        };
        if !self.actions(found).contains(&action) {
            return;
        }
        match action {
            WorkerAction::Answer => self.answer(worker, cx),
            WorkerAction::Open => self.open(worker, cx),
            WorkerAction::Control(control) => self.control(worker, control, cx),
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
