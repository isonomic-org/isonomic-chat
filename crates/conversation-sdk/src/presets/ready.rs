// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What waits for the app's presets before it asks the engine anything.

use super::KeptPresets;
use conversation_host::HostError;
use conversation_model::schema::SessionId;
use futures::FutureExt as _;
use futures::channel::oneshot;
use futures::future::{LocalBoxFuture, Shared};
use isonomic_client::Agents;
use std::cell::RefCell;
use std::rc::Rc;

/// The agents interface, once the engine has the app's presets.
#[derive(Clone)]
pub(crate) struct Ready {
    agents: Agents,
    pub(crate) presets: Option<KeptPresets>,
    /// The messages that wait for the presets, by session.
    waiting: Rc<RefCell<Vec<(SessionId, Waited)>>>,
}

/// Ends when a message no longer waits: its sender is dropped.
type Waited = Shared<oneshot::Receiver<()>>;

impl Ready {
    pub(crate) fn new(agents: Agents) -> Self {
        Self {
            agents,
            presets: None,
            waiting: Rc::default(),
        }
    }

    /// At once, for what needs no preset.
    pub(crate) fn now(&self) -> Agents {
        self.agents.clone()
    }

    pub(crate) fn get(&self) -> LocalBoxFuture<'static, Result<Agents, HostError>> {
        let (agents, presets) = (self.agents.clone(), self.presets.clone());
        async move {
            if let Some(presets) = presets {
                presets.ready().await?;
            }
            Ok(agents)
        }
        .boxed_local()
    }

    /// For what starts a reply in `session`: a stop asked for from now on
    /// goes out after it.
    pub(crate) fn before_stop(
        &self,
        session: &SessionId,
    ) -> LocalBoxFuture<'static, Result<Agents, HostError>> {
        let (waits, waited) = oneshot::channel();
        let mut waiting = self.waiting.borrow_mut();
        waiting.retain(|(_, waited)| waited.clone().now_or_never().is_none());
        waiting.push((session.clone(), waited.shared()));
        let ready = self.get();
        async move {
            let agents = ready.await;
            // The caller asks the engine in this same poll, before a stop
            // that this wakes can run.
            drop(waits);
            agents
        }
        .boxed_local()
    }

    /// For a stop in `session`: behind the messages there that still wait,
    /// and otherwise at once.
    pub(crate) fn stop(&self, session: &SessionId) -> LocalBoxFuture<'static, Agents> {
        let waiting = self.waiting.borrow();
        let ahead = waiting.iter().filter(|(of, _)| of == session);
        let ahead: Vec<_> = ahead.map(|(_, waited)| waited.clone()).collect();
        let agents = self.agents.clone();
        async move {
            futures::future::join_all(ahead).await;
            agents
        }
        .boxed_local()
    }
}
