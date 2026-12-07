// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Many sessions and many turns at once.

use crate::rig::*;
use conversation_host::{ConversationHost, SessionQuery};
use conversation_model::{InputState, Thread, TurnState};
use std::collections::BTreeMap;
use std::time::Instant;

const ROUNDS: usize = 5;

/// Fold `session` from the start and check it holds `ROUNDS` finished
/// turns, in the order they were sent.
async fn check(sdk: &conversation_sdk::SdkHost, session: &conversation_model::schema::SessionId) {
    let mut updates = within(30, sdk.subscribe(session, 0))
        .await
        .expect("subscribe");
    let mut thread = Thread::for_session(session.clone());
    until(30, &mut thread, &mut updates, |t| over(t, ROUNDS - 1)).await;
    for (round, turn) in thread.turns().iter().enumerate() {
        assert_eq!(turn.prompt, format!("Round {round}"));
        assert_eq!(turn.state, TurnState::Done);
    }
}

#[test]
fn many_sessions_take_turns_at_once_on_one_connection() {
    let Some(rig) = Rig::opted_in("many_sessions_take_turns_at_once_on_one_connection") else {
        return;
    };
    rig.run(async {
        let count = scaled(300);
        let started = Instant::now();
        let sessions = futures::future::join_all((0..count).map(|_| rig.session())).await;
        for round in 0..ROUNDS {
            let prompt = format!("Round {round}");
            let sends = sessions.iter().map(|s| rig.sdk.send(s, text(&prompt)));
            let sent = within(120, futures::future::join_all(sends)).await;
            assert!(sent.iter().all(Result::is_ok), "a send was refused");
        }
        let took = started.elapsed();
        for session in &sessions {
            check(&rig.sdk, session).await;
            assert!(rig.log_is_contiguous(session));
        }

        // Every session lists, newest first, however many pages it takes.
        let listed = within(30, rig.sdk.list(SessionQuery::default()))
            .await
            .expect("list");
        assert_eq!(listed.len(), count);
        assert!(
            listed
                .windows(2)
                .all(|w| w[0].updated_at >= w[1].updated_at)
        );
        let some = SessionQuery {
            limit: 7,
            ..Default::default()
        };
        let few = within(30, rig.sdk.list(some)).await.expect("list");
        assert_eq!(few.len(), count.min(7));

        within(120, rig.sdk.archive_many(&sessions))
            .await
            .expect("archive");
        let left = within(30, rig.sdk.list(SessionQuery::default()))
            .await
            .expect("list");
        assert!(left.is_empty());
        println!("stress: {count} sessions, {ROUNDS} turns each at once: {took:?}");
    });
}

#[test]
fn several_clients_drive_their_own_sessions_from_their_own_threads() {
    let Some(rig) =
        Rig::opted_in("several_clients_drive_their_own_sessions_from_their_own_threads")
    else {
        return;
    };
    let (clients, each) = (8, scaled(25));
    let started = Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..clients {
            let (agents, engine) = (rig.calls(), rig.agents());
            let runtime = rig.host.runtime().clone();
            let new = rig.new_session();
            scope.spawn(move || {
                let sdk = sdk_over(agents, engine);
                runtime.block_on(async {
                    let mut sessions = Vec::new();
                    for _ in 0..each {
                        let create = sdk.create(new.clone());
                        sessions.push(within(60, create).await.expect("create"));
                    }
                    for round in 0..ROUNDS {
                        for session in &sessions {
                            within(60, sdk.send(session, text(&format!("Round {round}"))))
                                .await
                                .expect("send");
                        }
                    }
                    for session in &sessions {
                        check(&sdk, session).await;
                    }
                });
            });
        }
    });
    let listed = rig
        .run(within(30, rig.sdk.list(SessionQuery::default())))
        .expect("list");
    assert_eq!(listed.len(), clients * each);
    println!(
        "stress: {clients} clients on their own threads, {each} sessions each, \
         {ROUNDS} turns each: {:?}",
        started.elapsed()
    );
}

#[test]
fn sends_stops_and_continues_race_on_one_session() {
    let Some(rig) = Rig::opted_in("sends_stops_and_continues_race_on_one_session") else {
        return;
    };
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        let count = scaled(400);
        let calls = (0..count).map(|n| {
            let (sdk, session) = (rig.sdk.clone(), session.clone());
            async move {
                let done = match n % 4 {
                    0 | 1 => sdk.send(&session, text(&format!("Message {n}"))).await,
                    2 => sdk.cancel(&session).await,
                    _ => sdk.resume(&session).await,
                };
                done.map_err(|refused| refused.code)
            }
        });
        let mut answers = BTreeMap::<String, usize>::new();
        for answer in within(120, futures::future::join_all(calls)).await {
            let key = answer.err().unwrap_or_else(|| "ok".into());
            *answers.entry(key).or_default() += 1;
        }
        // A send and a stop always succeed; a continue with nothing to
        // continue is refused, and that is the only refusal.
        let refused = answers.remove("continue_refused").unwrap_or(0);
        assert_eq!(answers.remove("ok").unwrap_or(0) + refused, count);
        assert!(answers.is_empty(), "unexpected answers: {answers:?}");

        let sent = count.div_ceil(2);
        until(60, &mut thread, &mut updates, |t| over(t, sent - 1)).await;
        settle(200, &mut thread, &mut updates).await;
        assert_eq!(thread.turns().len(), sent);
        assert!(thread.turns().iter().all(|t| !t.state.is_open()));
        assert_eq!(thread.input_state(), InputState::Ready);
        assert!(rig.log_is_contiguous(&session));
        assert!(same_turns(&thread, &rig.replay(&session)));
    });
}
