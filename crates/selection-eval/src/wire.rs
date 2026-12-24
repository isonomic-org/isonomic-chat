// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A model server that takes chat completions, reached with `curl` so that
//! a hosted one works over TLS too.

use crate::Model;
use harness_core::Usage;
use harness_log::{ModelEvent, ModelRequest, ModelStop, Part, Role};
use serde_json::{Map, Value as Json, json};
use std::io::Write;
use std::process::{Command, Stdio};

/// How many times one request is sent before it is given up.
pub const TRIES: u32 = 3;

/// A server and how to ask it.
pub struct Server {
    /// The whole address requests go to.
    pub url: String,
    /// The model's name there.
    pub model: String,
    /// The bearer key, if it wants one. It is never put on a command line
    /// or in a report.
    pub key: Option<String>,
    /// More fields for every request, over the ones set here.
    pub extra: Map<String, Json>,
    /// The longest one reply may take, in seconds.
    pub seconds: u32,
}

fn text_of(parts: &[Part]) -> String {
    let text = parts.iter().filter_map(|p| match p {
        Part::Text { text } | Part::Context { text } | Part::Summary { text } => Some(text.clone()),
        Part::Json { value } => serde_json::to_string(value).ok(),
        _ => None,
    });
    text.collect::<Vec<_>>().join("\n\n")
}

/// `request` as chat completions take it.
pub fn body(request: &ModelRequest, model: &str) -> Json {
    let mut messages = vec![json!({"role": "system", "content": request.system})];
    for m in &request.messages {
        match m.role {
            Role::User => messages.push(json!({"role": "user", "content": text_of(&m.content)})),
            Role::Assistant => {
                let calls: Vec<Json> = m.content.iter().filter_map(|p| match p {
                    Part::ToolCall { call, tool, input } => Some(json!({
                        "id": call.as_str(),
                        "type": "function",
                        "function": {"name": tool, "arguments": serde_json::to_string(input).ok()?}
                    })),
                    _ => None,
                }).collect();
                let mut message = json!({"role": "assistant", "content": text_of(&m.content)});
                if !calls.is_empty() {
                    message["tool_calls"] = Json::Array(calls);
                }
                messages.push(message);
            }
            Role::Tool => {
                for p in &m.content {
                    if let Part::ToolResult { call, content, .. } = p {
                        let content = text_of(content);
                        messages.push(
                            json!({"role": "tool", "tool_call_id": call.as_str(), "content": content}),
                        );
                    }
                }
            }
        }
    }
    let tools: Vec<Json> = request
        .tools
        .iter()
        .map(|t| {
            json!({"type": "function", "function": {
                "name": t.name, "description": t.description, "parameters": t.input_schema,
            }})
        })
        .collect();
    json!({
        "model": model,
        "messages": messages,
        "tools": tools,
        "max_tokens": request.params.max_output_tokens,
        "stream": false,
    })
}

/// A reply as the events the loop takes.
pub fn events(answer: &Json) -> Result<Vec<ModelEvent>, String> {
    let choice = answer
        .pointer("/choices/0")
        .ok_or("a reply with no choice")?;
    let message = &choice["message"];
    let mut out = Vec::new();
    if let Some(text) = message["content"].as_str().filter(|t| !t.is_empty()) {
        out.push(ModelEvent::Text(text.into()));
    }
    let calls = message["tool_calls"].as_array();
    for c in calls.into_iter().flatten() {
        out.push(ModelEvent::ToolCall {
            tool: c["function"]["name"].as_str().unwrap_or_default().into(),
            input: match &c["function"]["arguments"] {
                Json::String(raw) => raw.clone(),
                Json::Null => "{}".into(),
                object => object.to_string(),
            },
        });
    }
    let called = calls.is_some_and(|c| !c.is_empty());
    let stop = match choice["finish_reason"].as_str() {
        _ if called => ModelStop::ToolUse,
        Some("length") => ModelStop::MaxTokens,
        _ => ModelStop::End,
    };
    let count = |key: &str| answer["usage"][key].as_u64().unwrap_or(0);
    out.push(ModelEvent::Done {
        stop,
        usage: Usage {
            input_tokens: count("prompt_tokens"),
            output_tokens: count("completion_tokens"),
            ..Usage::default()
        },
    });
    Ok(out)
}

impl Server {
    fn post(&self, body: &Json) -> Result<Json, String> {
        let file = std::env::temp_dir().join(format!("selection-eval-{}.json", std::process::id()));
        std::fs::write(&file, body.to_string()).map_err(|e| e.to_string())?;
        // The key goes in by standard input, where no process list shows it.
        let mut config = format!(
            "url = {:?}\nheader = \"Content-Type: application/json\"\ndata-binary = {:?}\n",
            self.url,
            format!("@{}", file.display())
        );
        if let Some(key) = &self.key {
            config.push_str(&format!(
                "header = {:?}\n",
                format!("Authorization: Bearer {key}")
            ));
        }
        let mut child = Command::new("curl")
            .args([
                "--silent",
                "--show-error",
                "--fail-with-body",
                "--config",
                "-",
            ])
            .args(["--max-time", &self.seconds.to_string()])
            .args(["--retry", &(TRIES - 1).to_string(), "--retry-delay", "5"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("curl: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(config.as_bytes())
                .map_err(|e| format!("curl: {e}"))?;
        }
        let out = child.wait_with_output().map_err(|e| format!("curl: {e}"))?;
        let _ = std::fs::remove_file(&file);
        let said = String::from_utf8_lossy(&out.stdout);
        if !out.status.success() {
            let said: String = said.chars().take(300).collect();
            let error = String::from_utf8_lossy(&out.stderr);
            return Err(format!("the server: {} {said}", error.trim()));
        }
        serde_json::from_str(&said).map_err(|e| format!("a reply that is not JSON: {e}"))
    }
}

impl Model for Server {
    fn reply(&mut self, request: &ModelRequest) -> Result<Vec<ModelEvent>, String> {
        let mut body = body(request, &self.model);
        if let Some(fields) = body.as_object_mut() {
            fields.extend(self.extra.clone());
        }
        events(&self.post(&body)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reply_with_calls_is_a_step_of_tools() {
        let answer = json!({"choices": [{"finish_reason": "stop", "message": {
            "content": "", "tool_calls": [{"function": {"name": "now", "arguments": {"a": 1}}}]
        }}], "usage": {"prompt_tokens": 9, "completion_tokens": 2}});
        let events = events(&answer).unwrap();
        assert!(
            matches!(&events[0], ModelEvent::ToolCall { tool, input } if tool == "now" && input == r#"{"a":1}"#)
        );
        assert!(
            matches!(&events[1], ModelEvent::Done { stop: ModelStop::ToolUse, usage } if usage.input_tokens == 9)
        );
        assert!(super::events(&json!({"error": "no"})).is_err());
    }
}
