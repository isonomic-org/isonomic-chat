// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The app's ask tools against the harness's recorded `asks` fixture: each
//! call opens an ask on its turn, and only an answer the person gave reads
//! as given.

use conversation_model::schema::Value;
use conversation_model::{AskState, Thread};
use harness_testkit::fixtures;

fn thread() -> Thread {
    let fixture = fixtures::by_name("asks").expect("the asks fixture");
    let first = fixture.events[0].session.clone();
    let events: Vec<_> = fixture
        .events
        .into_iter()
        .filter(|event| event.session == first)
        .collect();
    Thread::from_events(&events)
}

/// The ask tools' asks of one turn, as (tool, state).
fn tool_asks(thread: &Thread, turn: usize) -> Vec<(String, AskState)> {
    thread.turns()[turn]
        .asks
        .iter()
        .filter_map(|ask| Some((ask.tool.clone()?, ask.state.clone())))
        .collect()
}

fn given(state: &AskState) -> &Value {
    match state {
        AskState::Given(values) => values,
        other => panic!("not given: {other:?}"),
    }
}

#[test]
fn each_ask_tool_answered_reads_as_given_with_its_values() {
    let thread = thread();
    let asks = tool_asks(&thread, 1);
    let tools: Vec<&str> = asks.iter().map(|(tool, _)| tool.as_str()).collect();
    assert_eq!(
        tools,
        ["ask_form", "ask_period", "ask_time_slot", "ask_decisions"]
    );
    let form = given(&asks[0].1);
    assert_eq!(form.get("name").and_then(Value::as_str), Some("Ana Lopes"));
    let period = given(&asks[1].1);
    assert_eq!(
        period.get("start").and_then(Value::as_str),
        Some("2026-11-20")
    );
    let slot = given(&asks[2].1);
    assert!(slot.get("start_minutes").is_some());
    let decisions = given(&asks[3].1);
    assert_eq!(
        decisions.get("deposit").and_then(Value::as_str),
        Some("secondary")
    );
}

#[test]
fn a_skip_a_timeout_and_a_new_message_are_never_read_as_given() {
    let thread = thread();
    // Turns 3, 6 and 7: a corrected form skipped, decisions whose app
    // stayed away, and a form left for a new message.
    for turn in [2, 5, 6] {
        let asks = tool_asks(&thread, turn);
        assert!(!asks.is_empty(), "turn {turn} has an ask tool");
        let last = &asks.last().expect("an ask").1;
        assert_eq!(*last, AskState::Unanswered, "turn {turn}");
    }
    // No ask is left open once the recording ends.
    for turn in thread.turns() {
        assert!(turn.asks.iter().all(|ask| ask.state != AskState::Open));
    }
}

#[test]
fn each_ask_is_frozen_with_why_it_ended() {
    use conversation_model::InstanceState;
    let thread = thread();
    let state = |turn: usize| {
        let turn = &thread.turns()[turn];
        let ask = turn
            .asks
            .iter()
            .rfind(|a| a.tool.is_some())
            .expect("an ask");
        ask.instance(turn.state.is_open())
    };
    // Answered, skipped, an app that stayed away, a new message.
    assert_eq!(state(1), InstanceState::Answered);
    assert_eq!(state(2), InstanceState::Skipped);
    assert_eq!(state(5), InstanceState::Expired);
    assert_eq!(state(6), InstanceState::MovedOn);
    for turn in thread.turns() {
        for ask in &turn.asks {
            let state = ask.instance(turn.state.is_open());
            assert!(state.is_frozen() && !state.takes_input(), "{state:?}");
        }
    }
}
