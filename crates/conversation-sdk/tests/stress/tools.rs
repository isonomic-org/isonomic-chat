// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tool calls and approvals under load.

use crate::rig::*;
use conversation_host::{ConversationHost, UpdateStream};
use conversation_model::schema::{ApprovalId, Basis, Decision, SessionId, ToolOutcome};
use conversation_model::{InputState, Thread, TurnState};

/// Fold until the last turn asks for an approval that `seen` does not hold.
async fn next_ask(
    thread: &mut Thread,
    updates: &mut UpdateStream,
    seen: &[ApprovalId],
) -> ApprovalId {
    let fresh = |t: &Thread| {
        let turn = t.turns().last()?;
        let id = turn.pending_approval()?.id.clone();
        (!seen.contains(&id)).then_some(id)
    };
    until(30, thread, updates, |t| fresh(t).is_some()).await;
    fresh(thread).expect("an approval waits")
}

/// A turn that calls `tools` in one step, all of which ask first.
async fn ask(
    rig: &Rig,
    session: &SessionId,
    tools: impl IntoIterator<Item = &'static str>,
    answer: &str,
) {
    let script: Vec<(&str, &str)> = tools
        .into_iter()
        .map(|tool| (tool, r#"{"operation":"x"}"#))
        .collect();
    rig.agents().with(|memory| {
        memory.model.calls(&script);
        memory.model.text(answer);
    });
    within(30, rig.sdk.send(session, text("Do all of it")))
        .await
        .expect("send");
}

#[test]
fn only_the_allowed_calls_of_a_long_run_run() {
    let Some(rig) = Rig::opted_in("only_the_allowed_calls_of_a_long_run_run") else {
        return;
    };
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.offer(&session, &["act", "post"]).await;
        let calls = scaled(60);
        // The preset runs the first eight calls of a step and refuses the
        // rest, so ask in several turns.
        const STEP: usize = 8;
        let mut seen = Vec::new();
        for (turn, start) in (0..calls).step_by(STEP).enumerate() {
            let batch = (calls - start).min(STEP);
            let index = thread.turns().len();
            // One question stands for the calls of a step to one tool. Each
            // turn calls two tools, and is denied somewhere else: nowhere,
            // at the second, at both.
            let first = batch / 2;
            let tool = |n: usize| if n < first { "act" } else { "post" };
            let allowed = [batch, first, 0][turn % 3];
            ask(&rig, &session, (0..batch).map(tool), "All done.").await;
            let mut asks = 0;
            for own in [0..first, first..batch] {
                if own.is_empty() {
                    continue;
                }
                asks += 1;
                let asked = next_ask(&mut thread, &mut updates, &seen).await;
                seen.push(asked.clone());
                let allow = own.end <= allowed;
                let decision = if allow {
                    Decision::Allow
                } else {
                    Decision::Deny
                };
                within(30, rig.sdk.decide(&session, &asked, decision))
                    .await
                    .expect("decide");
                for n in own.filter(|_| allow) {
                    let call = thread.turns()[index].tools[n].call.to_string();
                    rig.result(&session, &call, "Created.").await;
                }
            }
            until(30, &mut thread, &mut updates, |t| over(t, index)).await;
            let turn = &thread.turns()[index];
            assert_eq!(turn.state, TurnState::Done);
            assert_eq!(turn.reply(), "All done.");
            assert_eq!(turn.tools.len(), batch);
            for (n, tool) in turn.tools.iter().enumerate() {
                let expected = if n < allowed {
                    ToolOutcome::Ok
                } else {
                    ToolOutcome::Denied
                };
                assert_eq!(tool.outcome, Some(expected), "call {n}");
            }
            assert_eq!(turn.approvals.len(), asks);
        }
        let waiting = within(30, rig.calls().approvals(None)).await.expect("list");
        assert!(waiting.is_empty());
        assert!(same_turns(&thread, &rig.replay(&session)));
    });
}

#[test]
fn one_answer_wins_when_many_race_for_an_approval() {
    let Some(rig) = Rig::opted_in("one_answer_wins_when_many_race_for_an_approval") else {
        return;
    };
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.offer(&session, &["act"]).await;
        for round in 0..scaled(20) {
            let index = thread.turns().len();
            ask(&rig, &session, ["act"], "Understood.").await;
            let asked = next_ask(&mut thread, &mut updates, &[]).await;
            // The first answer sent is a denial; forty-nine allows follow.
            let answers = (0..50).map(|n| {
                let decision = if n == 0 {
                    Decision::Deny
                } else {
                    Decision::Allow
                };
                rig.sdk.decide(&session, &asked, decision)
            });
            let answers = within(60, futures::future::join_all(answers)).await;
            let taken = answers.iter().filter(|a| a.is_ok()).count();
            assert_eq!(taken, 1, "round {round}");
            assert!(answers[0].is_ok(), "the first answer was not the one taken");
            for late in &answers[1..] {
                let code = late.as_ref().err().map(|e| e.code.as_str());
                assert_eq!(code, Some("already_decided"));
            }
            until(30, &mut thread, &mut updates, |t| over(t, index)).await;
            let turn = &thread.turns()[index];
            assert_eq!(turn.tools[0].outcome, Some(ToolOutcome::Denied));
            assert!(!turn.approvals[0].allowed());
        }
    });
}

#[test]
fn an_approval_nobody_answers_is_denied_when_its_time_is_up() {
    let Some(rig) = Rig::opted_in("an_approval_nobody_answers_is_denied_when_its_time_is_up")
    else {
        return;
    };
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.offer(&session, &["act"]).await;
        ask(&rig, &session, ["act"], "I did not do it.").await;
        let asked = next_ask(&mut thread, &mut updates, &[]).await;
        // Past the preset's ten minutes, then one watchdog look.
        rig.agents().advance(600_001);
        rig.agents().advance(1_001);
        until(30, &mut thread, &mut updates, |t| over(t, 0)).await;
        let turn = &thread.turns()[0];
        assert_eq!(
            turn.approvals[0].decision,
            Some((Decision::Deny, Basis::Timeout))
        );
        assert_eq!(turn.tools[0].outcome, Some(ToolOutcome::Denied));
        assert_eq!(turn.reply(), "I did not do it.");
        let late = rig.sdk.decide(&session, &asked, Decision::Allow).await;
        assert_eq!(late.map_err(|e| e.code), Err("already_decided".into()));
    });
}

#[test]
fn a_model_that_only_calls_tools_is_stopped_and_bad_calls_are_answered() {
    let Some(rig) =
        Rig::opted_in("a_model_that_only_calls_tools_is_stopped_and_bad_calls_are_answered")
    else {
        return;
    };
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        // A tool that does not exist and input that is not JSON.
        rig.agents().with(|memory| {
            memory
                .model
                .calls(&[("no_such_tool", "{}"), ("now", "not json")]);
            memory.model.text("Recovered.");
        });
        rig.turn(&session, &mut thread, &mut updates, "Try those")
            .await;
        let turn = &thread.turns()[0];
        assert_eq!(turn.state, TurnState::Done);
        assert_eq!(turn.reply(), "Recovered.");
        assert!(
            turn.tools
                .iter()
                .all(|t| t.outcome == Some(ToolOutcome::Error))
        );

        // More tool steps than the preset allows in one turn.
        // Each a different call: the host stops a model that makes the very
        // same call over and over.
        rig.agents().with(|memory| {
            for n in 0..24 {
                let input = format!(r#"{{"action":"add","item":"Step {n}"}}"#);
                memory.model.calls(&[("todo", &input)]);
            }
        });
        rig.turn(&session, &mut thread, &mut updates, "Keep going")
            .await;
        assert_eq!(thread.turns()[1].state, TurnState::Limited);
        assert_eq!(thread.turns()[1].tools.len(), 24);
        assert_eq!(thread.input_state(), InputState::Ready);
        rig.agents().reply("Fine.");
        rig.turn(&session, &mut thread, &mut updates, "And now?")
            .await;
        assert_eq!(thread.turns()[2].reply(), "Fine.");
    });
}

/// stress-report H2.
#[test]
#[ignore = "known breakage: stress-report H2"]
fn a_call_its_app_never_answers_ends_by_itself() {
    let rig = Rig::new();
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.offer(&session, &["act"]).await;
        ask(&rig, &session, ["act"], "Never written.").await;
        let asked = next_ask(&mut thread, &mut updates, &[]).await;
        within(30, rig.sdk.decide(&session, &asked, Decision::Allow))
            .await
            .expect("decide");
        // The app stays connected and never sends the result. A day
        // passes, an hour at a time.
        for _ in 0..24 {
            rig.agents().advance(3_600_000);
        }
        rig.agents().advance(1_001);
        settle(300, &mut thread, &mut updates).await;
        assert!(over(&thread, 0), "the turn is still running a day later");
    });
}
