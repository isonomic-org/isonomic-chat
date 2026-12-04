// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Credentials, resolved per request. Settings hold [`SecretRef`] handles;
//! the engine's vault turns a handle into a [`Secret`] for one call, and the
//! secret is dropped when the call is sent.

use std::collections::BTreeMap;
use std::fmt;

use async_trait::async_trait;
use model_router::TargetError;

use crate::SecretRef;

/// A secret's value. Never printed, never serialized.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(..)")
    }
}

/// Signing keys for a cloud profile, as the engine resolves them (short
/// lived where the profile allows).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SigningKeys {
    pub access_key_id: String,
    pub secret_access_key: Secret,
    pub session_token: Option<Secret>,
}

/// The engine's side of credentials: the vault and the person's profiles.
#[async_trait]
pub trait CredentialSource: Send + Sync {
    /// The secret behind a handle: an API key, or for token-based clouds a
    /// current bearer token the engine minted from the stored credentials.
    async fn secret(&self, handle: &SecretRef) -> Result<Secret, TargetError>;
    /// Signing keys for a named profile.
    async fn signing_keys(&self, profile: &str) -> Result<SigningKeys, TargetError>;
}

/// An in-memory source, for tests and fixtures.
#[derive(Default)]
pub struct MemoryCredentials {
    pub secrets: BTreeMap<String, Secret>,
    pub profiles: BTreeMap<String, SigningKeys>,
}

#[async_trait]
impl CredentialSource for MemoryCredentials {
    async fn secret(&self, handle: &SecretRef) -> Result<Secret, TargetError> {
        self.secrets
            .get(&handle.0)
            .cloned()
            .ok_or_else(|| TargetError::Unavailable(format!("no secret for {}", handle.0)))
    }

    async fn signing_keys(&self, profile: &str) -> Result<SigningKeys, TargetError> {
        self.profiles
            .get(profile)
            .cloned()
            .ok_or_else(|| TargetError::Unavailable(format!("no profile {profile}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_never_prints() {
        let s = Secret::new("sk-live-123");
        assert_eq!(format!("{s:?}"), "Secret(..)");
    }
}
