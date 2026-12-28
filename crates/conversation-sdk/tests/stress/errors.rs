// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Errors and timeouts: a model that fails, an engine that refuses or
//! stays silent, ids that do not exist.

use crate::rig::*;
use conversation_host::{ConversationHost, ForkAt, SessionQuery};
use conversation_model::schema::{ApprovalId, Decision, ForkReason, QuestionId, SessionId, TurnId};
use conversation_model::{InputState, Reply, TurnState};
use harness_host::ModelChunk;
use isonomic_proto::agents::ErrorInfo;
use isonomic_proto::models::ModelInfo;
use isonomic_proto::{ErrorCode, WireError};
use isonomic_testkit::Interface;
use std::time::{Duration, Instant};

fn busy() -> Result<ModelChunk, ErrorInfo> {
    Err(ErrorInfo::transient(
        "model.overloaded",
        "The model is busy.",
    ))
}

#[test]
fn a_model_that_keeps_failing_fails_turns_and_never_the_thread() {
    let Some(rig) = Rig::opted_in("a_model_that_keeps_failing_fails_turns_and_never_the_thread")
    else {
        return;
    };
    rig.run(async {
        // Forty rounds a session: a longer one outgrows the model's window,
        // and the summary the engine then asks for would take a script.
        for _ in 0..scaled(3) {
            failing_rounds(&rig, 40).await;
        }
    });
}

async fn failing_rounds(rig: &Rig, rounds: usize) {
    let (session, mut thread, mut updates) = rig.open().await;
    {
        for round in 0..rounds {
            let model = |script: Vec<Result<ModelChunk, ErrorInfo>>| {
                rig.agents().with(|memory| memory.model.push(script));
            };
            // It refuses outright.
            model(vec![Err(ErrorInfo::new("model.bad", "The model refused."))]);
            rig.turn(&session, &mut thread, &mut updates, "One").await;
            assert_eq!(
                last_state(&thread),
                Some(TurnState::Failed("The model refused.".into()))
            );
            // It is busy twice, then answers: the person sees only the answer.
            model(vec![busy()]);
            model(vec![busy()]);
            rig.agents().reply(&format!("Answer {round}"));
            rig.retried_turn(&session, &mut thread, &mut updates, "Two", 2)
                .await;
            let turn = thread.turns().last().expect("a turn");
            assert_eq!(turn.state, TurnState::Done);
            assert_eq!(turn.reply(), format!("Answer {round}"));
            // It is busy three times: the turn fails.
            for _ in 0..3 {
                model(vec![busy()]);
            }
            rig.retried_turn(&session, &mut thread, &mut updates, "Three", 2)
                .await;
            assert!(matches!(last_state(&thread), Some(TurnState::Failed(_))));
            // It fails after it started writing: what it wrote is kept.
            model(vec![
                Ok(ModelChunk::Text("Half an ".into())),
                Err(ErrorInfo::new("model.crash", "The model stopped.")),
            ]);
            rig.turn(&session, &mut thread, &mut updates, "Four").await;
            let turn = thread.turns().last().expect("a turn");
            assert_eq!(turn.state, TurnState::Failed("The model stopped.".into()));
            assert_eq!(turn.reply(), "Half an ");
            // Its stream ends with no end: asked again, it answers.
            model(vec![Ok(ModelChunk::Text("Cut".into()))]);
            rig.agents().reply("Whole.");
            rig.retried_turn(&session, &mut thread, &mut updates, "Five", 1)
                .await;
            let turn = thread.turns().last().expect("a turn");
            assert_eq!(turn.state, TurnState::Done);
            assert_eq!(turn.reply(), "Whole.");
            assert_eq!(thread.input_state(), InputState::Ready);
            rig.forget_requests();
        }
        settle(200, &mut thread, &mut updates).await;
        assert_eq!(thread.turns().len(), rounds * 5);
        assert!(rig.log_is_contiguous(&session));
        assert!(same_turns(&thread, &rig.replay(&session)));
    }
}

#[test]
fn an_engine_that_refuses_says_why_and_takes_calls_again_after() {
    let Some(rig) = Rig::opted_in("an_engine_that_refuses_says_why_and_takes_calls_again_after")
    else {
        return;
    };
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        let down = WireError::new(ErrorCode::Internal, "The session service is restarting.");
        rig.host.engine().fail(Interface::Agents, down);
        for _ in 0..scaled(200) {
            let refused = within(30, rig.sdk.send(&session, text("Hello"))).await;
            let refused = refused.expect_err("the engine refuses");
            assert_eq!(refused.code, "internal");
            assert_eq!(refused.message, "The session service is restarting.");
        }
        let refused = within(30, rig.sdk.list(SessionQuery::default())).await;
        assert_eq!(refused.err().map(|e| e.code), Some("internal".into()));
        rig.host.engine().recover(Interface::Agents);
        rig.turn(&session, &mut thread, &mut updates, "Hello").await;
        assert_eq!(last_state(&thread), Some(TurnState::Done));
        assert_eq!(thread.turns().len(), 1, "a refused send left a turn");

        // A token the engine no longer knows.
        rig.host.engine().revoke_all();
        let refused = within(30, rig.sdk.send(&session, text("Hello"))).await;
        assert_eq!(refused.map_err(|e| e.code), Err("unknown_token".into()));
    });
}

#[test]
fn ids_that_do_not_exist_are_not_found_by_every_call() {
    let Some(rig) = Rig::opted_in("ids_that_do_not_exist_are_not_found_by_every_call") else {
        return;
    };
    rig.run(async {
        let nowhere = SessionId::from("ses_0_0000");
        let turn = TurnId::from("trn_0000");
        let sdk = &rig.sdk;
        let answers = [
            sdk.send(&nowhere, text("Hello")).await.err(),
            sdk.resume(&nowhere).await.err(),
            sdk.cancel(&nowhere).await.err(),
            sdk.rename(&nowhere, "Nothing".into()).await.err(),
            sdk.archive(&nowhere, true).await.err(),
            sdk.subscribe(&nowhere, 0).await.err(),
            sdk.fork(&nowhere, ForkAt::After(turn), ForkReason::Branch)
                .await
                .err(),
            sdk.decide(&nowhere, &ApprovalId::from("apv_0000"), Decision::Allow)
                .await
                .err(),
            sdk.answer(&nowhere, &QuestionId::from("qst_0000"), Reply::Skipped)
                .await
                .err(),
        ];
        for (call, answer) in answers.iter().enumerate() {
            let code = answer.as_ref().map(|e| e.code.as_str());
            assert_eq!(code, Some("not_found"), "call {call}");
        }
        // And a fork point that is no turn of the session.
        let session = rig.session().await;
        let refused = sdk
            .fork(
                &session,
                ForkAt::After("trn_9999".into()),
                ForkReason::Branch,
            )
            .await;
        let code = refused.err().map(|e| e.code);
        assert_eq!(code, Some("not_at_turn_boundary".into()));
    });
}

#[test]
fn a_long_catalog_lists_every_chat_model() {
    let Some(rig) = Rig::opted_in("a_long_catalog_lists_every_chat_model") else {
        return;
    };
    let count = scaled(500);
    for n in 0..count {
        rig.host.engine().models().add(ModelInfo {
            id: format!("chat-{n:04}"),
            name: format!("Chat {n}"),
            context_length: Some(8_192),
            capabilities: vec!["chat".into()],
            remote: false,
            recommended: false,
        });
    }
    rig.run(async {
        let started = Instant::now();
        let catalog = within(60, rig.sdk.models()).await.expect("models");
        // The built-in chat model and the ones added.
        assert_eq!(catalog.options().len(), count + 1);
        let calls = rig.host.engine().calls();
        let asked = calls.iter().filter(|c| c.method == "models.info").count();
        println!(
            "stress: catalog of {count} models: {:?}, {asked} models.info calls",
            started.elapsed()
        );
    });
}

/// stress-report S3.
#[test]
#[ignore = "known breakage: stress-report S3"]
fn a_call_gives_up_when_the_engine_stays_silent() {
    let rig = Rig::new();
    rig.run(async {
        let session = rig.session().await;
        rig.host
            .engine()
            .slow(Interface::Agents, Duration::from_secs(3_600));
        let answer = maybe(20, rig.sdk.send(&session, text("Hello"))).await;
        let answer = answer.expect("no answer and no error after 20 s");
        assert!(answer.is_err());
    });
}

/// stress-report S6.
#[test]
#[ignore = "known breakage: stress-report S6"]
fn a_slow_interface_does_not_hold_up_another() {
    let rig = Rig::new();
    rig.run(async {
        let session = rig.session().await;
        rig.host
            .engine()
            .slow(Interface::Agents, Duration::from_secs(5));
        let started = Instant::now();
        let slow = rig.sdk.send(&session, text("Hello"));
        let quick = async {
            let catalog = rig.sdk.models().await;
            (catalog.map(|c| c.options().len()), started.elapsed())
        };
        let (sent, (catalog, took)) = futures::join!(slow, quick);
        sent.expect("send");
        assert_eq!(catalog, Ok(1));
        assert!(took < Duration::from_secs(2), "models took {took:?}");
    });
}
