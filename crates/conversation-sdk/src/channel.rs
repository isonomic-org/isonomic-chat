// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The app's own tools on the SDK's agents interface: offering them in a
//! session (`tools.register_client`) and answering their calls
//! (`tools.result`).

use crate::{cross, host_error};
use conversation_host::{ClientChannel, ClientOutcome, HostFuture};
use conversation_model::schema::{CallId, SessionId, ToolSpec};
use futures::FutureExt as _;
use isonomic_client::Agents;
use isonomic_proto::agents::ClientToolResult;

/// A [`ClientChannel`] over the agents interface of the app's scoped
/// client.
#[derive(Clone)]
pub struct SdkChannel {
    agents: Agents,
}

impl SdkChannel {
    /// A channel for the app whose client this is.
    pub fn new(agents: Agents) -> Self {
        Self { agents }
    }
}

impl ClientChannel for SdkChannel {
    fn register(&self, session: &SessionId, specs: Vec<ToolSpec>) -> HostFuture<()> {
        let (agents, session) = (self.agents.clone(), session.clone());
        async move {
            agents
                .register_client_tools(&cross(&session)?, cross(&specs)?)
                .await
                .map_err(host_error)
        }
        .boxed_local()
    }

    fn result(&self, session: &SessionId, call: &CallId, outcome: ClientOutcome) -> HostFuture<()> {
        let (agents, session, call) = (self.agents.clone(), session.clone(), call.clone());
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
            };
            agents.tool_result(result).await.map_err(host_error)
        }
        .boxed_local()
    }
}
