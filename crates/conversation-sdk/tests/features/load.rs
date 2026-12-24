// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The model service under load, on a real engine: several chats asking at
//! once all answer, each its own question, and a stop in one of them while
//! the others write leaves the rest to finish. The in-memory engine's
//! version of this, at a much larger scale, is the stress suite.
//!
//! `ISONOMIC_FEATURE_LOAD` sets how many chats ask at once (default 6).

use crate::backend::{Rig, setting};
use crate::steps::*;
use conversation_host::ConversationHost;
use conversation_model::{Thread, TurnState};
use futures::future::join_all;
use std::time::Instant;

fn chats() -> usize {
    setting("ISONOMIC_FEATURE_LOAD")
        .and_then(|s| s.parse().ok())
        .unwrap_or(6)
        .max(2)
}

/// The number chat `i` is asked to repeat, so no sum can go wrong and words
/// that reached another chat are seen. Four digits each, up to 240 chats.
fn own(i: usize) -> String {
    (1_000 + 37 * i).to_string()
}

/// All a chat was told by the model: its reply, its reasoning and what it
/// was asked.
fn said(thread: &Thread) -> String {
    let turn = &thread.turns()[0];
    let asked = turn.asks.iter();
    let asked = asked.map(|a| format!(" {} {:?} {:?}", a.prompt, a.choices, a.input));
    turn.reply() + " " + &turn.thinking() + &asked.collect::<String>()
}

/// load.many-at-once, load.stop-one: every chat answers its own question
/// while the others write; a stop in the first ends only that one.
#[test]
fn several_chats_asking_at_once_each_get_their_own_answer() {
    let rig = Rig::new();
    if rig.in_memory() {
        crate::skip!("the stress suite loads the in-memory engine");
    }
    let n = chats();
    rig.run(async {
        let mut open = Vec::new();
        for _ in 0..n {
            open.push(rig.open().await);
        }
        let started = Instant::now();
        for (i, (session, ..)) in open.iter().enumerate() {
            let prompt = format!("Reply with the number {} and nothing else.", own(i));
            within(rig.wait(), rig.sdk.send(session, text(&prompt)))
                .await
                .expect("send");
        }
        let (first, rest) = open.split_first_mut().expect("chats");
        within(rig.wait(), rig.sdk.cancel(&first.0))
            .await
            .expect("stop");
        let runs = rest.iter_mut().map(|(session, thread, updates)| async {
            rig.finish(session, thread, updates, 0).await;
            started.elapsed().as_secs_f64()
        });
        let times = join_all(runs).await;
        rig.until(&mut first.1, &mut first.2, |t| over(t, 0)).await;
        println!(
            "feature: {n} chats at once: the last answered after {:.1} s; each after {:?}",
            times.iter().cloned().fold(0.0, f64::max),
            times.iter().map(|t| format!("{t:.1}")).collect::<Vec<_>>()
        );
        let stopped = &first.1.turns()[0];
        assert!(
            matches!(stopped.state, TurnState::Stopped | TurnState::Done),
            "the stopped chat ended: {:?}",
            stopped.state
        );
        for (i, (_, thread, _)) in open.iter().enumerate() {
            let said = said(thread);
            for other in (0..n).filter(|other| *other != i) {
                assert!(
                    !said.contains(&own(other)),
                    "chat {i} shows chat {other}'s number: {said:?}"
                );
            }
        }
        for (i, (_, thread, _)) in open.iter().enumerate().skip(1) {
            let turn = &thread.turns()[0];
            assert_eq!(
                turn.state,
                TurnState::Done,
                "chat {i}: {}",
                where_it_stands(thread)
            );
            assert!(
                turn.reply().contains(&own(i)),
                "chat {i} answers with its own number ({}): {:?}",
                own(i),
                turn.reply()
            );
        }
    });
}
