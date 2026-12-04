// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Remote model providers the person registers in Settings › Inference
//! (W1, W2): the settings, a streaming client per wire format, and the
//! adapter that serves the routes through the inference repo's provider
//! trait.
//!
//! Keys never live here or in an app: a provider names a vault handle, and
//! the engine resolves it per request through a [`CredentialSource`].

pub mod bedrock;
pub mod eventstream;
pub mod http;
pub mod openai;
mod provider;
pub mod routes;
mod secret;
pub mod sigv4;
pub mod vertex;

pub use provider::{RemoteModels, RemoteProvider, RemoteSwitch};
pub use routes::{BuildError, Builder, ChatRoute, ChatTarget};
pub use secret::{CredentialSource, MemoryCredentials, Secret, SigningKeys};

use serde::{Deserialize, Serialize};

/// A vault handle, never the secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretRef(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ProviderConfig {
    /// Any endpoint that speaks the chat completions wire format.
    OpenAiCompatible {
        base_url: String,
        key: Option<SecretRef>,
        headers: Vec<(String, String)>,
    },
    /// Bedrock: an API key (bearer) or the person's AWS profile.
    Bedrock { region: String, auth: BedrockAuth },
    /// Vertex AI: Gemini and partner models.
    Vertex {
        project: String,
        location: String,
        credentials: SecretRef,
    },
    /// Azure AI Foundry (and Azure OpenAI deployments).
    AzureFoundry {
        endpoint: String,
        key: SecretRef,
        api_version: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "via", rename_all = "snake_case")]
pub enum BedrockAuth {
    ApiKey { key: SecretRef },
    Profile { name: String },
}

/// A model the person registered: which provider, its id there, and what
/// to call it in the model picker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisteredModel {
    pub provider: String,
    pub remote_id: String,
    pub label: String,
    pub context_tokens: Option<u32>,
}

/// Settings › Inference as stored by the engine (no secrets inside).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InferenceSettings {
    pub providers: Vec<(String, ProviderConfig)>,
    pub models: Vec<RegisteredModel>,
    /// For each picker entry, the fallback order of registered models.
    pub routes: Vec<(String, Vec<String>)>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_hold_handles_not_secrets() {
        let s = InferenceSettings {
            providers: vec![(
                "bedrock".into(),
                ProviderConfig::Bedrock {
                    region: "us-east-1".into(),
                    auth: BedrockAuth::ApiKey {
                        key: SecretRef("vault:bedrock".into()),
                    },
                },
            )],
            ..Default::default()
        };
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("vault:bedrock"));
        let back: InferenceSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(back, s);
    }
}
