// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The token-authenticated cloud's native generate-content stream, for its
//! own models. Partner models there go through its chat completions
//! endpoint instead (see [`crate::routes`]). The bearer token comes from
//! the credential source per request; the engine mints it from the stored
//! service credentials, so nothing long-lived is held here.

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use futures_util::StreamExt;
use isonomic_inference_core::{ChatChunk, ChatRequest, ReasoningChoice, ToolCallDelta};
use model_router::{Event, EventStream, StreamTarget, TargetError, Usage};
use serde_json::{Value, json};

use crate::SecretRef;
use crate::http;
use crate::secret::CredentialSource;

/// The API host for a location (`global` has no regional prefix).
pub fn host(location: &str) -> String {
    if location == "global" {
        "https://aiplatform.googleapis.com".into()
    } else {
        format!("https://{location}-aiplatform.googleapis.com")
    }
}

pub struct GenerateContent {
    pub name: String,
    /// `{host}/v1/projects/{p}/locations/{l}/publishers/google/models/{m}`
    pub model_url: String,
    pub token: SecretRef,
    pub http: reqwest::Client,
    pub credentials: Arc<dyn CredentialSource>,
}

impl GenerateContent {
    pub fn url(&self) -> String {
        format!("{}:streamGenerateContent?alt=sse", self.model_url)
    }
}

/// The shared chat types in this wire format.
pub fn body(req: &ChatRequest) -> Value {
    let mut system = Vec::new();
    let mut contents: Vec<Value> = Vec::new();
    let mut call_names: BTreeMap<&str, &str> = BTreeMap::new();
    for m in &req.messages {
        let (role, parts) = match m.role.as_str() {
            "system" => {
                system.push(json!({"text": m.content}));
                continue;
            }
            "assistant" => {
                let mut parts = Vec::new();
                if !m.content.is_empty() {
                    parts.push(json!({"text": m.content}));
                }
                for c in &m.tool_calls {
                    call_names.insert(&c.id, &c.name);
                    let args: Value = serde_json::from_str(&c.arguments).unwrap_or(json!({}));
                    parts.push(json!({"functionCall": {"name": c.name, "args": args}}));
                }
                ("model", parts)
            }
            "tool" => {
                let id = m.tool_call_id.as_deref().unwrap_or("");
                let name = call_names.get(id).copied().unwrap_or(id);
                let part = json!({"functionResponse": {
                    "name": name, "response": {"content": m.content}}});
                ("user", vec![part])
            }
            _ => ("user", vec![json!({"text": m.content})]),
        };
        // The format wants turns to alternate; merge neighbours.
        match contents.last_mut() {
            Some(last) if last["role"] == role => {
                last["parts"].as_array_mut().unwrap().extend(parts);
            }
            _ => contents.push(json!({"role": role, "parts": parts})),
        }
    }
    let mut body = json!({"contents": contents});
    if !system.is_empty() {
        body["systemInstruction"] = json!({"parts": system});
    }
    let mut config = serde_json::Map::new();
    if let Some(t) = req.temperature {
        config.insert("temperature".into(), json!(t));
    }
    if let Some(n) = req.max_tokens {
        config.insert("maxOutputTokens".into(), json!(n));
    }
    if req.reasoning == Some(ReasoningChoice::On) {
        config.insert("thinkingConfig".into(), json!({"includeThoughts": true}));
    }
    if !config.is_empty() {
        body["generationConfig"] = Value::Object(config);
    }
    if !req.tools.is_empty() {
        let decls: Vec<_> = req
            .tools
            .iter()
            .map(|t| json!({"name": t.name, "description": t.description, "parameters": t.parameters}))
            .collect();
        body["tools"] = json!([{"functionDeclarations": decls}]);
    }
    let mode = match req.tool_choice.as_deref() {
        Some("none") => Some("NONE"),
        Some("required") => Some("ANY"),
        Some("auto") => Some("AUTO"),
        _ => None,
    };
    if let Some(mode) = mode {
        body["toolConfig"] = json!({"functionCallingConfig": {"mode": mode}});
    }
    body
}

#[async_trait]
impl StreamTarget<ChatRequest, ChatChunk> for GenerateContent {
    fn name(&self) -> &str {
        &self.name
    }

    async fn open(&self, req: &ChatRequest) -> Result<EventStream<ChatChunk>, TargetError> {
        let token = self.credentials.secret(&self.token).await?;
        let builder = self
            .http
            .post(self.url())
            .bearer_auth(token.expose())
            .json(&body(req));
        let resp = http::send(builder).await?;
        let data = http::sse_data(http::body(resp));
        let events = async_stream::stream! {
            let mut data = Box::pin(data);
            let mut state = State::default();
            while let Some(item) = data.next().await {
                match item.and_then(|d| http::json(&d)) {
                    Ok(v) => {
                        for e in state.parse(&v) {
                            let stop = e.is_err();
                            yield e;
                            if stop {
                                return;
                            }
                        }
                    }
                    Err(e) => {
                        yield Err(e);
                        return;
                    }
                }
            }
            if let Some(u) = state.usage {
                yield Ok(Event::Usage(u));
            }
        };
        Ok(Box::pin(events))
    }
}

/// Usage is cumulative on every chunk, so only the last one is reported.
#[derive(Default)]
pub struct State {
    calls: u32,
    pub usage: Option<Usage>,
}

impl State {
    pub fn parse(&mut self, v: &Value) -> Vec<Result<Event<ChatChunk>, TargetError>> {
        if let Some(err) = v.get("error") {
            let code = err["code"].as_u64().unwrap_or(500) as u16;
            return vec![Err(http::classify(
                code,
                err["message"].as_str().unwrap_or(""),
            ))];
        }
        if let Some(u) = v.get("usageMetadata") {
            let out = u["candidatesTokenCount"].as_u64().unwrap_or(0)
                + u["thoughtsTokenCount"].as_u64().unwrap_or(0);
            self.usage = Some(Usage {
                input_tokens: u["promptTokenCount"].as_u64().unwrap_or(0),
                output_tokens: out,
            });
        }
        let Some(candidate) = v.get("candidates").and_then(|c| c.get(0)) else {
            return Vec::new();
        };
        let mut chunk = ChatChunk::default();
        let parts = candidate["content"]["parts"].as_array();
        for p in parts.into_iter().flatten() {
            if let Some(call) = p.get("functionCall") {
                chunk.tool_calls.push(ToolCallDelta {
                    index: self.calls,
                    id: Some(format!("call_{}", self.calls)),
                    name: call["name"].as_str().map(str::to_owned),
                    arguments: call.get("args").unwrap_or(&json!({})).to_string(),
                });
                self.calls += 1;
            } else if let Some(t) = p.get("text").and_then(Value::as_str) {
                if p["thought"].as_bool() == Some(true) {
                    chunk.reasoning.get_or_insert_with(String::new).push_str(t);
                } else {
                    chunk.delta.push_str(t);
                }
            }
        }
        if let Some(reason) = candidate.get("finishReason").and_then(Value::as_str) {
            chunk.finish_reason = Some(match reason {
                _ if self.calls > 0 => "tool_calls".into(),
                "STOP" => "stop".into(),
                "MAX_TOKENS" => "length".into(),
                other => other.to_ascii_lowercase(),
            });
        }
        if chunk == ChatChunk::default() {
            return Vec::new();
        }
        vec![Ok(Event::Chunk(chunk))]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use isonomic_inference_core::{ChatMessage, ChatToolCall};

    #[test]
    fn roles_map_and_tool_results_name_their_call() {
        let req = ChatRequest {
            messages: vec![
                ChatMessage::text("system", "be brief"),
                ChatMessage::text("user", "list"),
                ChatMessage::assistant_tool_calls(
                    "",
                    vec![ChatToolCall {
                        id: "c1".into(),
                        name: "ls".into(),
                        arguments: "{\"dir\":\".\"}".into(),
                    }],
                ),
                ChatMessage::tool_result("c1", "a.txt"),
            ],
            max_tokens: Some(64),
            ..Default::default()
        };
        let b = body(&req);
        assert_eq!(b["systemInstruction"]["parts"][0]["text"], "be brief");
        assert_eq!(b["contents"][1]["role"], "model");
        assert_eq!(
            b["contents"][1]["parts"][0]["functionCall"]["args"]["dir"],
            "."
        );
        assert_eq!(
            b["contents"][2]["parts"][0]["functionResponse"]["name"],
            "ls"
        );
        assert_eq!(b["generationConfig"]["maxOutputTokens"], 64);
    }

    #[test]
    fn thoughts_calls_and_the_finish() {
        let mut s = State::default();
        let v = json!({"candidates": [{"content": {"parts": [
            {"text": "hmm", "thought": true},
            {"functionCall": {"name": "ls", "args": {}}}
        ]}, "finishReason": "STOP"}],
        "usageMetadata": {"promptTokenCount": 9, "candidatesTokenCount": 2, "thoughtsTokenCount": 1}});
        let [Ok(Event::Chunk(c))] = &s.parse(&v)[..] else {
            panic!("one chunk")
        };
        assert_eq!(c.reasoning.as_deref(), Some("hmm"));
        assert_eq!(c.tool_calls[0].id.as_deref(), Some("call_0"));
        assert_eq!(c.finish_reason.as_deref(), Some("tool_calls"));
        assert_eq!(
            s.usage,
            Some(Usage {
                input_tokens: 9,
                output_tokens: 3
            })
        );
    }
}
