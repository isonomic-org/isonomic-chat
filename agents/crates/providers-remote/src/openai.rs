// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The chat completions wire format, streaming. Serves any compatible
//! endpoint, the cloud model catalogues that offer it, and partner models
//! on the token-authenticated cloud.

use std::sync::Arc;

use async_trait::async_trait;
use futures_util::StreamExt;
use isonomic_inference_core::{ChatChunk, ChatRequest, ToolCallDelta};
use model_router::{Event, EventStream, StreamTarget, TargetError, Usage};
use serde_json::{Value, json};

use crate::SecretRef;
use crate::http;
use crate::secret::CredentialSource;

/// How a request proves who it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Auth {
    None,
    /// `Authorization: Bearer <secret>`.
    Bearer(SecretRef),
    /// The secret in a named header.
    Header {
        name: String,
        key: SecretRef,
    },
}

pub struct ChatCompletions {
    pub name: String,
    /// The full chat completions URL, query included.
    pub url: String,
    /// The model id the endpoint knows.
    pub model: String,
    pub auth: Auth,
    /// Extra headers the person set (never secrets).
    pub headers: Vec<(String, String)>,
    pub http: reqwest::Client,
    pub credentials: Arc<dyn CredentialSource>,
}

impl ChatCompletions {
    /// The request body: the shared chat types are already this wire
    /// format; the model, streaming and the usage report are added.
    pub fn body(&self, req: &ChatRequest) -> Result<Value, TargetError> {
        let mut body = serde_json::to_value(req)
            .map_err(|e| TargetError::Rejected(format!("unencodable request: {e}")))?;
        body["model"] = json!(self.model);
        body["stream"] = json!(true);
        body["stream_options"] = json!({"include_usage": true});
        Ok(body)
    }
}

#[async_trait]
impl StreamTarget<ChatRequest, ChatChunk> for ChatCompletions {
    fn name(&self) -> &str {
        &self.name
    }

    async fn open(&self, req: &ChatRequest) -> Result<EventStream<ChatChunk>, TargetError> {
        let mut builder = self.http.post(&self.url).json(&self.body(req)?);
        for (k, v) in &self.headers {
            builder = builder.header(k, v);
        }
        builder = match &self.auth {
            Auth::None => builder,
            Auth::Bearer(key) => builder.bearer_auth(self.credentials.secret(key).await?.expose()),
            Auth::Header { name, key } => {
                builder.header(name, self.credentials.secret(key).await?.expose())
            }
        };
        let resp = http::send(builder).await?;
        let events = http::sse_data(http::body(resp)).flat_map(|data| {
            let out = match data.and_then(|d| http::json(&d)) {
                Ok(v) => parse(&v),
                Err(e) => vec![Err(e)],
            };
            futures_util::stream::iter(out)
        });
        Ok(Box::pin(events))
    }
}

/// One streamed chunk into content and usage events.
pub fn parse(v: &Value) -> Vec<Result<Event<ChatChunk>, TargetError>> {
    if let Some(err) = v.get("error") {
        let code = err.get("code").and_then(Value::as_u64).unwrap_or(500);
        let message = err.get("message").and_then(Value::as_str).unwrap_or("");
        return vec![Err(http::classify(code as u16, message))];
    }
    let mut out = Vec::new();
    if let Some(choice) = v.get("choices").and_then(|c| c.get(0)) {
        let delta = &choice["delta"];
        let text = |k: &str| delta.get(k).and_then(Value::as_str).map(str::to_owned);
        let chunk = ChatChunk {
            delta: text("content").unwrap_or_default(),
            reasoning: text("reasoning_content").or_else(|| text("reasoning")),
            finish_reason: choice
                .get("finish_reason")
                .and_then(Value::as_str)
                .map(str::to_owned),
            tool_calls: delta
                .get("tool_calls")
                .and_then(Value::as_array)
                .map(|calls| calls.iter().map(tool_delta).collect())
                .unwrap_or_default(),
        };
        if chunk != ChatChunk::default() {
            out.push(Ok(Event::Chunk(chunk)));
        }
    }
    if let Some(u) = v.get("usage").filter(|u| u.is_object()) {
        out.push(Ok(Event::Usage(Usage {
            input_tokens: u["prompt_tokens"].as_u64().unwrap_or(0),
            output_tokens: u["completion_tokens"].as_u64().unwrap_or(0),
        })));
    }
    out
}

fn tool_delta(c: &Value) -> ToolCallDelta {
    let f = &c["function"];
    ToolCallDelta {
        index: c["index"].as_u64().unwrap_or(0) as u32,
        id: c["id"].as_str().map(str::to_owned),
        name: f["name"].as_str().map(str::to_owned),
        arguments: f["arguments"].as_str().unwrap_or("").to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_arrives_on_the_last_chunk() {
        let v = json!({"choices": [], "usage": {"prompt_tokens": 12, "completion_tokens": 4}});
        assert_eq!(
            parse(&v),
            vec![Ok(Event::Usage(Usage {
                input_tokens: 12,
                output_tokens: 4
            }))]
        );
    }

    #[test]
    fn tool_call_fragments_and_reasoning() {
        let v = json!({"choices": [{"delta": {
            "reasoning_content": "hm",
            "tool_calls": [{"index": 0, "id": "c1", "function": {"name": "f", "arguments": "{\"a\""}}]
        }, "finish_reason": null}]});
        let [Ok(Event::Chunk(c))] = &parse(&v)[..] else {
            panic!("one chunk")
        };
        assert_eq!(c.reasoning.as_deref(), Some("hm"));
        assert_eq!(c.tool_calls[0].name.as_deref(), Some("f"));
        assert_eq!(c.tool_calls[0].arguments, "{\"a\"");
    }

    #[test]
    fn an_error_event_is_classified() {
        let v = json!({"error": {"code": 429, "message": "slow down"}});
        assert!(matches!(parse(&v)[0], Err(TargetError::Transient(_))));
    }
}
