// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The connection drops and comes back while a thread is in use.

use crate::rig::*;
use conversation_host::ConversationHost;
use conversation_model::TurnState;
use conversation_model::schema::{Decision, ToolOutcome};
use futures::StreamExt as _;

impl Rig {
    /// Wait until the client is connected again.
    async fn connected(&self) {
        let mut live = self.app.client().live();
        within(30, live.wait_for(|live| live.connected))
            .await
            .expect("the client is gone");
    }
}

#[test]
fn a_thread_loses_and_repeats_nothing_across_reconnects() {
    let Some(rig) = Rig::opted_in("a_thread_loses_and_repeats_nothing_across_reconnects") else {
        return;
    };
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        let cycles = scaled(100);
        for cycle in 0..cycles {
            rig.agents().reply(&format!("Answer {cycle}"));
            within(
                30,
                rig.sdk.send(&session, text(&format!("Question {cycle}"))),
            )
            .await
            .expect("send");
            // The engine goes away with the reply still on its way.
            rig.host.engine().go_offline();
            within(30, async {
                while let Some(update) = updates.next().await {
                    thread.apply(&update);
                }
            })
            .await;
            // Calls fail at once while it is away; none waits.
            let refused = within(5, rig.sdk.send(&session, text("Anyone?"))).await;
            assert_eq!(refused.map_err(|e| e.code), Err("disconnected".into()));
            let refused = within(5, rig.sdk.subscribe(&session, 0)).await;
            assert_eq!(refused.err().map(|e| e.code), Some("disconnected".into()));

            rig.host.engine().go_online();
            rig.connected().await;
            // The view follows again from the last event it folded.
            updates = within(30, rig.sdk.subscribe(&session, thread.last_seq()))
                .await
                .expect("subscribe again");
            until(30, &mut thread, &mut updates, |t| over(t, cycle)).await;
        }
        settle(200, &mut thread, &mut updates).await;
        assert_eq!(thread.turns().len(), cycles);
        for (cycle, turn) in thread.turns().iter().enumerate() {
            assert_eq!(turn.prompt, format!("Question {cycle}"));
            assert_eq!(turn.reply(), format!("Answer {cycle}"));
            assert_eq!(turn.state, TurnState::Done);
        }
        assert_eq!(
            thread.last_seq(),
            rig.agents().log(&cross(&session)).len() as u64
        );
        assert!(rig.log_is_contiguous(&session));
        assert!(same_turns(&thread, &rig.replay(&session)));
    });
}

#[test]
fn a_call_asked_before_a_drop_is_answered_after_it() {
    let Some(rig) = Rig::opted_in("a_call_asked_before_a_drop_is_answered_after_it") else {
        return;
    };
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.offer(&session, &["act"]).await;
        rig.agents().with(|memory| {
            memory.model.calls(&[("act", "{}")]);
            memory.model.text("Done.");
        });
        within(30, rig.sdk.send(&session, text("Do it")))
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

        rig.host.engine().go_offline();
        let refused = within(5, rig.sdk.decide(&session, &asked, Decision::Allow)).await;
        assert_eq!(refused.map_err(|e| e.code), Err("disconnected".into()));
        rig.host.engine().go_online();
        rig.connected().await;

        // The approval still waits, and the answer goes through now.
        let (mut thread, mut updates) = rig.follow(&session, 0).await;
        until(30, &mut thread, &mut updates, |t| {
            t.turns()
                .first()
                .is_some_and(|turn| turn.pending_approval().is_some())
        })
        .await;
        within(30, rig.sdk.decide(&session, &asked, Decision::Allow))
            .await
            .expect("decide");
        let call = thread.turns()[0].tools[0].call.to_string();
        rig.result(&session, &call, "Created.").await;
        until(30, &mut thread, &mut updates, |t| over(t, 0)).await;
        let turn = &thread.turns()[0];
        assert_eq!(turn.state, TurnState::Done);
        assert_eq!(turn.tools[0].outcome, Some(ToolOutcome::Ok));
        assert_eq!(turn.reply(), "Done.");
    });
}
