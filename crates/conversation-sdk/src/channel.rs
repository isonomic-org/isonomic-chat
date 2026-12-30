// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The app's own tools on the SDK's agents interface: offering them in a
//! session (`tools.register_client`) and answering their calls
//! (`tools.result`).

use crate::presets::Ready;
use crate::{KeptPresets, cross, host_error};
use conversation_host::{ClientChannel, ClientOutcome, HostError, HostFuture};
use conversation_model::schema::{Block, CallId, SessionId, ToolSpec};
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
        async move {
            let result = client_result(&session, &call, outcome)?;
            agents.await?.tool_result(result).await.map_err(host_error)
        }
        .boxed_local()
    }
}

fn client_result(
    session: &SessionId,
    call: &CallId,
    outcome: ClientOutcome,
) -> Result<ClientToolResult, HostError> {
    let (content, error) = match outcome {
        Ok(content) => (content, None),
        Err(error) if error.code == "ask.unreadable" => {
            (vec![Block::text(error.message.clone())], Some(error))
        }
        Err(error) => (Vec::new(), Some(error)),
    };
    Ok(ClientToolResult {
        session: cross(session)?,
        call: cross(call)?,
        content: cross(&content)?,
        error: error.as_ref().map(cross).transpose()?,
        // Answers carrying values go through answer_call instead.
        user_action: None,
    })
}

#[test]
fn unreadable_answer_sends_only_the_error_and_its_text() {
    use conversation_model::schema::ErrorInfo;

    let said = "The answer could not be read; ask in words.";
    let result = client_result(
        &SessionId::new("s-1"),
        &CallId::new("c-14"),
        Err(ErrorInfo::new("ask.unreadable", said)),
    )
    .expect("an unreadable answer crosses the channel");
    assert!(result.user_action.is_none());
    assert_eq!(
        serde_json::to_value(result).expect("tool result"),
        serde_json::json!({
            "session": "s-1",
            "call": "c-14",
            "content": [{"type": "text", "text": said}],
            "error": {"code": "ask.unreadable", "message": said}
        })
    );
}
