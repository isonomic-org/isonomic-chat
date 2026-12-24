// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a story is written in: inputs in short form, and a session's log
//! as a list of what happened, filled in to the events the host records.
//!
//! Short forms of an input: `"$show_table"` is the valid example of that
//! component; `{"$of": "show_table", "with": {..}, "without": [..]}` is
//! that example changed; `{"$x": [n, "a"]}` is a string repeated and
//! `{"$n": [n, item]}` a list of `n` items, `#` in one being its number.

use conversation_model::schema::SessionEvent;
use serde_json::{Map, Value, json};

/// The valid example of each component.
const INPUTS: &str = include_str!("inputs.json");

/// An input with its short forms written out.
pub fn full(value: &Value) -> Value {
    match value {
        Value::String(text) if text.starts_with("$ask_") || text.starts_with("$show_") => {
            example(&text[1..])
        }
        Value::Array(items) => items.iter().map(full).collect(),
        Value::Object(map) => short(map).unwrap_or_else(|| {
            Value::Object(map.iter().map(|(k, v)| (k.clone(), full(v))).collect())
        }),
        other => other.clone(),
    }
}

fn example(name: &str) -> Value {
    let all: Value = serde_json::from_str(INPUTS).expect("inputs.json");
    all.get(name)
        .cloned()
        .unwrap_or_else(|| panic!("no example of {name}"))
}

fn short(map: &Map<String, Value>) -> Option<Value> {
    if let Some(of) = map.get("$x") {
        let count = of[0].as_u64()? as usize;
        return Some(Value::String(of[1].as_str()?.repeat(count)));
    }
    if let Some(of) = map.get("$n") {
        let count = of[0].as_u64()?;
        return Some((0..count).map(|n| numbered(&full(&of[1]), n)).collect());
    }
    let mut input = example(map.get("$of")?.as_str()?);
    let fields = input.as_object_mut()?;
    for name in map
        .get("without")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        fields.remove(name.as_str()?);
    }
    for (name, value) in map
        .get("with")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        fields.insert(name.clone(), full(value));
    }
    Some(input)
}

fn numbered(value: &Value, n: u64) -> Value {
    match value {
        Value::String(text) => Value::String(text.replace('#', &n.to_string())),
        Value::Array(items) => items.iter().map(|item| numbered(item, n)).collect(),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), numbered(v, n)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The session every written log is of.
pub const SESSION: &str = "ses_story";

/// A log written from a story's list of what happened. Each entry is a
/// short form (an array led by its name) or an event as it is recorded.
#[derive(Default)]
pub struct Log {
    events: Vec<Value>,
    turn: u32,
}

impl Log {
    pub fn read(entries: &Value) -> Result<Vec<SessionEvent>, String> {
        let mut log = Log::default();
        for entry in entries.as_array().ok_or("a log is a list")? {
            log.entry(entry)?;
        }
        log.events
            .into_iter()
            .map(|event| serde_json::from_value(event.clone()).map_err(|e| format!("{event}: {e}")))
            .collect()
    }

    fn push(&mut self, mut event: Value, step: bool) {
        let seq = self.events.len() as u64 + 1;
        let fields = event.as_object_mut().expect("an event is an object");
        fields.insert("session".into(), SESSION.into());
        fields.insert("seq".into(), seq.into());
        fields.insert("at".into(), (1_000 + seq * 10).into());
        fields.insert("turn".into(), format!("trn_{}", self.turn).into());
        if step {
            fields.insert("step".into(), format!("stp_{}", self.turn).into());
        }
        self.events.push(event);
    }

    fn entry(&mut self, entry: &Value) -> Result<(), String> {
        let Some(parts) = entry.as_array() else {
            self.push(full(entry), entry.get("whole_turn").is_none());
            return Ok(());
        };
        let word = |n: usize| parts.get(n).and_then(Value::as_str).unwrap_or_default();
        let more = |n: usize| parts.get(n).map(full).unwrap_or(json!({}));
        match word(0) {
            "prompt" => {
                self.turn += 1;
                self.push(json!({"type": "turn.start", "cause": "user"}), false);
                let content = json!([{"type": "text", "text": word(1)}]);
                self.push(json!({"type": "user", "content": content}), false);
                self.push(
                    json!({"type": "step.start", "purpose": "reply", "model": "test",
                        "params": {"max_output_tokens": 1024, "reasoning": "off"}}),
                    true,
                );
            }
            "call" => self.push(
                json!({"type": "tool.call", "call": word(1), "tool": word(2), "kind": word(3),
                    "input": more(4)}),
                true,
            ),
            "result" => self.push(
                with(
                    json!({"type": "tool.result", "call": word(1), "outcome": word(2),
                        "content": [{"type": "text", "text": "Done."}]}),
                    more(3),
                ),
                true,
            ),
            "gate" => self.push(
                with(
                    json!({"type": "approval.request", "approval": word(1), "call": word(2),
                        "summary": "Send the note", "rule": "acts_outward",
                        "effects": ["acts_outward"]}),
                    more(3),
                ),
                true,
            ),
            "decided" => self.push(
                json!({"type": "approval.decision", "approval": word(1), "decision": word(2),
                    "basis": word(3), "by": {"scope": "shell"}}),
                true,
            ),
            "say" => self.push(
                json!({"type": "assistant", "stop": "end", "stream": [],
                    "content": [{"type": "text", "text": word(1)}]}),
                true,
            ),
            "end" => {
                self.push(
                    json!({"type": "step.end", "outcome": "complete", "duration_ms": 10,
                        "usage": {"input_tokens": 1, "output_tokens": 1}}),
                    true,
                );
                let end = json!({"type": "turn.end", "stop": word(1), "steps": 1,
                    "duration_ms": 20, "usage": {"input_tokens": 1, "output_tokens": 1}});
                self.push(with(end, more(2)), false);
            }
            other => return Err(format!("a log has no {other:?}")),
        }
        Ok(())
    }
}

/// `value` with the fields of `more` added or replaced.
fn with(mut value: Value, more: Value) -> Value {
    if let (Some(fields), Value::Object(more)) = (value.as_object_mut(), more) {
        fields.extend(more);
    }
    value
}

/// A recorded session, an event a line, as the engine wrote it.
pub fn recording(name: &str) -> Result<Vec<SessionEvent>, String> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/stories/recordings");
    let text = std::fs::read_to_string(format!("{folder}/{name}.jsonl"))
        .map_err(|e| format!("{name}: {e}"))?;
    text.lines()
        .map(|line| {
            let mut event: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
            event["session"] = SESSION.into();
            serde_json::from_value(event).map_err(|e| format!("{name}: {e}"))
        })
        .collect()
}
