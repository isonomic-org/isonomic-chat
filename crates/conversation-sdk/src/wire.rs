// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Values between the kit and the SDK's agents interface. Both use one
//! revision of the session event schema now, so every value passes through
//! unchanged; the crossing by wire form is left from when they did not, and
//! goes in a change of its own (`docs/requests.md` O33).

use conversation_host::HostError;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// A value of one revision as the same value of the other: an SDK value
/// for the kit, or a kit value for the SDK. Public for the tests and apps
/// that drive the SDK beside the kit.
pub fn cross<T: Serialize, U: DeserializeOwned>(value: &T) -> Result<U, HostError> {
    serde_json::to_value(value)
        .and_then(serde_json::from_value)
        .map_err(|error| {
            log::warn!(target: "conversation_sdk::wire", reason:% = error; "a value could not cross between schema revisions");
            HostError::new("unencodable", "A value could not be read across the SDK's schema.")
        })
}
