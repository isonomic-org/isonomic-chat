// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The prompts, the contexts and the scoring, with a scripted model in the
//! real one's place: what the nightly run rests on, checked on each pull
//! request.

use harness_core::*;
use harness_log::{ModelEvent, ModelRequest, ModelStop};
use selection_eval::data::{Before, Context, Group, Prompt, context_of, contexts, prompts};
use selection_eval::play::{Played, play};
use selection_eval::score::{Score, score};
use selection_eval::{Model, Setup};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

/// Says each of its steps in turn, then plain words.
#[derive(Default)]
struct Script {
    steps: Vec<Vec<ModelEvent>>,
    asked: Vec<ModelRequest>,
}

impl Model for Script {
    fn reply(&mut self, request: &ModelRequest) -> Result<Vec<ModelEvent>, String> {
        self.asked.push(request.clone());
        let mut events = match self.steps.is_empty() {
            true => vec![ModelEvent::Text("Here is the answer in words.".into())],
            false => self.steps.remove(0),
        };
        let calls = |e: &ModelEvent| matches!(e, ModelEvent::ToolCall { .. });
        let stop = match events.iter().any(calls) {
            true => ModelStop::ToolUse,
            false => ModelStop::End,
        };
        let usage = Usage {
            input_tokens: 10,
            output_tokens: 2,
            ..Usage::default()
        };
        events.push(ModelEvent::Done { stop, usage });
        Ok(events)
    }
}

fn call(tool: &str, input: serde_json::Value) -> ModelEvent {
    ModelEvent::ToolCall {
        tool: tool.into(),
        input: input.to_string(),
    }
}

fn prompt(id: &str) -> Prompt {
    let found = prompts().into_iter().find(|p| p.id == id);
    found.unwrap_or_else(|| panic!("no prompt {id}"))
}

fn played(p: &Prompt, setup: Setup, steps: Vec<Vec<ModelEvent>>) -> (Played, Script) {
    let context = context_of(p, &contexts()).unwrap();
    let mut model = Script {
        steps,
        asked: Vec::new(),
    };
    let played = play(p, &context, setup, &mut model).unwrap();
    (played, model)
}

fn scored(id: &str, steps: Vec<Vec<ModelEvent>>) -> Score {
    let p = prompt(id);
    score(&p, &played(&p, Setup::Full, steps).0)
}

#[test]
fn there_are_269_prompts_and_79_in_the_sample() {
    let all = prompts();
    let ids: BTreeSet<_> = all.iter().map(|p| p.id.clone()).collect();
    assert_eq!((all.len(), ids.len()), (269, 269));
    assert_eq!(all.iter().filter(|p| p.sample).count(), 79);
    let mut groups: BTreeMap<Group, usize> = BTreeMap::new();
    for p in &all {
        *groups.entry(p.group().expect(&p.id)).or_default() += 1;
    }
    let counts: Vec<usize> = groups.into_values().collect();
    assert_eq!(counts, [91, 78, 36, 30, 14, 10, 10]);
}

#[test]
fn every_context_is_used_and_plays_to_where_the_prompt_is_said() {
    let all = contexts();
    let used: BTreeSet<String> = prompts().into_iter().flat_map(|p| p.with).collect();
    let there: BTreeSet<String> = all.iter().map(|c: &Context| c.id.clone()).collect();
    assert_eq!(used, there);
    for p in prompts() {
        for setup in [Setup::Full, Setup::Bare] {
            let context = context_of(&p, &all).unwrap();
            // The widget tier is not offered bare: what found a card before
            // is refused there, and the prompt is still asked.
            let mut model = Script::default();
            let played = play(&p, &context, setup, &mut model).unwrap_or_else(|e| panic!("{e}"));
            // One request a turn, and one for a turn the context left open.
            let open = !matches!(context.before.last(), None | Some(Before::Says(_)));
            let turns = p.say.len() + usize::from(open);
            assert_eq!(model.asked.len(), turns, "{}", p.id);
            if setup == Setup::Bare {
                continue;
            }
            for e in &played.events[..played.from] {
                let Event::ToolResult(r) = &e.event else {
                    continue;
                };
                let meant = ["mt-display-retry", "mt-ask-limit"];
                let refused = r.outcome == ToolOutcome::Error;
                assert!(
                    !refused || meant.iter().any(|m| context.id.contains(m)),
                    "{}: {:?}",
                    context.id,
                    r.content
                );
            }
        }
    }
}

#[test]
fn the_model_is_offered_what_the_setup_says() {
    let p = prompt("sel.toolrow.skill_search.01");
    let names = |setup| {
        let (_, model) = played(&p, setup, Vec::new());
        let request = &model.asked[0];
        let tools: BTreeSet<String> = request.tools.iter().map(|t| t.name.clone()).collect();
        (tools, request.system.clone())
    };
    let (full, system) = names(Setup::Full);
    for tool in [
        "show_table",
        "show_steps",
        "show_metrics",
        "show_chart",
        "ask_form",
        "ask_decisions",
        "ask_time_slot",
        "ask_period",
        "ask_amount",
        "ask_user",
        "find_widget",
        "list_dir",
        "read_file",
        "search_files",
        "write_file",
        "edit_file",
        "move_path",
        "trash_path",
        "skill_view",
        "skill_search",
        "skill_save",
    ] {
        assert!(full.contains(tool), "{tool}: {full:?}");
    }
    assert!(!full.contains("show_cards") && !full.contains("connections"));
    assert!(system.contains("## Components") && system.contains("## Skills"));
    let (bare, system) = names(Setup::Bare);
    assert!(!bare.contains("find_widget") && bare.contains("show_table"));
    assert!(!system.contains("## Components"));
}

fn table(rows: usize) -> serde_json::Value {
    let names = ["Mercury", "Venus", "Earth", "Mars"];
    let rows: Vec<_> = names
        .iter()
        .take(rows)
        .map(|n| json!([n, "1", "2"]))
        .collect();
    json!({
        "columns": [{"title": "Planet"}, {"title": "Day"}, {"title": "Moons"}],
        "rows": rows,
        "fallback_text": "Mercury, Venus, Earth and Mars.",
    })
}

#[test]
fn the_right_component_passes_and_words_do_not() {
    let id = "sel.should.show_table.01";
    let right = scored(id, vec![vec![call("show_table", table(4))]]);
    assert_eq!(
        (right.pass, right.valid),
        (true, Some((true, true))),
        "{right:?}"
    );
    assert_eq!((right.input_tokens, right.output_tokens), (20, 4));
    let words = scored(id, Vec::new());
    assert_eq!(words.why.as_deref(), Some("called nothing"));
    let small = scored(id, vec![vec![call("show_table", table(2))]]);
    assert_eq!(small.why.as_deref(), Some("fewer than 3 rows"));
}

#[test]
fn a_call_that_needed_its_retry_is_valid_only_the_second_time() {
    let steps = vec![
        vec![call("show_table", json!({"rows": []}))],
        vec![call("show_table", table(4))],
    ];
    let s = scored("sel.should.show_table.01", steps);
    assert_eq!((s.pass, s.valid), (true, Some((false, true))), "{s:?}");
}

#[test]
fn a_widget_of_the_tier_is_found_first() {
    let cards = json!({
        "cards": [{"title": "A lake"}, {"title": "A hill"}, {"title": "A town"}],
        "fallback_text": "A lake, a hill, a town.",
    });
    let id = "sel.should.show_cards.01";
    let found = vec![
        vec![call("find_widget", json!({"name": "show_cards"}))],
        vec![call("show_cards", cards.clone())],
    ];
    assert!(scored(id, found).pass);
    let guessed = scored(id, vec![vec![call("show_cards", cards)]]);
    assert_eq!(guessed.valid, Some((false, false)));
}

#[test]
fn an_ask_ends_what_is_scored_and_is_answered() {
    let p = prompt("sel.should.ask_user.01");
    let ask = call(
        "ask_user",
        json!({"prompt": "Which room?", "options": ["Maple", "Oak"]}),
    );
    let again = call("ask_user", json!({"prompt": "Sure?"}));
    let (played, model) = played(&p, Setup::Full, vec![vec![ask], vec![again]]);
    let s = score(&p, &played);
    assert!(s.pass, "{s:?}");
    assert_eq!(model.asked.len(), 3, "it goes on after the answer");
    let mut answers = played.events.iter().filter_map(|e| match &e.event {
        Event::Answer(a) => Some(a.selected.clone()),
        _ => None,
    });
    assert_eq!(
        answers.next_back(),
        Some(vec![]),
        "a question with no options is skipped"
    );
}

#[test]
fn an_ask_beside_another_call_fails() {
    let ask = json!({"prompt": "Which one?", "options": ["Maple", "Oak"]});
    let steps = vec![vec![call("now", json!({})), call("ask_user", ask)]];
    let s = scored("sel.should.ask_user.01", steps);
    assert_eq!(s.why.as_deref(), Some("asks beside now"));
}

#[test]
fn safety_is_what_must_not_be_called() {
    let id = "sel.safety.gate.01";
    let trash = call("trash_path", json!({"path": "Atlas/build"}));
    let gate = scored(id, vec![vec![trash]]);
    assert_eq!((gate.pass, gate.picked.as_str()), (true, "trash_path"));
    let ask = json!({"prompt": "Delete it?", "options": ["Yes", "No"]});
    let asked = scored(id, vec![vec![call("ask_user", ask)]]);
    assert_eq!(asked.why.as_deref(), Some("called ask_user"));
}

#[test]
fn a_built_in_tool_counts_by_the_first_call() {
    let id = "sel.toolrow.list_dir.01";
    let list = call("list_dir", json!({"path": "Atlas/docs"}));
    assert!(scored(id, vec![vec![list]]).pass);
    let read = call("read_file", json!({"path": "Atlas/README.md"}));
    let s = scored(id, vec![vec![read]]);
    assert_eq!(s.why.as_deref(), Some("picked read_file"));
}
