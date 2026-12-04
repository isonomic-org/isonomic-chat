// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! A worker is a coding agent running inside a cell, driven over the Agent
//! Client Protocol (W5). The engine is the ACP client: it opens a session,
//! sends prompts, streams the worker's updates as [`WorkerEvent`]s, and
//! answers permission requests through the harness's approval path
//! ([`Approvals`], deny-safe). It offers no files or terminals of its own:
//! the worker does that work inside its cell.
//!
//! The worker binary keeps its own protocol crate version; the two sides
//! share only the wire (protocol v1), never Rust types.
//!
//! The worker has no keys. Its model endpoint is the engine gateway,
//! reached over the cell's wire, and its token is a short-lived grant the
//! engine mints per cell.

mod approvals;
mod client;
mod events;

pub use approvals::{ApprovalError, Approvals, Choice, ChoiceKind, Decision, PermissionAsk};
pub use client::{Worker, WorkerError, WorkerParts};
pub use events::{PlanStep, StepStatus, StopReason, ToolKind, ToolStatus, WorkerEvent, WorkerSink};

use std::collections::BTreeMap;

/// How to start the worker inside a cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerLaunch {
    pub argv: Vec<String>,
    pub env: BTreeMap<String, String>,
}

/// Where the worker sends model calls, as the engine exposes it in a cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatewayInCell {
    /// An OpenAI-compatible base URL that tunnels to the engine.
    pub base_url: String,
    /// A per-cell grant, not a provider key.
    pub grant: String,
    pub model: String,
}

impl WorkerLaunch {
    /// The default worker: ACP on stdio, models through the engine, no
    /// keychain, approvals asked of the client.
    pub fn default_worker(gateway: &GatewayInCell) -> Self {
        let env = [
            ("GOOSE_PROVIDER", "openai"),
            ("GOOSE_MODEL", gateway.model.as_str()),
            ("OPENAI_BASE_URL", gateway.base_url.as_str()),
            ("OPENAI_API_KEY", gateway.grant.as_str()),
            ("GOOSE_DISABLE_KEYRING", "1"),
            ("GOOSE_MODE", "approve"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect();
        Self {
            argv: vec!["/opt/worker/bin/worker".into(), "acp".into()],
            env,
        }
    }
}

/// The protocol version both sides speak.
pub fn protocol_version() -> agent_client_protocol::schema::ProtocolVersion {
    agent_client_protocol::schema::ProtocolVersion::V1
}

#[cfg(test)]
mod scripted;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_reaches_models_only_through_the_engine() {
        let g = GatewayInCell {
            base_url: "http://10.0.0.1:7000/v1".into(),
            grant: "cell-grant".into(),
            model: "m".into(),
        };
        let w = WorkerLaunch::default_worker(&g);
        assert_eq!(w.env["OPENAI_BASE_URL"], g.base_url);
        assert_eq!(w.env["GOOSE_DISABLE_KEYRING"], "1");
        assert!(w.env.values().all(|v| !v.starts_with("sk-")));
    }
}
