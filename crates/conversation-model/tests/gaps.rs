// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A thread fed a session's events with a hole in them: the host passed
//! over an event it could never deliver and reported the gap in its place.

use conversation_model::schema::{DeltaKind, LiveDelta, SessionEvent};
use conversation_model::{InputState, Thread, TurnState, Update};
use harness_testkit::fixtures;

/// The events of a fixture's first session.
fn first_session(events: &[SessionEvent]) -> Vec<SessionEvent> {
    let session = events[0].session.clone();
    events
        .iter()
        .filter(|event| event.session == session)
        .cloned()
        .collect()
}

/// The index of the `nth` event of type `kind`.
fn nth(events: &[SessionEvent], kind: &str, nth: usize) -> usize {
    events
        .iter()
        .enumerate()
        .filter(|(_, e)| e.event.type_name() == kind)
        .nth(nth)
        .unwrap_or_else(|| panic!("no {kind} number {nth}"))
        .0
}

/// The updates of `events` with the one at `index` passed over.
fn with_hole(events: &[SessionEvent], index: usize) -> Vec<Update> {
    let mut updates = Vec::new();
    for (i, event) in events.iter().enumerate() {
        if i == index {
            let after = if i == 0 { 0 } else { events[i - 1].seq };
            let next = events.get(i + 1).map_or(event.seq + 1, |e| e.seq);
            updates.push(Update::Gap { after, next });
        } else {
            updates.push(Update::from(event.clone()));
        }
    }
    updates
}

fn fold(updates: &[Update]) -> Thread {
    let mut thread = Thread::new();
    for update in updates {
        thread.apply(update);
    }
    thread
}

#[test]
fn a_whole_log_marks_no_turn_incomplete() {
    let events = first_session(&fixtures::chat_basic().events);
    let thread = Thread::from_events(&events);
    assert!(thread.turns().iter().all(|turn| !turn.incomplete));
}

#[test]
fn a_reply_passed_over_leaves_its_turn_ended_and_incomplete() {
    let events = first_session(&fixtures::chat_basic().events);
    let reply = nth(&events, "assistant", 0);
    let thread = fold(&with_hole(&events, reply));
    let turn = &thread.turns()[0];
    assert!(turn.incomplete);
    assert!(!turn.state.is_open(), "{:?}", turn.state);
    assert!(thread.turns()[1..].iter().all(|turn| !turn.incomplete));
    assert_eq!(thread.last_seq(), events.last().unwrap().seq);
}

#[test]
fn what_streamed_for_a_reply_passed_over_stays_on_show() {
    let events = first_session(&fixtures::chat_basic().events);
    let reply = nth(&events, "assistant", 0);
    let mut updates = with_hole(&events, reply);
    let delta = LiveDelta {
        session: events[reply].session.clone(),
        turn: events[reply].turn.clone().unwrap(),
        step: events[reply].step.clone().unwrap(),
        after_seq: events[reply].seq - 1,
        block: 1,
        kind: DeltaKind::Text,
        text: "Partly written".into(),
        call: None,
        tool: None,
    };
    updates.insert(reply, Update::Delta(delta));
    let thread = fold(&updates);
    assert_eq!(thread.turns()[0].reply(), "Partly written");
}

#[test]
fn a_lost_turn_end_is_closed_by_the_next_turn() {
    let events = first_session(&fixtures::chat_basic().events);
    let end = nth(&events, "turn.end", 0);
    let thread = fold(&with_hole(&events, end));
    assert!(thread.turns().len() >= 2, "the fixture has two turns");
    let first = &thread.turns()[0];
    assert!(first.incomplete);
    assert_eq!(first.state, TurnState::Done);
    assert_ne!(thread.input_state(), InputState::Busy);
}

#[test]
fn a_lost_turn_start_is_made_up_for_by_the_turns_events() {
    let events = first_session(&fixtures::chat_basic().events);
    let whole = Thread::from_events(&events);
    let start = nth(&events, "turn.start", 1);
    let thread = fold(&with_hole(&events, start));
    assert_eq!(thread.turns().len(), whole.turns().len());
    let second = &thread.turns()[1];
    assert!(second.incomplete);
    assert_eq!(second.prompt, whole.turns()[1].prompt);
    assert_eq!(second.reply(), whole.turns()[1].reply());
    assert!(!thread.turns()[0].incomplete);
    assert_ne!(thread.input_state(), InputState::Busy);
}

#[test]
fn a_sent_prompt_is_kept_when_its_turn_start_is_lost() {
    let events = first_session(&fixtures::chat_basic().events);
    let whole = Thread::from_events(&events);
    let start = nth(&events, "turn.start", 1);
    let mut thread = Thread::new();
    for update in &with_hole(&events, start)[..start] {
        thread.apply(update);
    }
    thread.begin_send(whole.turns()[1].prompt.clone());
    for update in &with_hole(&events, start)[start..] {
        thread.apply(update);
    }
    assert_eq!(thread.turns().len(), whole.turns().len());
    assert_eq!(thread.turns()[1].prompt, whole.turns()[1].prompt);
    assert!(thread.turns()[1].incomplete);
    assert_ne!(thread.input_state(), InputState::Busy);
}

#[test]
fn a_tool_result_passed_over_leaves_the_call_without_one() {
    let events = first_session(&fixtures::tool_heavy().events);
    let result = nth(&events, "tool.result", 0);
    let thread = fold(&with_hole(&events, result));
    let turn = thread
        .turns()
        .iter()
        .find(|turn| turn.incomplete)
        .expect("a turn is marked");
    assert!(!turn.state.is_open());
    assert!(turn.tools.iter().any(|tool| tool.outcome.is_none()));
}

#[test]
fn a_gap_already_read_past_changes_nothing() {
    let events = first_session(&fixtures::chat_basic().events);
    let mut thread = Thread::from_events(&events);
    let before = thread.clone();
    thread.apply(&Update::Gap { after: 1, next: 3 });
    assert_eq!(thread, before);
}

fn failed_session(after: &SessionEvent) -> SessionEvent {
    serde_json::from_value(serde_json::json!({
        "session": after.session,
        "seq": after.seq + 1,
        "at": after.at,
        "type": "session.status",
        "status": "failed",
        "reason": "Could not save the reply."
    }))
    .unwrap()
}

#[test]
fn a_failed_session_ends_a_running_turn_without_a_turn_end() {
    let events = first_session(&fixtures::chat_basic().events);
    let start = nth(&events, "turn.start", 0);
    let mut thread = Thread::from_events(&events[..=start]);
    let revision = thread.turns()[0].revision;
    thread.apply_event(&failed_session(&events[start]));
    assert_eq!(thread.input_state(), InputState::Closed);
    assert!(thread.turns()[0].revision > revision);
    assert_eq!(
        thread.turns()[0].state,
        TurnState::Failed("Could not save the reply.".to_owned())
    );
}

#[test]
fn a_failed_session_preserves_a_finished_reply() {
    let events = first_session(&fixtures::chat_basic().events);
    let end = nth(&events, "turn.end", 0);
    let mut thread = Thread::from_events(&events[..=end]);
    let revision = thread.turns()[0].revision;
    thread.apply_event(&failed_session(&events[end]));
    assert_eq!(thread.input_state(), InputState::Closed);
    assert_eq!(thread.turns()[0].revision, revision);
    assert_eq!(thread.turns()[0].state, TurnState::Done);
}

#[test]
fn closure_before_confirmation_keeps_the_prompt_without_replaying_it() {
    let mut thread = Thread::new();
    thread.begin_send("Keep this message");
    thread.apply(&Update::Ended);
    thread.apply(&Update::Ended);
    assert_eq!(thread.input_state(), InputState::Closed);
    assert_eq!(thread.turns().len(), 1);
    assert_eq!(thread.turns()[0].prompt, "Keep this message");
    assert!(matches!(thread.turns()[0].state, TurnState::Failed(_)));
}

#[test]
fn a_refusal_without_an_event_stops_the_turn_without_moving_the_cursor() {
    let events = first_session(&fixtures::chat_basic().events);
    let start = nth(&events, "turn.start", 0);
    let mut thread = Thread::from_events(&events[..=start]);
    let cursor = thread.last_seq();
    thread.fail_session("The reply could not be saved.");
    assert_eq!(thread.last_seq(), cursor);
    assert_eq!(thread.input_state(), InputState::Closed);
    assert!(matches!(thread.turns()[0].state, TurnState::Failed(_)));
    thread.apply_event(&failed_session(&events[start]));
    assert_eq!(thread.turns().len(), 1);
    assert_eq!(thread.last_seq(), cursor + 1);
}
