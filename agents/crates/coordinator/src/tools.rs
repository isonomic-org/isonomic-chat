// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The coordinator preset's tools, as data for the harness preset request.
//! The engine registers them on the coordinator's harness session and maps
//! each call onto [`crate::Coordinator`]; approvals and policy stay the
//! harness's.

use serde::Serialize;
use serde_json::{Value, json};

/// One tool: its name, what it is for, and the JSON schema of its input.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
}

pub const SPAWN_WORKER: &str = "spawn_worker";
pub const MESSAGE_WORKER: &str = "message_worker";
pub const WORKER_STATUS: &str = "worker_status";
pub const REPOSITORY_STATUS: &str = "repository_status";
pub const REPORT: &str = "report";

/// Every tool of the coordinator preset.
pub fn definitions() -> Vec<ToolDef> {
    vec![
        ToolDef {
            name: SPAWN_WORKER,
            description: "Delegate a task to a new worker in its own cell. It starts once \
                          the tasks it waits for are done.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "id": {"type": "string", "description": "A short id, unique in the project."},
                    "brief": {"type": "string", "description": "What the worker should do and how to tell it is done."},
                    "repositories": {"type": "array", "items": {"type": "string"}, "description": "Repository URLs the worker needs."},
                    "placement": {"type": "string", "enum": ["local", "remote"], "default": "local"},
                    "after": {"type": "array", "items": {"type": "string"}, "description": "Ids of tasks that must finish first."}
                },
                "required": ["id", "brief"],
                "additionalProperties": false
            }),
        },
        ToolDef {
            name: MESSAGE_WORKER,
            description: "Send a message to one running worker, or to all of them.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "task": {"type": "string", "description": "The task id; leave out to reach every running worker."},
                    "text": {"type": "string"}
                },
                "required": ["text"],
                "additionalProperties": false
            }),
        },
        ToolDef {
            name: WORKER_STATUS,
            description: "List the project's tasks with their state: queued, starting, \
                          running in a cell, waiting, done or failed.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "task": {"type": "string", "description": "Only this task."}
                },
                "additionalProperties": false
            }),
        },
        ToolDef {
            name: REPOSITORY_STATUS,
            description: "Read a project repository's branches, open changes and recent commits.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "repository": {"type": "string", "description": "The repository URL."},
                    "branch": {"type": "string"}
                },
                "required": ["repository"],
                "additionalProperties": false
            }),
        },
        ToolDef {
            name: REPORT,
            description: "Post an update to the project's thread for the person.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "text": {"type": "string"},
                    "tasks": {"type": "array", "items": {"type": "string"}, "description": "Tasks the update is about."}
                },
                "required": ["text"],
                "additionalProperties": false
            }),
        },
    ]
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    const TYPES: [&str; 6] = ["string", "array", "object", "boolean", "integer", "number"];

    fn check_property(name: &str, p: &Value) {
        let ty = p["type"]
            .as_str()
            .unwrap_or_else(|| panic!("{name}: no type"));
        assert!(TYPES.contains(&ty), "{name}: unknown type {ty}");
        if ty == "array" {
            check_property(name, &p["items"]);
        }
        if let Some(values) = p.get("enum") {
            assert!(
                values.as_array().is_some_and(|v| !v.is_empty()),
                "{name}: empty enum"
            );
        }
    }

    #[test]
    fn definitions_are_valid_object_schemas() {
        let defs = definitions();
        let names: BTreeSet<_> = defs.iter().map(|d| d.name).collect();
        assert_eq!(
            names,
            BTreeSet::from([
                SPAWN_WORKER,
                MESSAGE_WORKER,
                WORKER_STATUS,
                REPOSITORY_STATUS,
                REPORT
            ])
        );
        for d in &defs {
            assert!(!d.description.is_empty());
            let s = &d.input_schema;
            assert_eq!(s["type"], "object", "{}", d.name);
            assert_eq!(s["additionalProperties"], false, "{}", d.name);
            let props = s["properties"].as_object().expect("properties");
            for (name, p) in props {
                check_property(name, p);
            }
            for r in s
                .get("required")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let r = r.as_str().expect("required names are strings");
                assert!(
                    props.contains_key(r),
                    "{}: {r} is required but not defined",
                    d.name
                );
            }
        }
    }
}
