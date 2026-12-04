// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The signed cloud's converse stream: an API key as a bearer token, or a
//! profile's keys signing each request.

use std::sync::Arc;
use std::time::SystemTime;

use async_trait::async_trait;
use futures_util::StreamExt;
use isonomic_inference_core::{ChatChunk, ChatRequest, ToolCallDelta};
use model_router::{Event, EventStream, StreamTarget, TargetError, Usage};
use serde_json::{Value, json};

use crate::eventstream::{Decoder, Frame};
use crate::secret::CredentialSource;
use crate::{SecretRef, http, sigv4};

/// The runtime host for a region.
pub fn host(region: &str) -> String {
    format!("https://bedrock-runtime.{region}.amazonaws.com")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signing {
    Bearer(SecretRef),
    Profile(String),
}

pub struct Converse {
    pub name: String,
    /// Scheme and host, no trailing slash.
    pub base_url: String,
    pub region: String,
    pub model: String,
    pub signing: Signing,
    pub http: reqwest::Client,
    pub credentials: Arc<dyn CredentialSource>,
    pub now: fn() -> SystemTime,
}

impl Converse {
    /// The path as sent: the model id is one encoded segment.
    pub fn path(&self) -> String {
        format!("/model/{}/converse-stream", sigv4::encode(&self.model))
    }

    async fn authorize(
        &self,
        builder: reqwest::RequestBuilder,
        payload: &[u8],
    ) -> Result<reqwest::RequestBuilder, TargetError> {
        match &self.signing {
            Signing::Bearer(key) => {
                let key = self.credentials.secret(key).await?;
                Ok(builder.bearer_auth(key.expose()))
            }
            Signing::Profile(profile) => {
                let keys = self.credentials.signing_keys(profile).await?;
                let host = self
                    .base_url
                    .split_once("://")
                    .map_or(self.base_url.as_str(), |(_, h)| h);
                let path = self.path();
                let canonical_path: Vec<_> = path.split('/').map(sigv4::encode).collect();
                let req = sigv4::Request {
                    method: "POST",
                    canonical_path: &canonical_path.join("/"),
                    canonical_query: "",
                    headers: vec![
                        ("content-type".into(), "application/json".into()),
                        ("host".into(), host.to_owned()),
                    ],
                    payload,
                };
                let date = sigv4::amz_date((self.now)());
                let signed = sigv4::sign(&req, &keys, &self.region, "bedrock", &date);
                Ok(signed.into_iter().fold(builder, |b, (k, v)| b.header(k, v)))
            }
        }
    }
}

/// The shared chat types in this wire format.
pub fn body(req: &ChatRequest) -> Value {
    let mut system = Vec::new();
    let mut messages: Vec<Value> = Vec::new();
    for m in &req.messages {
        let (role, content) = match m.role.as_str() {
            "system" => {
                system.push(json!({"text": m.content}));
                continue;
            }
            "assistant" => {
                let mut content = Vec::new();
                if !m.content.is_empty() {
                    content.push(json!({"text": m.content}));
                }
                for c in &m.tool_calls {
                    let input: Value = serde_json::from_str(&c.arguments).unwrap_or(json!({}));
                    content.push(json!({"toolUse": {
                        "toolUseId": c.id, "name": c.name, "input": input}}));
                }
                ("assistant", content)
            }
            "tool" => {
                let block = json!({"toolResult": {
                    "toolUseId": m.tool_call_id.as_deref().unwrap_or(""),
                    "content": [{"text": m.content}]}});
                ("user", vec![block])
            }
            _ => ("user", vec![json!({"text": m.content})]),
        };
        // Turns must alternate; merge neighbours (parallel tool results).
        match messages.last_mut() {
            Some(last) if last["role"] == role => {
                last["content"].as_array_mut().unwrap().extend(content);
            }
            _ => messages.push(json!({"role": role, "content": content})),
        }
    }
    let mut body = json!({"messages": messages});
    if !system.is_empty() {
        body["system"] = json!(system);
    }
    let mut config = serde_json::Map::new();
    if let Some(n) = req.max_tokens {
        config.insert("maxTokens".into(), json!(n));
    }
    if let Some(t) = req.temperature {
        config.insert("temperature".into(), json!(t));
    }
    if !config.is_empty() {
        body["inferenceConfig"] = Value::Object(config);
    }
    if !req.tools.is_empty() && req.tool_choice.as_deref() != Some("none") {
        let tools: Vec<_> = req
            .tools
            .iter()
            .map(|t| {
                json!({"toolSpec": {"name": t.name, "description": t.description,
                    "inputSchema": {"json": t.parameters}}})
            })
            .collect();
        let mut tc = json!({"tools": tools});
        match req.tool_choice.as_deref() {
            Some("required") => tc["toolChoice"] = json!({"any": {}}),
            Some("auto") => tc["toolChoice"] = json!({"auto": {}}),
            _ => {}
        }
        body["toolConfig"] = tc;
    }
    body
}

#[async_trait]
impl StreamTarget<ChatRequest, ChatChunk> for Converse {
    fn name(&self) -> &str {
        &self.name
    }

    async fn open(&self, req: &ChatRequest) -> Result<EventStream<ChatChunk>, TargetError> {
        let payload = serde_json::to_vec(&body(req))
            .map_err(|e| TargetError::Rejected(format!("unencodable request: {e}")))?;
        let builder = self
            .http
            .post(format!("{}{}", self.base_url, self.path()))
            .header("content-type", "application/json");
        let builder = self.authorize(builder, &payload).await?.body(payload);
        let resp = http::send(builder).await?;
        let mut bytes = Box::pin(http::body(resp));
        let events = async_stream::stream! {
            let mut decoder = Decoder::default();
            loop {
                loop {
                    match decoder.next_frame() {
                        Ok(Some(frame)) => {
                            for e in parse(&frame) {
                                let stop = e.is_err();
                                yield e;
                                if stop {
                                    return;
                                }
                            }
                        }
                        Ok(None) => break,
                        Err(e) => {
                            yield Err(e);
                            return;
                        }
                    }
                }
                match bytes.next().await {
                    Some(Ok(b)) => decoder.push(&b),
                    Some(Err(e)) => {
                        yield Err(e);
                        return;
                    }
                    None => return,
                }
            }
        };
        Ok(Box::pin(events))
    }
}

/// One frame into events. Tool blocks keep their content block index as
/// the tool call's index.
pub fn parse(frame: &Frame) -> Vec<Result<Event<ChatChunk>, TargetError>> {
    let v: Value = match serde_json::from_slice(&frame.payload) {
        Ok(v) => v,
        Err(e) => return vec![Err(TargetError::Transient(format!("malformed event: {e}")))],
    };
    if frame.header(":message-type") == Some("exception") {
        let kind = frame.header(":exception-type").unwrap_or("");
        let msg = format!("{kind}: {}", v["message"].as_str().unwrap_or(""));
        return vec![Err(match kind {
            "validationException" => TargetError::Rejected(msg),
            "accessDeniedException" | "resourceNotFoundException" => TargetError::Unavailable(msg),
            _ => TargetError::Transient(msg),
        })];
    }
    let index = v["contentBlockIndex"].as_u64().unwrap_or(0) as u32;
    let chunk = match frame.header(":event-type") {
        Some("contentBlockStart") => match v["start"].get("toolUse") {
            Some(t) => ChatChunk {
                tool_calls: vec![ToolCallDelta {
                    index,
                    id: t["toolUseId"].as_str().map(str::to_owned),
                    name: t["name"].as_str().map(str::to_owned),
                    arguments: String::new(),
                }],
                ..Default::default()
            },
            None => return Vec::new(),
        },
        Some("contentBlockDelta") => {
            let d = &v["delta"];
            if let Some(t) = d["text"].as_str() {
                ChatChunk {
                    delta: t.to_owned(),
                    ..Default::default()
                }
            } else if let Some(t) = d["reasoningContent"]["text"].as_str() {
                ChatChunk {
                    reasoning: Some(t.to_owned()),
                    ..Default::default()
                }
            } else if let Some(input) = d["toolUse"]["input"].as_str() {
                ChatChunk {
                    tool_calls: vec![ToolCallDelta {
                        index,
                        id: None,
                        name: None,
                        arguments: input.to_owned(),
                    }],
                    ..Default::default()
                }
            } else {
                return Vec::new();
            }
        }
        Some("messageStop") => ChatChunk {
            finish_reason: Some(
                match v["stopReason"].as_str().unwrap_or("end_turn") {
                    "tool_use" => "tool_calls",
                    "max_tokens" => "length",
                    "guardrail_intervened" | "content_filtered" => "content_filter",
                    _ => "stop",
                }
                .into(),
            ),
            ..Default::default()
        },
        Some("metadata") => {
            let u = &v["usage"];
            return vec![Ok(Event::Usage(Usage {
                input_tokens: u["inputTokens"].as_u64().unwrap_or(0),
                output_tokens: u["outputTokens"].as_u64().unwrap_or(0),
            }))];
        }
        _ => return Vec::new(),
    };
    vec![Ok(Event::Chunk(chunk))]
}
