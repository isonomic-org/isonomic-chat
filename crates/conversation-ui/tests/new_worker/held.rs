// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A worker source for the tests whose answers wait until released.

use super::workspaces;
use conversation_host::workers::{
    Placement, Worker, WorkerBrief, WorkerChange, WorkerChanges, Workspace,
};
use conversation_host::{HostError, HostFuture, MemoryWorkers, WorkerSource};
use futures::StreamExt as _;
use futures::channel::{mpsc, oneshot};
use std::cell::{Cell as Flag, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

/// A memory source whose starts (and, while set, reads) wait until
/// released, offering the placements it is made with.
#[derive(Clone)]
pub(crate) struct Held {
    pub(crate) memory: MemoryWorkers,
    placements: Vec<Placement>,
    pub(crate) gates: Rc<RefCell<Vec<oneshot::Sender<()>>>>,
    pub(crate) refuse: Rc<Flag<bool>>,
    pub(crate) hold_reads: Rc<Flag<bool>>,
    /// While set, held reads fail once released.
    pub(crate) fail_reads: Rc<Flag<bool>>,
    /// What held reads answer, in turn: the source as it was.
    pub(crate) answers: Rc<RefCell<VecDeque<Vec<Workspace>>>>,
    /// How many reads were asked for.
    pub(crate) reads: Rc<Flag<usize>>,
    /// While set, the source reports no changes.
    pub(crate) silent: Rc<Flag<bool>>,
    told: Rc<RefCell<Vec<mpsc::UnboundedSender<WorkerChange>>>>,
}

impl Held {
    pub(crate) fn new(placements: Vec<Placement>) -> Self {
        Self {
            memory: MemoryWorkers::new(workspaces()),
            placements,
            gates: Rc::default(),
            refuse: Rc::default(),
            hold_reads: Rc::default(),
            fail_reads: Rc::default(),
            answers: Rc::default(),
            reads: Rc::default(),
            silent: Rc::default(),
            told: Rc::default(),
        }
    }

    fn gate(&self) -> oneshot::Receiver<()> {
        let (send, receive) = oneshot::channel();
        self.gates.borrow_mut().push(send);
        receive
    }

    /// Let every waiting answer through.
    pub(crate) fn release(&self) {
        for gate in self.gates.borrow_mut().drain(..) {
            let _ = gate.send(());
        }
    }

    /// Let the answer asked for `index`-th of those waiting through.
    pub(crate) fn release_at(&self, index: usize) {
        let gate = self.gates.borrow_mut().remove(index);
        let _ = gate.send(());
    }

    /// Report a change the memory source does not make itself.
    pub(crate) fn tell(&self, change: WorkerChange) {
        for listener in self.told.borrow().iter() {
            let _ = listener.unbounded_send(change.clone());
        }
    }
}

impl WorkerSource for Held {
    fn workspaces(&self) -> HostFuture<Vec<Workspace>> {
        self.reads.set(self.reads.get() + 1);
        if !self.hold_reads.get() {
            return self.memory.workspaces();
        }
        let gate = self.gate();
        let answers = self.answers.clone();
        let fail = self.fail_reads.get();
        Box::pin(async move {
            let _ = gate.await;
            if fail {
                return Err(HostError::new("unavailable", "The coordinator is away."));
            }
            Ok(answers.borrow_mut().pop_front().unwrap_or_default())
        })
    }

    fn placements(&self) -> Vec<Placement> {
        self.placements.clone()
    }

    fn start(&self, brief: WorkerBrief) -> HostFuture<Worker> {
        let gate = self.gate();
        let answer = if self.refuse.get() {
            Err(HostError::new("refused", "No cell is free."))
        } else {
            self.memory.start_now(brief)
        };
        Box::pin(async move {
            let _ = gate.await;
            answer
        })
    }

    fn changes(&self) -> Option<WorkerChanges> {
        if self.silent.get() {
            return None;
        }
        let (send, receive) = mpsc::unbounded();
        self.told.borrow_mut().push(send);
        let memory = self.memory.changes()?;
        Some(futures::stream::select(memory, receive).boxed_local())
    }
}
