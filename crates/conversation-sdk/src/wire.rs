// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The kit folds a newer revision of the session event schema than the
//! SDK's agents interface carries today (`docs/requests.md` O33). Every
//! newer field is optional and absent unless used, so a value crosses
//! between the two by its wire form, unchanged: what the SDK sends reads as
//! the same value here, and what the kit sends reads as the same value
//! there, without the fields the SDK cannot carry yet. When the SDK moves
//! to the kit's revision, this module goes and values pass through as
//! they are.

use conversation_host::HostError;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// A value of one revision as the same value of the other: an SDK value
/// for the kit, or a kit value for the SDK. Public for the tests and apps
/// that drive the SDK beside the kit, until the two revisions are one.
pub fn cross<T: Serialize, U: DeserializeOwned>(value: &T) -> Result<U, HostError> {
    serde_json::to_value(value)
        .and_then(serde_json::from_value)
        .map_err(|error| {
            log::warn!(target: "conversation_sdk::wire", reason:% = error; "a value could not cross between schema revisions");
            HostError::new("unencodable", "A value could not be read across the SDK's schema.")
        })
}
