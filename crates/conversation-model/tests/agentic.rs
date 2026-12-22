// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The stricter gates, calls still being written and actions on shown
//! components, folded from a session's events: a typed confirmation, a
//! batch that one decision covers, a call's input as it streams in, and
//! the action a person's message carries.

use conversation_model::schema::{
    ApprovalId, ApprovalRequest, ApprovalRule, Assistant, Block, CallId, Cause, Confirm, DeltaKind,
    Effect, Event, LiveDelta, Params, Purpose, Reasoning, SessionEvent, SessionId, StepId,
    StepStart, StopReason, ToolCall, ToolKind, TurnId, TurnStart, User, Value,
};
use conversation_model::{
    ASK_TOOLS, Approval, ComponentAction, Thread, WRITING_MAX, Writing, partial_input,
};
use std::collections::BTreeMap;

fn json(text: &str) -> Value {
    serde_json::from_str(text).expect("json")
}

/// A session's log, written one event at a time in one turn and step.
struct Log {
    events: Vec<SessionEvent>,
    turn: TurnId,
    step: StepId,
}

impl Log {
    /// A turn the person started with `prompt`, its reply step open.
    fn new(content: Vec<Block>) -> Self {
        let mut log = Self {
            events: Vec::new(),
            turn: TurnId::new("trn_1"),
            step: StepId::new("stp_1"),
        };
        log.turn_event(Event::TurnStart(TurnStart {
            cause: Cause::User,
            wake: None,
        }));
        log.turn_event(Event::User(User { content }));
        log.push(Event::StepStart(StepStart {
            purpose: Purpose::Reply,
            model: "test".into(),
            params: Params {
                max_output_tokens: 1024,
                reasoning: Reasoning::Off,
                options: BTreeMap::new(),
            },
            tools: None,
            memory_policy: None,
        }));
        log
    }

    fn session() -> SessionId {
        SessionId::new("ses_1")
    }

    fn write(&mut self, event: Event, step: bool) {
        let seq = self.events.len() as u64 + 1;
        self.events.push(SessionEvent {
            session: Self::session(),
            seq,
            at: 1_000 + seq * 10,
            turn: Some(self.turn.clone()),
            step: step.then(|| self.step.clone()),
            event,
        });
    }

    fn turn_event(&mut self, event: Event) {
        self.write(event, false);
    }

    /// An event of the open step.
    fn push(&mut self, event: Event) {
        self.write(event, true);
    }

    fn call(&mut self, id: &str, tool: &str, kind: ToolKind, input: &str) {
        self.push(Event::ToolCall(ToolCall {
            call: CallId::new(id),
            tool: tool.into(),
            kind,
            input: json(input),
            input_raw: None,
            effects: vec![Effect::ActsOutward],
            batch: None,
            child: None,
        }));
    }

    fn approval(&mut self, id: &str, calls: &[&str], confirm: Option<Confirm>) {
        self.push(Event::ApprovalRequest(ApprovalRequest {
            approval: ApprovalId::new(id),
            call: calls.first().map(|call| CallId::new(*call)),
            summary: format!("{} calls to send_email", calls.len()),
            rule: ApprovalRule::ActsOutward,
            effects: vec![Effect::ActsOutward],
            expires_at: None,
            scope: None,
            preview: Vec::new(),
            reversible: Some(false),
            remember: None,
            confirm,
            calls: match calls.len() {
                1 => Vec::new(),
                _ => calls.iter().map(|call| CallId::new(*call)).collect(),
            },
        }));
    }

    fn assistant(&mut self, text: &str) {
        self.push(Event::Assistant(Assistant {
            content: vec![Block::text(text)],
            stop: StopReason::End,
            stream: Vec::new(),
            usage: None,
            continues: None,
        }));
    }

    fn thread(&self) -> Thread {
        Thread::from_events(&self.events)
    }

    /// A live delta of the open step.
    fn delta(&self, kind: DeltaKind, text: &str, named: Option<(&str, &str)>) -> LiveDelta {
        LiveDelta {
            session: Self::session(),
            turn: self.turn.clone(),
            step: self.step.clone(),
            after_seq: self.events.len() as u64,
            block: 0,
            kind,
            text: text.into(),
            call: named.map(|(call, _)| CallId::new(call)),
            tool: named.map(|(_, tool)| tool.to_owned()),
        }
    }
}

fn prompt(text: &str) -> Vec<Block> {
    vec![Block::text(text)]
}

fn approval(confirm: Option<Confirm>, calls: &[&str]) -> Approval {
    let mut log = Log::new(prompt("Delete it"));
    for call in calls {
        log.call(call, "send_email", ToolKind::Engine, r#"{"to":"sam"}"#);
    }
    log.approval("apv_1", calls, confirm);
    log.thread().turns()[0].approvals[0].clone()
}

#[test]
fn a_typed_confirm_is_folded_and_anything_newer_is_taken_as_typed() {
    let typed = approval(Some(Confirm::Typed), &["call_1"]);
    assert_eq!(typed.confirm, Some(Confirm::Typed));
    assert!(typed.typed());
    assert!(!typed.is_batch(), "one call is not a batch");
    assert!(typed.calls.is_empty());
    assert!(!approval(Some(Confirm::Click), &["call_1"]).typed());
    assert!(!approval(None, &["call_1"]).typed(), "absent is a click");
    // A way of confirming from a newer revision: the stricter of the two.
    let newer = approval(Some(Confirm::Other("spoken".into())), &["call_1"]);
    assert!(newer.typed());
}

#[test]
fn an_unknown_confirm_value_from_the_wire_reads_as_typed() {
    let request: ApprovalRequest = serde_json::from_str(
        r#"{"approval":"apv_9","call":"call_1","summary":"Wipe it","rule":"acts_outward","confirm":"retina"}"#,
    )
    .expect("a newer revision still parses");
    assert_eq!(request.confirm, Some(Confirm::Other("retina".into())));
    let mut log = Log::new(prompt("Wipe it"));
    log.call("call_1", "wipe", ToolKind::Engine, "{}");
    log.push(Event::ApprovalRequest(request));
    assert!(log.thread().turns()[0].approvals[0].typed());
}

#[test]
fn a_batch_covers_each_of_its_calls_and_is_found_for_each() {
    let calls = ["call_1", "call_2", "call_3"];
    let mut log = Log::new(prompt("Send all three"));
    for call in calls {
        log.call(call, "send_email", ToolKind::Engine, r#"{"to":"sam"}"#);
    }
    log.approval("apv_1", &calls, None);
    let thread = log.thread();
    let turn = &thread.turns()[0];
    assert_eq!(turn.approvals.len(), 1, "one request for the batch");
    let batch = &turn.approvals[0];
    assert!(batch.is_batch());
    assert!(!batch.typed());
    assert_eq!(batch.call.as_ref().map(CallId::as_str), Some("call_1"));
    assert_eq!(
        batch.calls.iter().map(CallId::as_str).collect::<Vec<_>>(),
        calls
    );
    for call in calls {
        let id = CallId::new(call);
        assert!(batch.covers(&id), "{call}");
        assert_eq!(
            turn.approval_for(&id).map(|a| a.id.as_str()),
            Some("apv_1"),
            "{call}"
        );
    }
    assert!(!batch.covers(&CallId::new("call_4")));
    assert!(turn.approval_for(&CallId::new("call_4")).is_none());
    assert_eq!(
        turn.pending_approval().map(|a| a.id.as_str()),
        Some("apv_1")
    );
}

#[test]
fn a_call_being_written_reads_as_far_as_it_has_come() {
    let log = Log::new(prompt("Show me tents"));
    let mut thread = log.thread();
    let named = Some(("call_7", "show_cards"));
    for piece in [r#"{"title": "Te"#, r#"nts", "cards": [{"title": "Kite"#] {
        thread.apply_delta(&log.delta(DeltaKind::ToolInput, piece, named));
    }
    let turn = &thread.turns()[0];
    let writing: Vec<&Writing> = turn.writing().collect();
    let [writing] = writing.as_slice() else {
        panic!("one call being written: {writing:?}");
    };
    assert_eq!(writing.call.as_str(), "call_7");
    assert_eq!(writing.tool, "show_cards");
    assert_eq!(
        writing.raw,
        r#"{"title": "Tents", "cards": [{"title": "Kite"#
    );
    assert_eq!(
        writing.input,
        json(r#"{"title":"Tents","cards":[{"title":"Kite"}]}"#)
    );
    assert!(turn.tools.is_empty(), "nothing is recorded from a fragment");
}

#[test]
fn a_delta_that_names_no_call_or_tool_is_not_read() {
    let log = Log::new(prompt("Show me tents"));
    let mut thread = log.thread();
    let text = r#"{"title": "Tents"}"#;
    thread.apply_delta(&log.delta(DeltaKind::ToolInput, text, None));
    let mut no_tool = log.delta(DeltaKind::ToolInput, text, None);
    no_tool.call = Some(CallId::new("call_7"));
    thread.apply_delta(&no_tool);
    let mut no_call = log.delta(DeltaKind::ToolInput, text, None);
    no_call.tool = Some("show_cards".into());
    thread.apply_delta(&no_call);
    // Output of a running call is not input either.
    let output = log.delta(DeltaKind::ToolOutput, text, Some(("call_7", "show_cards")));
    thread.apply_delta(&output);
    assert_eq!(thread.turns()[0].writing().count(), 0);
}

#[test]
fn a_call_being_written_goes_once_it_is_recorded() {
    let mut log = Log::new(prompt("Show me tents"));
    let named = Some(("call_7", "show_cards"));
    let delta = log.delta(DeltaKind::ToolInput, r#"{"title": "Tents""#, named);
    let mut thread = log.thread();
    thread.apply_delta(&delta);
    assert_eq!(thread.turns()[0].writing().count(), 1);

    log.call(
        "call_7",
        "show_cards",
        ToolKind::Display,
        r#"{"title":"Tents"}"#,
    );
    thread.apply_event(log.events.last().expect("the call"));
    let turn = &thread.turns()[0];
    assert_eq!(turn.writing().count(), 0, "the recorded call is the truth");
    assert_eq!(turn.tools.len(), 1);
    // A late fragment for a recorded call is not read again.
    thread.apply_delta(&delta);
    assert_eq!(thread.turns()[0].writing().count(), 0);
}

#[test]
fn a_call_being_written_goes_when_its_steps_reply_lands() {
    let mut log = Log::new(prompt("Show me tents"));
    let named = Some(("call_7", "show_recommendation"));
    let delta = log.delta(DeltaKind::ToolInput, r#"{"title": "Kite 13""#, named);
    let mut thread = log.thread();
    thread.apply_delta(&delta);
    assert_eq!(thread.turns()[0].writing().count(), 1);

    log.assistant("I'd take the Kite 13.");
    thread.apply_event(log.events.last().expect("the reply"));
    assert_eq!(thread.turns()[0].writing().count(), 0);
    // The step is done: a late fragment is dropped.
    thread.apply_delta(&delta);
    assert_eq!(thread.turns()[0].writing().count(), 0);
}

#[test]
fn input_reads_closed_off_where_it_stops() {
    assert_eq!(
        partial_input(r#"{"title": "Kite 13", "reason": "Light"#),
        Some(json(r#"{"title":"Kite 13","reason":"Light"}"#))
    );
    assert_eq!(
        partial_input(r#"{"cards": ["#),
        Some(json(r#"{"cards":[]}"#))
    );
    assert_eq!(partial_input("not json"), None);
    let mut writing = Writing::new(CallId::new("c"), "show_cards".into(), 0);
    assert!(
        !writing.push(&" ".repeat(WRITING_MAX + 1)),
        "past the limit"
    );
    assert!(writing.raw.is_empty());
}

fn pick(call: &str, index: u64) -> ComponentAction {
    ComponentAction {
        component: "show_cards".into(),
        call: CallId::new(call),
        action: "pick".into(),
        values: Value::object([("index", Value::from(index))]),
        text: "I choose Kite 13.".into(),
    }
}

#[test]
fn a_message_that_carries_an_action_sets_its_turn_and_freezes_the_component() {
    let action = pick("call_7", 1);
    let log = Log::new(action.blocks());
    let thread = log.thread();
    let turn = &thread.turns()[0];
    assert_eq!(turn.action.as_ref(), Some(&action));
    assert_eq!(
        turn.prompt, "I choose Kite 13.",
        "the sentence is the prompt"
    );
    assert_eq!(thread.action_on(&CallId::new("call_7")), Some(&action));
    assert_eq!(thread.action_on(&CallId::new("call_8")), None);
}

#[test]
fn a_plain_message_carries_no_action() {
    let thread = Log::new(prompt("Hi")).thread();
    assert_eq!(thread.turns()[0].action, None);
    let no_action = vec![Block::Json {
        value: json(r#"{"component":"show_cards","call":"call_7"}"#),
    }];
    assert_eq!(Log::new(no_action).thread().turns()[0].action, None);
}

#[test]
fn an_action_with_no_values_reads_as_an_empty_object() {
    let blocks = vec![Block::Json {
        value: json(r#"{"component":"show_recommendation","call":"call_3","action":"accept"}"#),
    }];
    let action = ComponentAction::of(&blocks).expect("an action");
    assert_eq!(action.values, json("{}"));
    assert_eq!(action.text, "");
    let blocks = ComponentAction {
        text: "  ".into(),
        ..action
    }
    .blocks();
    assert_eq!(blocks.len(), 1, "no blank sentence");
}

#[test]
fn ask_review_is_one_of_the_ask_tools() {
    assert!(ASK_TOOLS.contains(&"ask_review"));
    let mut log = Log::new(prompt("Draft a reply"));
    log.call(
        "call_1",
        "ask_review",
        ToolKind::Client,
        r#"{"title":"Reply to Sam","draft":"Thanks, Sam."}"#,
    );
    let thread = log.thread();
    let ask = thread.turns()[0].open_ask().expect("the review waits");
    assert_eq!(ask.tool.as_deref(), Some("ask_review"));
}
