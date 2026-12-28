// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stopping a turn while the model is still answering, or while a call
//! waits for the person.

use crate::rig::*;
use conversation_host::ConversationHost;
use conversation_model::schema::runtime::INBOX_MAX;
use conversation_model::schema::{Basis, Decision, ToolOutcome};
use conversation_model::{InputState, TurnState};

#[test]
fn a_stop_mid_stream_ends_the_turn_and_the_next_one_runs() {
    let Some(rig) = Rig::opted_in("a_stop_mid_stream_ends_the_turn_and_the_next_one_runs") else {
        return;
    };
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        let rounds = scaled(200);
        for round in 0..rounds {
            // The model takes the request and says nothing.
            rig.agents()
                .with(|memory| memory.inject_hang(&cross(&session)));
            let stalled = thread.turns().len();
            within(30, rig.sdk.send(&session, text("Stall")))
                .await
                .expect("send");
            until(30, &mut thread, &mut updates, |t| {
                t.turns().len() > stalled && t.input_state() == InputState::Busy
            })
            .await;
            // Twice, as a double press sends it.
            within(30, rig.sdk.cancel(&session)).await.expect("stop");
            within(30, rig.sdk.cancel(&session)).await.expect("stop");
            until(30, &mut thread, &mut updates, |t| over(t, stalled)).await;
            assert_eq!(thread.turns()[stalled].state, TurnState::Stopped);

            rig.agents().reply(&format!("Answer {round}"));
            rig.turn(&session, &mut thread, &mut updates, "Go on").await;
            let turn = thread.turns().last().expect("a turn");
            assert_eq!(turn.state, TurnState::Done);
            assert_eq!(turn.reply(), format!("Answer {round}"));
        }
        settle(200, &mut thread, &mut updates).await;
        assert_eq!(thread.turns().len(), rounds * 2);
        assert!(rig.log_is_contiguous(&session));
        assert!(same_turns(&thread, &rig.replay(&session)));
    });
}

#[test]
fn a_stop_while_a_call_waits_denies_it_and_queued_messages_follow_in_order() {
    let Some(rig) =
        Rig::opted_in("a_stop_while_a_call_waits_denies_it_and_queued_messages_follow_in_order")
    else {
        return;
    };
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.offer(&session, &["act"]).await;
        let calls: Vec<(&str, &str)> = (0..20).map(|_| ("act", r#"{"operation":"x"}"#)).collect();
        rig.agents().with(|memory| memory.model.calls(&calls));
        within(30, rig.sdk.send(&session, text("Do all of it")))
            .await
            .expect("send");
        until(30, &mut thread, &mut updates, |t| {
            t.turns()
                .first()
                .is_some_and(|turn| turn.pending_approval().is_some())
        })
        .await;
        let asked = thread.turns()[0]
            .pending_approval()
            .map(|a| a.id.clone())
            .expect("an approval waits");

        // As many as the host takes behind a running turn.
        let queued = scaled(50).min(INBOX_MAX);
        for n in 0..queued {
            within(30, rig.sdk.send(&session, text(&format!("Queued {n}"))))
                .await
                .expect("a message queues behind the open turn");
        }
        within(30, rig.sdk.cancel(&session)).await.expect("stop");
        until(60, &mut thread, &mut updates, |t| over(t, queued)).await;

        let first = &thread.turns()[0];
        assert_eq!(first.state, TurnState::Stopped);
        assert_eq!(
            first.approvals[0].decision,
            Some((Decision::Deny, Basis::Cancelled))
        );
        assert!(
            first
                .tools
                .iter()
                .all(|t| t.outcome == Some(ToolOutcome::Cancelled))
        );
        for (n, turn) in thread.turns()[1..].iter().enumerate() {
            assert_eq!(turn.prompt, format!("Queued {n}"));
            assert_eq!(turn.state, TurnState::Done);
        }
        // Nothing waits on the engine, and a late answer changes nothing.
        let waiting = within(30, rig.calls().approvals(None)).await.expect("list");
        assert!(waiting.is_empty());
        let late = rig.sdk.decide(&session, &asked, Decision::Allow).await;
        assert_eq!(late.map_err(|e| e.code), Err("already_decided".into()));
        assert!(same_turns(&thread, &rig.replay(&session)));
    });
}

#[test]
fn stops_with_nothing_running_are_safe() {
    let Some(rig) = Rig::opted_in("stops_with_nothing_running_are_safe") else {
        return;
    };
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        for _ in 0..scaled(500) {
            within(30, rig.sdk.cancel(&session)).await.expect("stop");
        }
        rig.turn(&session, &mut thread, &mut updates, "Still there?")
            .await;
        assert_eq!(last_state(&thread), Some(TurnState::Done));
        assert_eq!(thread.turns().len(), 1);
    });
}

/// stress-report H1.
#[test]
#[ignore = "known breakage: stress-report H1"]
fn a_model_that_stalls_fails_its_turn_not_the_session() {
    let rig = Rig::new();
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.agents()
            .with(|memory| memory.inject_hang(&cross(&session)));
        within(30, rig.sdk.send(&session, text("Stall")))
            .await
            .expect("send");
        // Past the preset's hang limit (five minutes), then one watchdog look.
        rig.agents().advance(300_001);
        rig.agents().advance(1_001);
        until(30, &mut thread, &mut updates, |t| over(t, 0)).await;
        assert!(matches!(thread.turns()[0].state, TurnState::Failed(_)));
        settle(200, &mut thread, &mut updates).await;

        // The person asks again.
        let again = within(30, rig.sdk.send(&session, text("Try again"))).await;
        assert_eq!(again.map_err(|e| e.code), Ok(()));
        assert_ne!(thread.input_state(), InputState::Closed);
    });
}
