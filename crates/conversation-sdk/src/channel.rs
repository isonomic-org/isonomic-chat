// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The app's own tools on the SDK's agents interface: offering them in a
//! session (`tools.register_client`) and answering their calls
//! (`tools.result`).

use crate::presets::Ready;
use crate::{KeptPresets, cross, host_error};
use conversation_host::{ClientChannel, ClientOutcome, HostFuture};
use conversation_model::schema::{CallId, SessionId, ToolSpec};
use futures::FutureExt as _;
use isonomic_client::Agents;
use isonomic_proto::agents::ClientToolResult;

/// A [`ClientChannel`] over the agents interface of the app's scoped
/// client.
#[derive(Clone)]
pub struct SdkChannel {
    agents: Ready,
}

impl SdkChannel {
    /// A channel for the app whose client this is.
    pub fn new(agents: Agents) -> Self {
        Self::over(Ready::new(agents))
    }

    pub(crate) fn over(agents: Ready) -> Self {
        Self { agents }
    }

    /// Have the engine hold the app's presets before each request.
    pub fn with_presets(mut self, presets: KeptPresets) -> Self {
        self.agents.presets = Some(presets);
        self
    }
}

impl ClientChannel for SdkChannel {
    fn register(&self, session: &SessionId, specs: Vec<ToolSpec>) -> HostFuture<()> {
        let (agents, session) = (self.agents.get(), session.clone());
        async move {
            agents
                .await?
                .register_client_tools(&cross(&session)?, cross(&specs)?)
                .await
                .map_err(host_error)
        }
        .boxed_local()
    }

    fn result(&self, session: &SessionId, call: &CallId, outcome: ClientOutcome) -> HostFuture<()> {
        let (agents, session, call) = (self.agents.get(), session.clone(), call.clone());
        let (content, error) = match outcome {
            Ok(content) => (content, None),
            Err(error) => (Vec::new(), Some(error)),
        };
        async move {
            let result = ClientToolResult {
                session: cross(&session)?,
                call: cross(&call)?,
                content: cross(&content)?,
                error: error.as_ref().map(cross).transpose()?,
                // A tool the app runs itself: no person answered.
                user_action: None,
            };
            agents.await?.tool_result(result).await.map_err(host_error)
        }
        .boxed_local()
    }
}
