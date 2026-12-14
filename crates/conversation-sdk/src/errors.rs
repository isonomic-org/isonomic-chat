// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How the SDK's model states and errors read in the kit.

use conversation_host::HostError;
use conversation_model::Availability;
use isonomic_client::ClientError;
use isonomic_proto::models::ModelState;

/// A model's state as the kit shows it.
pub fn availability(state: ModelState) -> Availability {
    match state {
        ModelState::Ready | ModelState::Stopped | ModelState::Starting => Availability::Installed,
        ModelState::Downloading => Availability::Downloading,
        ModelState::NotInstalled => Availability::NotInstalled,
        ModelState::Degraded => Availability::Unavailable,
        _ => Availability::Unknown,
    }
}

/// An SDK error as the kit shows it: the wire's stable code and message.
pub fn host_error(error: ClientError) -> HostError {
    match error {
        ClientError::Engine(wire) => {
            let code = serde_json::to_value(wire.code)
                .ok()
                .and_then(|code| code.as_str().map(str::to_owned))
                .unwrap_or_else(|| "engine".to_owned());
            HostError::new(code, wire.message)
        }
        ClientError::Disconnected => HostError::new("disconnected", "Not connected to the engine."),
        ClientError::UnexpectedReply => HostError::new(
            "unexpected_reply",
            "The engine sent a reply of the wrong kind.",
        ),
        ClientError::Unencodable => HostError::new(
            "unencodable",
            "The request holds a value that cannot be sent.",
        ),
        ClientError::TooLarge { .. } => {
            HostError::new("too_large", "The request is too large to send.")
        }
        ClientError::TimedOut => HostError::new("timed_out", "The engine did not answer in time."),
        ClientError::Overflowed => HostError::new(
            "overflowed",
            "The updates were not read fast enough and stopped.",
        ),
        // A kind a later SDK adds: its own text, under a generic code.
        other => HostError::new("client", other.to_string()),
    }
}
