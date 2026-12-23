// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A plain answer to an ask the model opened, as a willing person would
//! give it, so that the log goes on to what the model does with it.

use harness_core::{Value, ask};
use serde_json::{Map, Value as Json, json};

/// What the app returns for a call of `tool`: an answer its schema takes,
/// or, for a call no plain answer fits, that the person skipped it.
pub fn to(tool: &str, input: &Value) -> Value {
    let input = serde_json::to_value(input).unwrap_or(Json::Null);
    let answer = json!({"answered": true, "values": values(tool, &input)});
    let answer: Option<Value> = serde_json::from_value(answer).ok();
    answer
        .filter(|a| ask::validate_answer(tool, a).is_ok())
        .unwrap_or_else(skipped)
}

fn skipped() -> Value {
    Value::object([
        ("answered", Value::Bool(false)),
        ("reason", Value::from("skipped")),
    ])
}

fn values(tool: &str, input: &Json) -> Json {
    let items = |key: &str| input[key].as_array().cloned().unwrap_or_default();
    match tool {
        "ask_form" => {
            let one = |f: Json| {
                let value = match f["kind"].as_str() {
                    Some("email") => json!("robin@example.com"),
                    Some("number") => json!(3),
                    Some("checkbox") => json!(true),
                    Some("select" | "choice") => f["options"][0].clone(),
                    _ => json!("Robin"),
                };
                Some((f["name"].as_str()?.to_owned(), value))
            };
            Json::Object(items("fields").into_iter().filter_map(one).collect())
        }
        "ask_decisions" => {
            let one = |d: Json| Some((d["id"].as_str()?.to_owned(), json!("primary")));
            let all: Map<_, _> = items("decisions").into_iter().filter_map(one).collect();
            Json::Object(all)
        }
        "ask_time_slot" => {
            let hour = |key: &str| input[key].as_u64().unwrap_or(9);
            let step = input["step_minutes"].as_u64().unwrap_or(30).max(5) as usize;
            let booked = items("booked_minutes");
            let mut starts = (hour("first_hour") * 60..hour("last_hour") * 60).step_by(step);
            let free = starts.find(|m| !booked.contains(&json!(m)));
            json!({"start_minutes": free})
        }
        "ask_period" => json!({"start": "2027-01-04", "end": "2027-01-08"}),
        "ask_amount" => json!({"value": input["min"].clone()}),
        "ask_review" => json!({"decision": "approve"}),
        _ => Json::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ask_gets_an_answer_its_schema_takes() {
        let calls = [
            (
                "ask_form",
                json!({"fields": [{"name": "city", "kind": "text"}, {"name": "size", "kind": "select", "options": ["S"]}]}),
            ),
            ("ask_decisions", json!({"decisions": [{"id": "a"}]})),
            (
                "ask_time_slot",
                json!({"first_hour": 9, "last_hour": 12, "step_minutes": 30, "booked_minutes": [540]}),
            ),
            ("ask_period", json!({})),
            ("ask_amount", json!({"min": 5})),
            ("ask_review", json!({"draft": "Yes."})),
        ];
        for (tool, input) in calls {
            let input: Value = serde_json::from_value(input).unwrap();
            let answer = to(tool, &input);
            assert_eq!(answer.get("answered"), Some(&Value::Bool(true)), "{tool}");
        }
        assert_eq!(to("ask_amount", &Value::Null), skipped());
    }
}
