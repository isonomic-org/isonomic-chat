// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The view's requests to its host: each runs in its own task, so a stop
//! never drops a send still on its way, and each leaves once answered. An
//! answer that comes after another load began, success or refusal, is not
//! shown on what that load put up.

use conversation_host::HostError;
use std::collections::HashMap;
use ui::prelude::*;
use ui::{AsyncApp, Task, WeakEntity};

use super::ConversationView;

/// The requests on their way, keyed by when they were asked for.
#[derive(Default)]
pub(super) struct Requests {
    tasks: HashMap<u64, Task<()>>,
    next: u64,
}

impl ConversationView {
    /// Run `request` beside the others still on their way.
    pub(super) fn spawn_request<F>(&mut self, cx: &mut Context<Self>, request: F)
    where
        F: AsyncFnOnce(WeakEntity<Self>, &mut AsyncApp) + 'static,
    {
        let key = self.requests.next;
        self.requests.next += 1;
        let task = cx.spawn(async move |this, cx| {
            request(this.clone(), cx).await;
            let _ = this.update(cx, |this, _| this.requests.tasks.remove(&key));
        });
        self.requests.tasks.insert(key, task);
    }

    /// A refusal of a request asked for during load `loads`, shown only
    /// if no load began since.
    pub(super) fn refused_during(&mut self, loads: u64, error: HostError, cx: &mut Context<Self>) {
        if self.loads == loads {
            self.refused(error, cx);
        }
    }

    /// How many requests to the host are still waiting for an answer.
    pub fn pending_requests(&self) -> usize {
        self.requests.tasks.len()
    }
}
