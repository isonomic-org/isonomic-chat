// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Losing the engine and coming back: following again from the last event
//! seen, calls while the connection is down, the app starting again, a
//! purged session, and the engine itself restarting.

use crate::backend::{Rig, env, setting};
use crate::steps::*;
use conversation_host::{ConversationHost, SessionQuery};
use conversation_model::{Thread, TurnState, Update};
use conversation_sdk::SdkHost;
use futures::StreamExt as _;

/// recovery.follow-from-last
#[test]
fn following_again_from_the_last_event_misses_and_repeats_nothing() {
    let rig = Rig::new();
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.turn(&session, &mut thread, &mut updates, "First").await;
        let seen = thread.last_seq();
        drop(updates);

        // Away: a turn runs while nobody follows.
        within(rig.wait(), rig.sdk.send(&session, text("Second")))
            .await
            .expect("send");
        let (_, mut again) = rig.follow(&session, seen).await;
        rig.until(&mut thread, &mut again, |t| over(t, 1)).await;
        assert_eq!(thread.turns().len(), 2);
        let (mut whole, mut replay) = rig.follow(&session, 0).await;
        rig.until(&mut whole, &mut replay, |t| over(t, 1)).await;
        let prompts = |t: &Thread| {
            t.turns()
                .iter()
                .map(|t| t.prompt.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(prompts(&thread), prompts(&whole));
        assert_eq!(thread.last_seq(), whole.last_seq());
    });
}

/// recovery.offline, recovery.back-online
#[test]
fn calls_fail_at_once_while_the_engine_is_away_and_work_after() {
    let rig = Rig::new();
    let Some(host) = rig.memory() else {
        crate::skip!(
            "a real engine's connection is dropped by restarting it (see the restart scenario)"
        );
    };
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.turn(&session, &mut thread, &mut updates, "Before")
            .await;
        host.engine().go_offline();
        let away = within(5, rig.sdk.send(&session, text("While away"))).await;
        assert_eq!(away.map_err(|e| e.code), Err("disconnected".into()));
        host.engine().go_online();
        let back = within(rig.wait(), async {
            loop {
                if rig.sdk.list(SessionQuery::default()).await.is_ok() {
                    return;
                }
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
        });
        back.await;
        let (_, mut again) = rig.follow(&session, thread.last_seq()).await;
        rig.turn(&session, &mut thread, &mut again, "After").await;
        assert_eq!(thread.turns().len(), 2);
        assert_eq!(last_state(&thread), Some(TurnState::Done));
    });
}

/// recovery.app-restart
#[test]
fn an_app_that_starts_again_finds_its_chats_and_their_history() {
    let rig = Rig::new();
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.turn(&session, &mut thread, &mut updates, "Remember this chat")
            .await;
        let again = SdkHost::new(rig.reconnect_app().await.agents());
        let listed = within(rig.wait(), again.list(SessionQuery::default()))
            .await
            .expect("list");
        assert!(listed.iter().any(|e| e.id == session));
        let mut updates = within(rig.wait(), again.subscribe(&session, 0))
            .await
            .expect("subscribe");
        let mut replayed = Thread::for_session(session.clone());
        rig.until(&mut replayed, &mut updates, |t| over(t, 0)).await;
        assert_eq!(replayed.turns()[0].prompt, "Remember this chat");
        assert_eq!(replayed.turns()[0].reply(), thread.turns()[0].reply());
    });
}

/// recovery.purge-ends
#[test]
fn a_purged_session_ends_its_stream_and_cannot_continue() {
    let rig = Rig::new();
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.turn(&session, &mut thread, &mut updates, "Short-lived")
            .await;
        let report = within(rig.wait(), rig.app.agents().purge(None))
            .await
            .expect("purge");
        assert!(report.sessions >= 1);
        let ended = within(rig.wait(), async {
            while let Some(update) = updates.next().await {
                let end = matches!(update, Update::Ended);
                thread.apply(&update);
                if end {
                    return true;
                }
            }
            false
        })
        .await;
        assert!(ended, "the stream says the session is gone");
        let send = within(rig.wait(), rig.sdk.send(&session, text("Still there?"))).await;
        assert!(send.is_err());
    });
}

/// recovery.engine-restart, recovery.open-turn-ended
#[test]
fn after_the_engine_restarts_chats_are_whole_and_go_on() {
    let rig = Rig::new();
    if rig.in_memory() {
        crate::skip!(
            "the in-memory engine does not restart; the stress suite restarts the session host over its store"
        );
    }
    let Some(restart) = setting(env::RESTART) else {
        crate::skip!("set {} to a command that restarts the engine", env::RESTART);
    };
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.turn(&session, &mut thread, &mut updates, "Before the restart")
            .await;
        let before = thread.turns()[0].reply();
        drop(updates);
        let status = std::process::Command::new("sh")
            .args(["-c", &restart])
            .status()
            .expect("run the restart command");
        assert!(status.success(), "the restart command failed: {status}");
        if let Some(shell) = rig.shell() {
            crate::backend::connected(shell, rig.wait()).await;
        }
        let back = within(rig.wait(), async {
            loop {
                if let Ok(listed) = rig.sdk.list(SessionQuery::default()).await {
                    return listed;
                }
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
        })
        .await;
        assert!(
            back.iter().any(|e| e.id == session),
            "the chat is still listed"
        );
        let (mut again, mut updates) = rig.follow(&session, 0).await;
        rig.until(&mut again, &mut updates, |t| over(t, 0)).await;
        assert_eq!(again.turns()[0].reply(), before);
        rig.turn(&session, &mut again, &mut updates, "After the restart")
            .await;
        assert_eq!(last_state(&again), Some(TurnState::Done));
    });
}

/// recovery.model-died: the model server dies part way through a reply.
/// The turn ends (failed, or done after the host tries again) and never
/// stays open; the next turn answers. `ISONOMIC_FEATURE_KILL_MODEL` is a
/// command that kills the engine's model server processes.
#[test]
fn a_model_server_that_dies_mid_reply_ends_the_turn_and_the_next_one_answers() {
    let rig = Rig::new();
    if rig.in_memory() {
        crate::skip!("the in-memory engine's model is scripted; model errors are in `turns`");
    }
    let Some(kill) = setting("ISONOMIC_FEATURE_KILL_MODEL") else {
        crate::skip!("set ISONOMIC_FEATURE_KILL_MODEL to a command that kills the model server");
    };
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        let prompt = "Write a long story, at least two thousand words, about a lighthouse.";
        within(rig.wait(), rig.sdk.send(&session, text(prompt)))
            .await
            .expect("send");
        rig.until(&mut thread, &mut updates, |t| {
            t.turns()
                .first()
                .is_some_and(|t| !t.reply().trim().is_empty())
        })
        .await;
        let status = std::process::Command::new("sh")
            .args(["-c", &kill])
            .status()
            .expect("run the kill command");
        assert!(status.success(), "the kill command failed: {status}");
        rig.until(&mut thread, &mut updates, |t| over(t, 0)).await;
        let turn = &thread.turns()[0];
        println!(
            "feature: after the model server died: {:?} {:?}, {} chars kept",
            turn.state,
            turn.error_code,
            turn.reply().len()
        );
        assert!(!turn.reply().trim().is_empty(), "what was written is kept");
        rig.turn(
            &session,
            &mut thread,
            &mut updates,
            "Say hello in one word.",
        )
        .await;
        assert_eq!(last_state(&thread), Some(TurnState::Done));
    });
}
