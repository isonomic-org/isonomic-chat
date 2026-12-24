// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every component of the catalog in a reply, drawn in Chat's own window.
//! What each one does is told by the kit's component stories; here only how
//! it sits in the window is looked at.

use conversation_host::{ScriptedKit, ScriptedReply, ScriptedTool};
use conversation_model::schema::{SessionEvent, Value};
use conversation_model::{CATALOG, CatalogEntry, ComponentKind};
use serde_json::json;

use crate::scene::Scene;
use crate::scenes;
use crate::states::{State, World, state};

/// One valid input of each component, shared with the kit's stories.
const INPUTS: &str = include_str!("../../../conversation-ui/tests/stories/inputs.json");

pub fn all() -> Vec<State> {
    CATALOG.iter().map(part).collect()
}

fn part(entry: &'static CatalogEntry) -> State {
    let id = format!("component.{}", entry.id);
    if entry.id == "unknown_content" {
        return state(id, World::Log(unknown_log), |scene| {
            scene.shell(|shell, window, cx| {
                let first = shell.sessions()[0].id.clone();
                shell.open_session(first, window, cx)
            })
        });
    }
    state(id, World::Live(|_| {}), move |scene| show(scene, entry))
}

fn show(scene: &mut Scene, entry: &CatalogEntry) {
    let reply = |text: &str| ScriptedReply::text(text).with_title("The plan for the autumn");
    let with = |tool| reply("Here is what I found.").with_tool(tool);
    let reply = match (entry.kind, entry.id) {
        (ComponentKind::Display, id) => with(ScriptedTool::display(id, input(id))),
        (ComponentKind::Ask, "ask_user") => with(ScriptedTool::question(
            "Which tent should I book?",
            &[("kite", "The Kite"), ("dune", "The Dune")],
        )),
        (ComponentKind::Ask, id) => with(ScriptedTool::ask_tool(id, input(id))),
        (ComponentKind::ToolRow, id) => {
            let path = Value::object([("path", Value::from("Notes/autumn/plan.md"))]);
            with(ScriptedTool::new(id, path, "Done."))
        }
        (_, "tool_call") => {
            let place = Value::object([("place", Value::from("Lisbon"))]);
            with(ScriptedTool::new(
                "weather_lookup",
                place,
                "Clear, 18 degrees.",
            ))
        }
        (_, "approval_card") => with(send_note()),
        (_, "permission_prompt") => with(
            send_note().kit(ScriptedKit {
                scope: "Notes".into(),
                preview: serde_json::from_value(json!([["Path", "Notes/autumn/plan.md"]]))
                    .expect("a preview"),
                reversible: false,
                remember: None,
            }),
        ),
        (_, "thought") => return scenes::thinking(scene),
        (_, "run_status") => return scenes::streaming(scene),
        (_, "compaction") => return scenes::thread(scene),
        (_, "markdown") => reply(MARKDOWN),
        (_, "refusal") => ScriptedReply::refusal("I can't help with that."),
        (_, other) => panic!("nothing shows {other}"),
    };
    scene.host().script(reply);
    scene.send("What is left to do before the autumn?");
    scene.host().finish();
    scene.settle();
}

fn send_note() -> ScriptedTool {
    let to = Value::object([("to", Value::from("Sam"))]);
    ScriptedTool::new("send_note", to, "Sent.").asking("Send the note")
}

fn input(id: &str) -> Value {
    let all: serde_json::Value = serde_json::from_str(INPUTS).expect("inputs.json");
    serde_json::from_value(all[id].clone()).expect("a value")
}

/// A session with an event this build does not know.
fn unknown_log() -> Vec<SessionEvent> {
    let text = |text: &str| json!([{"type": "text", "text": text}]);
    let events = [
        json!({"type": "turn.start", "cause": "user"}),
        json!({"type": "user", "content": text("What is left to do?")}),
        json!({"type": "someday", "x": 1}),
        json!({"type": "turn.end", "stop": "done", "steps": 1, "duration_ms": 20,
            "usage": {"input_tokens": 1, "output_tokens": 1}}),
    ];
    let numbered = events.into_iter().zip(1..).map(|(mut event, seq)| {
        let fields = event.as_object_mut().expect("an event is an object");
        for (name, value) in [
            ("session", json!("ses_story")),
            ("seq", json!(seq)),
            ("at", json!(1_000 + seq * 10)),
            ("turn", json!("trn_1")),
        ] {
            fields.insert(name.into(), value);
        }
        serde_json::from_value(event).expect("an event")
    });
    numbered.collect()
}

const MARKDOWN: &str = "# The plan\n\nThree things are **left**, and *one* is `optional`:\n\n\
    1. Book the tent.\n2. Ask Sam about the [map](https://example.com/map).\n   - The paper one.\n\n\
    > Bring the small stove.\n\n| Item | Weight | Price |\n| --- | ---: | ---: |\n\
    | Tent | 2.4 kg | 310 |\n| Stove | 0.3 kg | 45 |\n\n```rust\nfn total(items: &[u32]) -> u32 \
    { items.iter().sum::<u32>() + a_name_long_enough_to_run_past_the_side_of_a_narrow_window(items) }\n```\n\n---\n\nThat is all.";
