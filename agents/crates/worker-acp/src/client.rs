// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The engine's side of a worker's wire: an ACP v1 client.
//!
//! The client advertises no file system and no terminal capability. The
//! worker reads, writes and runs commands itself, inside its cell; nothing
//! on the host is reachable through the wire. A worker that asks anyway is
//! refused and the refusal is reported as [`WorkerEvent::Refused`].

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::v1::schema as acp;
use agent_client_protocol::{Agent, ByteStreams, Client};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio_util::compat::{TokioAsyncReadCompatExt, TokioAsyncWriteCompatExt};
use tokio_util::sync::CancellationToken;

use crate::approvals::{self, Approvals};
use crate::events::{self, StopReason, WorkerEvent, WorkerSink};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WorkerError {
    #[error("the worker speaks protocol version {0}, not 1")]
    Version(String),
    #[error("protocol failure: {0}")]
    Protocol(String),
    #[error("the worker's wire closed")]
    Closed,
}

impl From<agent_client_protocol::Error> for WorkerError {
    fn from(e: agent_client_protocol::Error) -> Self {
        Self::Protocol(e.to_string())
    }
}

/// What the engine supplies for one worker.
pub struct WorkerParts {
    /// The worker's working directory, a path inside the cell.
    pub cwd: PathBuf,
    pub sink: Arc<dyn WorkerSink>,
    pub approvals: Arc<dyn Approvals>,
}

/// A worker with one open session.
pub struct Worker {
    cx: ConnectionTo<Agent>,
    session: acp::SessionId,
    turn: Arc<Mutex<CancellationToken>>,
    sink: Arc<dyn WorkerSink>,
    shutdown: Option<oneshot::Sender<()>>,
    task: Option<JoinHandle<Result<(), WorkerError>>>,
}

fn capabilities() -> acp::ClientCapabilities {
    acp::ClientCapabilities::new()
        .fs(acp::FileSystemCapabilities::new()
            .read_text_file(false)
            .write_text_file(false))
        .terminal(false)
}

impl Worker {
    /// Initialize the worker on `wire` and open a session in `parts.cwd`.
    pub async fn start(wire: cell::Wire, parts: WorkerParts) -> Result<Self, WorkerError> {
        let WorkerParts {
            cwd,
            sink,
            approvals,
        } = parts;
        let turn = Arc::new(Mutex::new(CancellationToken::new()));
        let (ready_tx, ready_rx) = oneshot::channel();
        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
        let transport = ByteStreams::new(wire.to_cell.compat_write(), wire.from_cell.compat());

        let updates = sink.clone();
        let refusals = sink.clone();
        let asks = turn.clone();
        let connection = Client
            .v1()
            .name("isonomic-engine")
            .on_receive_notification(
                async move |n: acp::SessionNotification, _cx| {
                    if let Some(e) = events::from_update(&n.update) {
                        updates.event(e);
                    }
                    Ok(())
                },
                agent_client_protocol::on_receive_notification!(),
            )
            .on_receive_request(
                async move |req: acp::RequestPermissionRequest, responder, cx| {
                    let approvals = approvals.clone();
                    let token = asks.lock().unwrap().clone();
                    cx.spawn(async move {
                        let outcome = if token.is_cancelled() {
                            approvals::cancelled()
                        } else {
                            let ask = approvals::ask(&req);
                            let choices = ask.choices.clone();
                            tokio::select! {
                                d = approvals.decide(ask) => approvals::outcome(&choices, d),
                                () = token.cancelled() => approvals::cancelled(),
                            }
                        };
                        // A closed wire leaves nothing to answer.
                        let _ = responder.respond(acp::RequestPermissionResponse::new(outcome));
                        Ok(())
                    })
                },
                agent_client_protocol::on_receive_request!(),
            )
            .on_receive_request(
                async move |req: acp::AgentRequest, responder, _cx| {
                    let method = req.method().to_owned();
                    refusals.event(WorkerEvent::Refused {
                        method: method.clone(),
                    });
                    responder.respond_with_error(agent_client_protocol::Error::new(
                        -32601,
                        format!("{method} is not offered: work inside the cell"),
                    ))
                },
                agent_client_protocol::on_receive_request!(),
            )
            .connect_with(transport, async move |cx: ConnectionTo<Agent>| {
                let init = cx
                    .send_request(
                        acp::InitializeRequest::new(ProtocolVersion::V1)
                            .client_capabilities(capabilities()),
                    )
                    .block_task()
                    .await?;
                if init.protocol_version != ProtocolVersion::V1 {
                    let _ = ready_tx.send(Err(WorkerError::Version(format!(
                        "{:?}",
                        init.protocol_version
                    ))));
                    return Ok(());
                }
                let session = cx
                    .send_request(acp::NewSessionRequest::new(cwd))
                    .block_task()
                    .await?;
                let _ = ready_tx.send(Ok((cx.clone(), session.session_id)));
                // Hold the connection open until the worker is closed.
                let _ = shutdown_rx.await;
                Ok(())
            });
        let task = tokio::spawn(async move { connection.await.map_err(WorkerError::from) });

        match ready_rx.await {
            Ok(Ok((cx, session))) => Ok(Self {
                cx,
                session,
                turn,
                sink,
                shutdown: Some(shutdown_tx),
                task: Some(task),
            }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err(match task.await {
                Ok(Err(e)) => e,
                _ => WorkerError::Closed,
            }),
        }
    }

    /// The session id the worker chose.
    pub fn session(&self) -> &str {
        &self.session.0
    }

    /// Run one turn. Updates go to the sink as they arrive; the stop reason
    /// is returned and also sent as [`WorkerEvent::Stopped`].
    pub async fn prompt(&self, text: &str) -> Result<StopReason, WorkerError> {
        *self.turn.lock().unwrap() = CancellationToken::new();
        let req = acp::PromptRequest::new(
            self.session.clone(),
            vec![acp::ContentBlock::Text(acp::TextContent::new(text))],
        );
        let reply = self.cx.send_request(req).block_task().await?;
        let reason = events::stop_reason(reply.stop_reason);
        self.sink.event(WorkerEvent::Stopped(reason));
        Ok(reason)
    }

    /// Cancel the running turn. Pending permission requests are answered
    /// with the cancelled outcome; the turn's `prompt` returns once the
    /// worker stops.
    pub fn cancel(&self) -> Result<(), WorkerError> {
        self.turn.lock().unwrap().cancel();
        self.cx
            .send_notification(acp::CancelNotification::new(self.session.clone()))?;
        Ok(())
    }

    /// Close the wire and wait for the connection to end.
    pub async fn close(mut self) -> Result<(), WorkerError> {
        drop(self.shutdown.take());
        match self.task.take() {
            Some(t) => t.await.map_err(|_| WorkerError::Closed)?,
            None => Ok(()),
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.turn.lock().unwrap().cancel();
    }
}
