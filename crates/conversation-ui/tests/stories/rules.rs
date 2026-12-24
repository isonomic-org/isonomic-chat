// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What holds for every component at once, whatever it is given and in
//! whatever order things happen.

use super::log::Log;
use super::made::{Dice, made, spoiled};
use super::stage::{Stage, value};
use super::{steps, stories};
use conversation_model::schema::ask::{self, ASK_SPECS};
use conversation_model::schema::display::{self, DISPLAY_SPECS};
use conversation_model::schema::{CallId, DisplayOutcome, QuestionId, ToolOutcome};
use conversation_model::{
    Ask, AskState, CATALOG, ComponentKind, Placement, Thread, Update, Zone, Zones, partial_input,
    resolve,
};
use conversation_ui::{AskRegistry, Shown, WidgetRegistry};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use ui::TestAppContext;

/// Every component's name with its schema.
fn schemas() -> Vec<(&'static str, Value)> {
    let read = |schema: &str| serde_json::from_str(schema).expect("a schema");
    let shows = DISPLAY_SPECS.iter().map(|s| (s.name, read(s.schema)));
    let asks = ASK_SPECS.iter().map(|s| (s.name, read(s.schema)));
    shows.chain(asks).collect()
}

/// Why the engine's own rules refuse an input, if they do.
fn refused(name: &str, input: &Value) -> Option<String> {
    match display::display_spec(name) {
        Some(_) => display::validate(name, &value(input))
            .err()
            .map(|e| e.reason),
        None => ask::validate(name, &value(input)).err().map(|e| e.reason),
    }
}

#[test]
fn the_catalog_and_the_specs_hold_the_same_shows_and_asks() {
    let of = |kind| {
        let entries = CATALOG.iter().filter(move |entry| entry.kind == kind);
        entries.map(|entry| entry.id).collect::<BTreeSet<_>>()
    };
    let shows = DISPLAY_SPECS.iter().map(|spec| spec.name).collect();
    assert_eq!(of(ComponentKind::Display), shows);
    let mut asks: BTreeSet<_> = ASK_SPECS.iter().map(|spec| spec.name).collect();
    // The engine's own question.
    asks.insert("ask_user");
    assert_eq!(of(ComponentKind::Ask), asks);
}

#[test]
fn every_placement_resolves_the_same_way_in_every_layout() {
    let placements = [
        Placement::INLINE,
        Placement::SHELF,
        Placement::DOCK,
        Placement::GATE,
        Placement::PANEL,
    ];
    for bits in 0..1_u32 << Zone::ALL.len() {
        let has = |n: usize| bits & (1 << n) != 0;
        let zones = Zone::ALL.iter().enumerate().filter(|(n, _)| has(*n));
        let zones = zones.fold(Zones::NONE, |zones, (_, zone)| zones.with(*zone));
        for placement in &placements {
            let Some(at) = resolve(placement, zones) else {
                assert!(!zones.has(placement.default), "{placement:?} in {zones:?}");
                assert!(!zones.has(Zone::Inline), "{placement:?} in {zones:?}");
                continue;
            };
            assert!(zones.has(at.zone), "{placement:?} in {zones:?}");
            assert!(at.zone != Zone::Modal, "{placement:?} in {zones:?}");
            if zones.has(placement.default) {
                assert_eq!(at.zone, placement.default);
            }
            let pointer = placement.blocks && at.zone != Zone::Dock;
            assert_eq!(at.pointer, pointer, "{placement:?} in {zones:?}");
        }
    }
}

/// Whether `part` is `whole` as far as it was written.
fn starts(part: &Value, whole: &Value) -> bool {
    match (part, whole) {
        (Value::String(part), Value::String(whole)) => whole.starts_with(part.as_str()),
        (Value::Array(part), Value::Array(whole)) => {
            part.len() <= whole.len() && part.iter().zip(whole).all(|(p, w)| starts(p, w))
        }
        (Value::Object(part), Value::Object(whole)) => part
            .iter()
            .all(|(key, value)| whole.get(key).is_some_and(|w| starts(value, w))),
        _ => part == whole,
    }
}

#[test]
fn every_prefix_of_an_input_reads_without_failing() {
    let mut dice = Dice::new(7);
    for (name, schema) in schemas() {
        for _ in 0..12 {
            let input = made(&schema, &mut dice);
            let raw = input.to_string();
            for (end, _) in raw.char_indices() {
                let Some(read) = partial_input(&raw[..end]) else {
                    continue;
                };
                let read = serde_json::to_value(&read).expect("json");
                assert!(starts(&read, &input), "{name}: {} as {read}", &raw[..end]);
            }
            assert_eq!(partial_input(&raw), Some(value(&input)), "{name}: {raw}");
        }
    }
}

/// An ask as its call opens it.
fn asked(name: &str, input: &Value) -> Ask {
    Ask {
        id: QuestionId::new("c1"),
        call: Some(CallId::new("c1")),
        tool: Some(name.to_owned()),
        input: value(input),
        prompt: String::new(),
        choices: Vec::new(),
        multiple: false,
        free_text: false,
        state: AskState::Open,
        no_answer: None,
    }
}

#[test]
fn every_valid_input_is_drawn_and_every_other_refused_with_a_reason() {
    let (widgets, asks) = (WidgetRegistry::standard(), AskRegistry::standard());
    let log = json!([
        ["prompt", "Go"],
        ["call", "c1", "show_table", "display", {}]
    ]);
    let mut call = read(&log).turns()[0].tools[0].clone();
    call.outcome = Some(ToolOutcome::Ok);
    call.display = Some(DisplayOutcome::Shown);
    let mut dice = Dice::new(11);
    for (name, schema) in schemas() {
        let mut valid = 0;
        for _ in 0..200 {
            let mut input = made(&schema, &mut dice);
            // Its dates are days of a calendar, which a schema cannot say.
            for (field, day) in [("today", "10"), ("earliest", "01"), ("latest", "20")] {
                if name == "ask_period" && !input[field].is_null() {
                    input[field] = json!(format!("2026-12-{day}"));
                }
            }
            if refused(name, &input).is_none() {
                valid += 1;
                let drawn = if display::display_spec(name).is_some() {
                    call.tool = name.to_owned();
                    call.input = value(&input);
                    widgets.resolve(&call) == Shown::Widget(name.to_owned())
                } else {
                    asks.binding(&asked(name, &input)).is_some()
                };
                assert!(drawn, "{name} is valid and not drawn: {input}");
            }
            let (input, field) = spoiled(&schema, input, &mut dice);
            let why = refused(name, &input).unwrap_or_else(|| panic!("{name} took {input}"));
            assert!(why.contains(&field), "{name}: {why:?} names no {field}");
            assert!(why.chars().count() <= 300, "{name}: {why:?}");
        }
        assert!(valid > 0, "{name}: no valid input was made");
    }
}

/// A log's conversation, folded.
fn read(log: &Value) -> Thread {
    let mut thread = Thread::default();
    for event in Log::read(log).expect("a log") {
        thread.apply(&Update::Event(Box::new(event)));
    }
    thread
}

#[test]
fn no_order_of_events_answers_twice_or_allows_undecided() {
    let question = json!({"type": "question", "question": "q1", "call": "c2", "prompt": "Which?",
        "options": [{"id": "a", "label": "A"}, {"id": "b", "label": "B"}]});
    let answer = |id: &str| {
        json!({"type": "answer", "question": "q1", "selected": [id],
        "by": {"scope": "shell"}})
    };
    let events = [
        json!(["call", "c1", "send_note", "engine", {"to": "Sam"}]),
        json!(["gate", "g1", "c1"]),
        json!(["decided", "g1", "deny", "user"]),
        json!(["result", "c1", "denied"]),
        json!(["call", "c2", "ask_user", "engine", {"prompt": "Which?"}]),
        question,
        answer("a"),
        json!(["result", "c2", "timeout"]),
        json!(["call", "c3", "ask_amount", "client", "$ask_amount"]),
        json!(["result", "c3", "ok"]),
        json!(["say", "Done."]),
    ];
    let mut dice = Dice::new(3);
    for round in 0..600 {
        let mut order = events.to_vec();
        dice.shuffle(&mut order);
        // Some never come, and some come again.
        order.truncate(events.len() - dice.roll(4));
        let again = order[dice.roll(order.len())].clone();
        order.push(again);
        let mut log = vec![json!(["prompt", "Go"])];
        let mut settled: Vec<(QuestionId, AskState)> = Vec::new();
        for event in order {
            log.push(event);
            let thread = read(&Value::Array(log.clone()));
            let turn = &thread.turns()[0];
            let none = turn.approvals.iter().all(|approval| !approval.allowed());
            assert!(none, "round {round}: nobody allowed it: {log:?}");
            for (id, state) in &settled {
                let now = turn.asks.iter().find(|ask| ask.id == *id);
                let now = now.map(|ask| &ask.state);
                assert_eq!(now, Some(state), "round {round}: {log:?}");
            }
            for ask in turn.asks.iter().filter(|ask| !ask.is_open()) {
                if !settled.iter().any(|(id, _)| *id == ask.id) {
                    settled.push((ask.id.clone(), ask.state.clone()));
                }
            }
        }
    }
}

/// Everything drawn, in words and in places.
fn drawn(stage: &Stage, cx: &mut TestAppContext) -> String {
    let words = stage.words(cx, "window").expect("the window");
    without_running_time(&format!("{words}\n{}", stage.places(cx)))
}

/// A call still running says how long it has run by the real clock, which is
/// no part of the log: two reads of one log may differ there and nowhere else.
fn without_running_time(drawn: &str) -> String {
    let mut parts = drawn.split("running, ");
    let mut same = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let end = part.find(['"', '\n']).unwrap_or(part.len());
        same.push_str("running, ");
        same.push_str(&part[end..]);
    }
    same
}

#[ui::test]
fn a_log_read_twice_draws_the_same_twice(cx: &mut TestAppContext) {
    let mut entries = BTreeSet::new();
    for story in stories() {
        let entry = story.id.split('.').nth(1).unwrap_or_default().to_owned();
        let Some(log) = story.steps.iter().find(|step| step[0] == "log") else {
            continue;
        };
        if !entries.insert(entry) {
            continue;
        }
        let [first, second] = [(); 2].map(|()| {
            let mut stage = Stage::new(cx);
            steps::run(&mut stage, cx, log).expect("the log opens");
            let drawn = drawn(&stage, cx);
            stage.close(cx);
            drawn
        });
        assert_eq!(first, second, "{}", story.id);
    }
    assert!(entries.len() > 20, "only {entries:?}");
}

#[ui::test]
fn two_conversations_each_keep_their_own_ask(cx: &mut TestAppContext) {
    let mut first = Stage::new(cx);
    let mut second = first.beside(cx);
    let mut play = |stage: &mut Stage, story: Value| {
        for step in story.as_array().expect("steps") {
            steps::run(stage, cx, step).unwrap_or_else(|why| panic!("{step}: {why}"));
        }
    };
    let asks = |tool: &str| {
        let ask = json!(["ask", tool, format!("${tool}")]);
        json!([
            ["reply", "Done.", [ask]],
            ["send", "Go"],
            ["is", "ask", 0, "Open"]
        ])
    };
    play(&mut first, asks("ask_amount"));
    play(&mut second, asks("ask_time_slot"));
    play(
        &mut first,
        json!([
            ["answer", "skip"],
            ["is", "ask", 0, "Skipped"],
            ["hides", "ask-card"]
        ]),
    );
    play(
        &mut second,
        json!([
            ["is", "ask", 0, "Open"],
            ["shows", "ask-card"],
            ["one_answer"]
        ]),
    );
}
