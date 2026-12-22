// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Long threads: ten thousand events and more in one session.

use crate::rig::*;
use conversation_host::ConversationHost;
use conversation_model::TurnState;
use std::time::{Duration, Instant};

#[test]
fn ten_thousand_events_fold_the_same_live_and_replayed() {
    let Some(rig) = Rig::opted_in("ten_thousand_events_fold_the_same_live_and_replayed") else {
        return;
    };
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        let turns = scaled(1_500);
        let started = Instant::now();
        // Nothing is scripted: the model answers "OK." each time, and the
        // same for the title and for each summary the engine asks for once
        // the thread outgrows the model's window.
        for n in 0..turns {
            rig.turn(
                &session,
                &mut thread,
                &mut updates,
                &format!("Question {n}"),
            )
            .await;
            rig.forget_requests();
        }
        let wrote = started.elapsed();
        until(30, &mut thread, &mut updates, |t| t.title().is_some()).await;
        let events = rig.agents().log(&cross(&session)).len() as u64;
        until(30, &mut thread, &mut updates, |t| t.last_seq() == events).await;
        if turns >= 1_500 {
            assert!(events >= 10_000, "only {events} events");
        }
        assert!(rig.log_is_contiguous(&session));
        assert_eq!(thread.turns().len(), turns);
        for (n, turn) in thread.turns().iter().enumerate() {
            assert_eq!(turn.prompt, format!("Question {n}"));
            assert_eq!(turn.reply(), "OK.");
            assert_eq!(turn.state, TurnState::Done);
        }

        // The whole thread again, from the start.
        let started = Instant::now();
        let (mut again, mut replayed) = rig.follow(&session, 0).await;
        until(60, &mut again, &mut replayed, |t| t.last_seq() == events).await;
        let reread = started.elapsed();
        assert!(same_turns(&thread, &again));
        assert!(same_turns(&thread, &rig.replay(&session)));

        // From the middle: exactly the rest, nothing twice.
        let middle = events / 2;
        let mut rest = within(30, rig.sdk.subscribe(&session, middle))
            .await
            .expect("subscribe");
        let mut seqs = Vec::new();
        while seqs.len() < (events - middle) as usize {
            use futures::StreamExt as _;
            let update = within(30, rest.next()).await.expect("the stream ended");
            if let conversation_model::Update::Event(event) = update {
                seqs.push(event.seq);
            }
        }
        assert!(seqs.iter().copied().eq(middle + 1..=events));
        println!(
            "stress: long thread: {turns} turns, {events} events, written in {wrote:?}, \
             read again from the start in {reread:?}"
        );
    });
}

/// stress-report H3.
#[test]
#[ignore = "known breakage: stress-report H3"]
fn a_turn_costs_the_same_late_in_a_long_thread() {
    let rig = Rig::new();
    rig.run(async {
        let session = rig.session().await;
        let (laps, per_lap) = (6, scaled(500));
        let mut times = Vec::new();
        for _ in 0..laps {
            let mut lap = Duration::ZERO;
            for n in 0..per_lap {
                let started = Instant::now();
                within(30, rig.sdk.send(&session, text(&format!("Question {n}"))))
                    .await
                    .expect("send");
                lap += started.elapsed();
                rig.forget_requests();
            }
            times.push(lap);
        }
        let events = rig.agents().log(&cross(&session)).len();
        println!("stress: turn cost: {per_lap} turns per lap, {events} events, laps {times:?}");
        let (first, last) = (times[0], times[laps - 1]);
        assert!(
            last <= first * 3,
            "the last {per_lap} turns took {last:?}, the first {first:?}"
        );
    });
}

/// Whether the engine asked the model for a summary in `session`.
fn summarized(rig: &Rig, session: &conversation_model::schema::SessionId) -> bool {
    rig.agents().log(&cross(session)).iter().any(|event| {
        serde_json::to_string(&event.event)
            .is_ok_and(|json| json.contains(r#""purpose":"summary""#))
    })
}

/// stress-report H8.
#[test]
#[ignore = "known breakage: stress-report H8"]
fn a_summary_that_fails_does_not_fail_the_persons_turn() {
    use isonomic_proto::agents::ErrorInfo;
    let long = "medium ".repeat(1_000);
    // How many turns of this size it takes before the engine summarises.
    let rig = Rig::new();
    let needed = rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        while !summarized(&rig, &session) {
            assert!(thread.turns().len() < 200, "no summary in 200 turns");
            rig.turn(&session, &mut thread, &mut updates, &long).await;
        }
        thread.turns().len()
    });

    // The same thread again; this time the model fails the summary once.
    let rig = Rig::new();
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        for _ in 1..needed {
            rig.turn(&session, &mut thread, &mut updates, &long).await;
        }
        assert!(!summarized(&rig, &session));
        rig.agents().with(|memory| {
            let failed = ErrorInfo::new("model.bad", "The model could not answer.");
            memory.model.push(vec![Err(failed)]);
            memory.model.text("The answer.");
        });
        rig.turn(&session, &mut thread, &mut updates, &long).await;
        assert!(summarized(&rig, &session));
        let turn = thread.turns().last().expect("a turn");
        assert_eq!(
            turn.state,
            TurnState::Done,
            "the turn failed with the summary"
        );
        assert_eq!(turn.reply(), "The answer.");
    });
}
