// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The routes as the inference repo's provider, so the engine's gateway
//! serves remote models beside local ones through one trait.
//!
//! The provider trait carries no caller, so the engine takes one
//! [`RemoteProvider`] per app and project with [`RemoteModels::scoped`];
//! they share the routes, the usage book and the remote switch.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use futures_util::StreamExt;
use isonomic_inference_core::{
    ChatRequest, CostEstimate, EmbedRequest, Embeddings, ModelInfo, ProviderHealth, ProviderId,
};
use isonomic_provider::{ChatStream, GatewayError, InferenceProvider};
use model_router::{TargetError, UsageBook, UsageKey};

use crate::InferenceSettings;
use crate::routes::{BuildError, Builder, ChatRoute};

/// The person's "remote models" toggle. Turning it off refuses new remote
/// requests and cuts streams already running at their next chunk.
#[derive(Debug, Clone)]
pub struct RemoteSwitch(Arc<AtomicBool>);

impl RemoteSwitch {
    pub fn new(on: bool) -> Self {
        Self(Arc::new(AtomicBool::new(on)))
    }

    pub fn set(&self, on: bool) {
        self.0.store(on, Ordering::SeqCst);
    }

    pub fn is_on(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

pub struct RemoteModels {
    routes: BTreeMap<String, ChatRoute>,
    models: Vec<ModelInfo>,
    pub book: Arc<UsageBook>,
    pub switch: RemoteSwitch,
}

impl RemoteModels {
    pub fn new(
        settings: &InferenceSettings,
        builder: &Builder,
        book: Arc<UsageBook>,
        switch: RemoteSwitch,
    ) -> Result<Arc<Self>, BuildError> {
        let routes = builder.routes(settings)?;
        let context = |label: &str| -> Option<u32> {
            let first = settings
                .routes
                .iter()
                .find(|(e, _)| e == label)
                .and_then(|(_, l)| l.first())
                .map_or(label, String::as_str);
            let m = settings.models.iter().find(|m| m.label == first)?;
            m.context_tokens
        };
        let models = routes
            .keys()
            .map(|id| ModelInfo {
                id: id.clone(),
                context_length: context(id),
                capabilities: vec!["chat".into()],
            })
            .collect();
        Ok(Arc::new(Self {
            routes,
            models,
            book,
            switch,
        }))
    }

    /// The provider for one app and, optionally, one project.
    pub fn scoped(self: &Arc<Self>, key: UsageKey) -> RemoteProvider {
        RemoteProvider {
            shared: self.clone(),
            key,
        }
    }
}

pub struct RemoteProvider {
    shared: Arc<RemoteModels>,
    key: UsageKey,
}

const SWITCHED_OFF: &str = "remote models are turned off";

fn gateway(e: TargetError) -> GatewayError {
    match e {
        TargetError::Rejected(m) => GatewayError::Protocol(m),
        TargetError::Transient(m) | TargetError::Unavailable(m) => GatewayError::Unavailable(m),
    }
}

#[async_trait]
impl InferenceProvider for RemoteProvider {
    fn id(&self) -> ProviderId {
        ProviderId::RemoteOpenAI
    }

    async fn models(&self) -> Vec<ModelInfo> {
        self.shared.models.clone()
    }

    async fn health(&self) -> ProviderHealth {
        if self.shared.switch.is_on() && !self.shared.routes.is_empty() {
            ProviderHealth::Healthy
        } else {
            ProviderHealth::Stopped
        }
    }

    async fn chat(&self, req: ChatRequest) -> Result<ChatStream, GatewayError> {
        let switch = self.shared.switch.clone();
        if !switch.is_on() {
            return Err(GatewayError::Unavailable(SWITCHED_OFF.into()));
        }
        let entry = req
            .model
            .as_deref()
            .ok_or_else(|| GatewayError::Protocol("a remote request names its model".into()))?;
        let route = self
            .shared
            .routes
            .get(entry)
            .ok_or_else(|| GatewayError::Unavailable(format!("no remote model {entry}")))?;
        let routed = route
            .open(&req, self.shared.book.clone(), self.key.clone())
            .await
            .map_err(|e| match e.attempts.last() {
                Some((_, TargetError::Rejected(_))) => GatewayError::Protocol(e.to_string()),
                _ => GatewayError::Unavailable(e.to_string()),
            })?;
        let stream = routed.stream.scan(false, move |cut, item| {
            let out = if *cut {
                None
            } else if !switch.is_on() {
                *cut = true;
                Some(Err(GatewayError::Unavailable(SWITCHED_OFF.into())))
            } else {
                Some(item.map_err(gateway))
            };
            std::future::ready(out)
        });
        Ok(Box::pin(stream))
    }

    async fn embeddings(&self, _req: EmbedRequest) -> Result<Embeddings, GatewayError> {
        Err(GatewayError::Unavailable(
            "remote providers serve chat only".into(),
        ))
    }

    /// Remote use is metered after the fact from reported usage, so the
    /// estimate before a request is zero.
    fn cost(&self, _req: &ChatRequest) -> CostEstimate {
        CostEstimate { usdc_micros: 0 }
    }
}
