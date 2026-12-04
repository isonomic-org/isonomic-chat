// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Live status: the view follows the source's changes as they happen, so a
//! worker's state, cell and progress move without a read. A change that
//! lands while a read is on its way is laid over that read's answer, which
//! may predate it.

use super::WorkersView;
use conversation_host::workers::{Worker, WorkerChange, Workspace};
use futures::StreamExt as _;
use ui::prelude::*;

impl WorkersView {
    /// Follow the source's changes, if it reports any.
    pub(super) fn follow(&mut self, cx: &mut Context<Self>) {
        let Some(mut changes) = self.source.changes() else {
            return;
        };
        self.live = true;
        self._changes = Some(cx.spawn(async move |this, cx| {
            while let Some(change) = changes.next().await {
                let applied = this.update(cx, |this, cx| this.apply(change, cx));
                if applied.is_err() {
                    break;
                }
            }
            let _ = this.update(cx, |this, cx| {
                this.live = false;
                cx.notify();
            });
        }));
    }

    /// Whether the view is following the source's changes.
    pub fn is_live(&self) -> bool {
        self.live
    }

    fn apply(&mut self, change: WorkerChange, cx: &mut Context<Self>) {
        match change {
            WorkerChange::Updated { workspace, worker } => {
                self.take_worker(&workspace, *worker, cx)
            }
            WorkerChange::Stale => self.read_again(cx),
        }
    }

    /// Put `worker` in `workspace`, in place of the one with its id or
    /// else first, as the newest. A workspace not read yet calls for a
    /// read, after the one in flight if there is one.
    pub(super) fn take_worker(&mut self, workspace: &str, worker: Worker, cx: &mut Context<Self>) {
        if self.reading {
            self.landed.push((workspace.to_string(), worker.clone()));
        }
        if !lay(&mut self.workspaces, workspace, worker) {
            self.read_again(cx);
        }
        cx.notify();
    }

    /// Read the source again; while a read is on its way, once it lands, so
    /// a burst of changes asks for one read and never drops the one in
    /// flight.
    fn read_again(&mut self, cx: &mut Context<Self>) {
        if self.reading {
            self.again = true;
        } else {
            self.reload(cx);
        }
    }

    /// The changes that landed while the read was on its way, laid over
    /// what it read.
    pub(super) fn lay_landed(&mut self, workspaces: &mut [Workspace]) {
        for (workspace, worker) in std::mem::take(&mut self.landed) {
            lay(workspaces, &workspace, worker);
        }
    }
}

/// Put `worker` in `workspace` of `workspaces`; whether it was there.
fn lay(workspaces: &mut [Workspace], workspace: &str, worker: Worker) -> bool {
    let Some(found) = workspaces.iter_mut().find(|w| w.id == workspace) else {
        return false;
    };
    match found.workers.iter_mut().find(|w| w.id == worker.id) {
        Some(slot) => *slot = worker,
        None => found.workers.insert(0, worker),
    }
    true
}
