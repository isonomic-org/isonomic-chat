// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The scripted host's stricter gates and streamed input, as the engine
//! writes them: an approval confirmed by typing, one approval over a
//! batch of calls, and a call's input streamed before it is recorded.

use conversation_host::{ConversationHost, NewSession, ScriptedHost, ScriptedReply, ScriptedTool};
use conversation_model::schema::{
    ApprovalDecision, ApprovalRequest, Basis, Block, CallId, Confirm, Decision, DeltaKind, Event,
    SessionId, ToolKind, ToolOutcome, Value,
};
use conversation_model::{Thread, Update};
use futures::executor::block_on;
use futures::{FutureExt as _, StreamExt as _};

fn email(to: &str) -> ScriptedTool {
    ScriptedTool::new(
        "send_email",
        Value::object([("to", Value::from(to))]),
        format!("Sent to {to}."),
    )
    .asking("3 calls to send_email")
}

fn start(host: &ScriptedHost, reply: ScriptedReply) -> SessionId {
    let session = block_on(host.create(NewSession::default())).expect("a session");
    host.script(reply);
    block_on(host.send(&session, vec![Block::text("Go")])).expect("sent");
    host.finish();
    session
}

fn requests(host: &ScriptedHost, session: &SessionId) -> Vec<ApprovalRequest> {
    host.events(session)
        .into_iter()
        .filter_map(|e| match e.event {
            Event::ApprovalRequest(request) => Some(request),
            _ => None,
        })
        .collect()
}

fn decisions(host: &ScriptedHost, session: &SessionId) -> Vec<ApprovalDecision> {
    host.events(session)
        .into_iter()
        .filter_map(|e| match e.event {
            Event::ApprovalDecision(decision) => Some(decision),
            _ => None,
        })
        .collect()
}

fn outcomes(host: &ScriptedHost, session: &SessionId) -> Vec<(String, ToolOutcome)> {
    host.events(session)
        .into_iter()
        .filter_map(|e| match e.event {
            Event::ToolResult(result) => Some((result.call.as_str().to_owned(), result.outcome)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_typed_call_asks_to_be_confirmed_by_typing() {
    let host = ScriptedHost::new();
    let session = start(
        &host,
        ScriptedReply::text("Gone.").with_tool(email("sam").typed()),
    );
    let [request] = requests(&host, &session).try_into().expect("one request");
    assert_eq!(request.confirm, Some(Confirm::Typed));
    assert!(request.calls.is_empty());
    // A call that asks without it is a click.
    let plain = start(&host, ScriptedReply::text("Sent.").with_tool(email("al")));
    assert_eq!(requests(&host, &plain)[0].confirm, None);
}

#[test]
fn a_batch_records_every_call_then_asks_once() {
    let host = ScriptedHost::new();
    let batch = email("sam").batched(vec![email("al"), email("jo")]);
    let session = start(
        &host,
        ScriptedReply::text("Sent all three.").with_tool(batch),
    );
    assert!(host.is_waiting(&session));
    let thread = Thread::from_events(&host.events(&session));
    let turn = &thread.turns()[0];
    let calls: Vec<CallId> = turn.tools.iter().map(|t| t.call.clone()).collect();
    assert_eq!(calls.len(), 3);
    assert!(turn.tools.iter().all(|t| t.kind == ToolKind::Engine));
    let [request] = requests(&host, &session).try_into().expect("one request");
    assert_eq!(request.call.as_ref(), Some(&calls[0]));
    assert_eq!(request.calls, calls);
    for call in &calls {
        assert_eq!(
            turn.approval_for(call).map(|a| &a.id),
            Some(&request.approval)
        );
    }
}

#[test]
fn allowing_a_batch_decides_once_and_runs_each_call() {
    let host = ScriptedHost::new();
    let batch = email("sam").batched(vec![email("al"), email("jo")]);
    let session = start(
        &host,
        ScriptedReply::text("Sent all three.").with_tool(batch),
    );
    let approval = requests(&host, &session)[0].approval.clone();
    block_on(host.decide(&session, &approval, Decision::Allow)).expect("decided");
    host.finish();
    assert_eq!(decisions(&host, &session).len(), 1);
    let ended = outcomes(&host, &session);
    assert_eq!(ended.len(), 3);
    assert!(
        ended.iter().all(|(_, o)| *o == ToolOutcome::Ok),
        "{ended:?}"
    );
    let thread = Thread::from_events(&host.events(&session));
    assert_eq!(thread.turns()[0].reply(), "Sent all three.");
}

#[test]
fn denying_a_batch_decides_once_and_denies_each_call() {
    let host = ScriptedHost::new();
    let batch = email("sam").batched(vec![email("al"), email("jo")]);
    let session = start(&host, ScriptedReply::text("Sent none.").with_tool(batch));
    let approval = requests(&host, &session)[0].approval.clone();
    block_on(host.decide(&session, &approval, Decision::Deny)).expect("decided");
    host.finish();
    let [decision] = decisions(&host, &session).try_into().expect("one decision");
    assert_eq!(decision.decision, Decision::Deny);
    let ended = outcomes(&host, &session);
    assert_eq!(ended.len(), 3);
    assert!(ended.iter().all(|(_, o)| *o == ToolOutcome::Denied));
    // A second answer finds nothing waiting.
    assert!(block_on(host.decide(&session, &approval, Decision::Allow)).is_err());
}

#[test]
fn stopping_a_batch_cancels_each_call() {
    let host = ScriptedHost::new();
    let batch = email("sam").batched(vec![email("al"), email("jo")]);
    let session = start(&host, ScriptedReply::text("Never.").with_tool(batch));
    block_on(host.cancel(&session)).expect("stopped");
    let [decision] = decisions(&host, &session).try_into().expect("one decision");
    assert_eq!(decision.basis, Basis::Cancelled);
    let ended = outcomes(&host, &session);
    assert_eq!(ended.len(), 3);
    assert!(ended.iter().all(|(_, o)| *o == ToolOutcome::Cancelled));
}

#[test]
fn a_calls_input_streams_naming_it_before_it_is_recorded() {
    let host = ScriptedHost::new();
    let session = block_on(host.create(NewSession::default())).expect("a session");
    let mut updates = block_on(host.subscribe(&session, 0)).expect("subscribed");
    let input = Value::object([
        ("title", Value::from("Kite 13")),
        ("reason", Value::from("The lightest.")),
        ("fallback_text", Value::from("Take the Kite 13.")),
    ]);
    let shown = ScriptedTool::display("show_recommendation", input.clone()).streamed(8);
    let pieces = shown.stream.len();
    assert!(pieces > 3);
    host.script(ScriptedReply::text("That one.").with_tool(shown));
    block_on(host.send(&session, vec![Block::text("Which tent?")])).expect("sent");

    // Two pieces in: the call has its id, and nothing is recorded yet.
    host.pump(2);
    let call = host.streaming(&session).expect("a call being written");
    let recorded = |host: &ScriptedHost| {
        host.events(&session)
            .iter()
            .any(|e| matches!(e.event, Event::ToolCall(_)))
    };
    assert!(!recorded(&host));
    host.finish();
    assert!(host.streaming(&session).is_none());

    let mut text = String::new();
    let mut thread = Thread::new();
    while let Some(Some(update)) = updates.next().now_or_never() {
        if let Update::Delta(delta) = &update
            && delta.kind == DeltaKind::ToolInput
        {
            assert_eq!(delta.call.as_ref(), Some(&call));
            assert_eq!(delta.tool.as_deref(), Some("show_recommendation"));
            assert_eq!(delta.block, 0);
            text.push_str(&delta.text);
        }
        thread.apply(&update);
    }
    let parsed: Value = conversation_model::partial_input(&text).expect("reads");
    assert_eq!(parsed, input);
    let tool = &thread.turns()[0].tools[0];
    assert_eq!(tool.call, call, "recorded under the id it streamed with");
    assert_eq!(tool.kind, ToolKind::Display);
    assert_eq!(thread.turns()[0].writing().count(), 0);
}
