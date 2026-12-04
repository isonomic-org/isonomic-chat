// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Settings › Inference into routes: one stream target per registered
//! model, one route per picker entry in the person's fallback order.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::SystemTime;

use isonomic_inference_core::{ChatChunk, ChatRequest};
use model_router::{Pause, RetryPolicy, StreamRoute, StreamTarget};

use crate::bedrock::{self, Converse, Signing};
use crate::openai::{Auth, ChatCompletions};
use crate::secret::CredentialSource;
use crate::vertex::{self, GenerateContent};
use crate::{BedrockAuth, InferenceSettings, ProviderConfig, RegisteredModel};

pub type ChatTarget = Arc<dyn StreamTarget<ChatRequest, ChatChunk>>;
pub type ChatRoute = StreamRoute<ChatRequest, ChatChunk>;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BuildError {
    #[error("model {model} names provider {provider}, which is not configured")]
    UnknownProvider { model: String, provider: String },
    #[error("picker entry {entry} lists {model}, which is not registered")]
    UnknownModel { entry: String, model: String },
    #[error("picker entry {0} has no models")]
    EmptyRoute(String),
}

pub struct Builder {
    pub http: reqwest::Client,
    pub credentials: Arc<dyn CredentialSource>,
    pub retry: RetryPolicy,
    pub pause: Arc<dyn Pause>,
    pub now: fn() -> SystemTime,
    /// Replaces every cloud host (scheme and authority), for fixtures and
    /// private endpoints. `None` in normal use.
    pub host_override: Option<String>,
}

impl Builder {
    fn host(&self, default: String) -> String {
        self.host_override.clone().unwrap_or(default)
    }

    /// The target that serves one registered model.
    pub fn target(
        &self,
        provider: &str,
        config: &ProviderConfig,
        m: &RegisteredModel,
    ) -> ChatTarget {
        let name = format!("{provider}/{}", m.remote_id);
        let completions = |url: String, auth: Auth, headers: Vec<(String, String)>| {
            Arc::new(ChatCompletions {
                name: name.clone(),
                url,
                model: m.remote_id.clone(),
                auth,
                headers,
                http: self.http.clone(),
                credentials: self.credentials.clone(),
            }) as ChatTarget
        };
        match config {
            ProviderConfig::OpenAiCompatible {
                base_url,
                key,
                headers,
            } => completions(
                format!("{}/chat/completions", base_url.trim_end_matches('/')),
                key.clone().map_or(Auth::None, Auth::Bearer),
                headers.clone(),
            ),
            ProviderConfig::Bedrock { region, auth } => Arc::new(Converse {
                name,
                base_url: self.host(bedrock::host(region)),
                region: region.clone(),
                model: m.remote_id.clone(),
                signing: match auth {
                    BedrockAuth::ApiKey { key } => Signing::Bearer(key.clone()),
                    BedrockAuth::Profile { name } => Signing::Profile(name.clone()),
                },
                http: self.http.clone(),
                credentials: self.credentials.clone(),
                now: self.now,
            }),
            ProviderConfig::Vertex {
                project,
                location,
                credentials,
            } => {
                let base = format!(
                    "{}/v1/projects/{project}/locations/{location}",
                    self.host(vertex::host(location))
                );
                // Partner models are named `publisher/model` and served by
                // the chat completions endpoint.
                if m.remote_id.contains('/') {
                    completions(
                        format!("{base}/endpoints/openapi/chat/completions"),
                        Auth::Bearer(credentials.clone()),
                        vec![],
                    )
                } else {
                    Arc::new(GenerateContent {
                        name,
                        model_url: format!("{base}/publishers/google/models/{}", m.remote_id),
                        token: credentials.clone(),
                        http: self.http.clone(),
                        credentials: self.credentials.clone(),
                    })
                }
            }
            ProviderConfig::AzureFoundry {
                endpoint,
                key,
                api_version,
            } => {
                let endpoint = endpoint.trim_end_matches('/');
                let url = match api_version {
                    Some(v) => format!("{endpoint}/models/chat/completions?api-version={v}"),
                    None => format!("{endpoint}/openai/v1/chat/completions"),
                };
                completions(
                    url,
                    Auth::Header {
                        name: "api-key".into(),
                        key: key.clone(),
                    },
                    vec![],
                )
            }
        }
    }

    /// Every picker entry's route. A registered model no entry lists gets
    /// a route of its own under its label.
    pub fn routes(&self, s: &InferenceSettings) -> Result<BTreeMap<String, ChatRoute>, BuildError> {
        let mut targets: BTreeMap<&str, (ChatTarget, &RegisteredModel)> = BTreeMap::new();
        for m in &s.models {
            let (pname, config) = s
                .providers
                .iter()
                .find(|(n, _)| *n == m.provider)
                .ok_or_else(|| BuildError::UnknownProvider {
                    model: m.label.clone(),
                    provider: m.provider.clone(),
                })?;
            targets.insert(&m.label, (self.target(pname, config, m), m));
        }
        let route = |list: Vec<ChatTarget>| ChatRoute {
            targets: list,
            retry: self.retry,
            pause: self.pause.clone(),
        };
        let mut out = BTreeMap::new();
        for (entry, labels) in &s.routes {
            if labels.is_empty() {
                return Err(BuildError::EmptyRoute(entry.clone()));
            }
            let list = labels
                .iter()
                .map(|l| {
                    targets
                        .get(l.as_str())
                        .map(|(t, _)| t.clone())
                        .ok_or_else(|| BuildError::UnknownModel {
                            entry: entry.clone(),
                            model: l.clone(),
                        })
                })
                .collect::<Result<Vec<_>, _>>()?;
            out.insert(entry.clone(), route(list));
        }
        for (label, (t, _)) in &targets {
            out.entry((*label).to_owned())
                .or_insert_with(|| route(vec![t.clone()]));
        }
        Ok(out)
    }
}
