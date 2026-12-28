// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Large and odd payloads: long messages, long replies, long titles, many
//! blocks, text that is hard to carry.

use crate::rig::*;
use conversation_host::{ConversationHost, SessionQuery};
use conversation_model::TurnState;
use conversation_model::schema::Block;
use isonomic_testkit::varied_text;

#[test]
fn long_messages_arrive_whole_and_one_too_long_for_the_model_fails_alone() {
    let Some(rig) =
        Rig::opted_in("long_messages_arrive_whole_and_one_too_long_for_the_model_fails_alone")
    else {
        return;
    };
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        // Each fits a frame; the last two do not fit the model.
        for size in [1_000, 60_000, 400_000, 900_000] {
            let long = "a".repeat(size);
            rig.turn(&session, &mut thread, &mut updates, &long).await;
            let turn = thread.turns().last().expect("a turn");
            assert_eq!(turn.prompt.len(), size);
            match size {
                0..=100_000 => assert_eq!(turn.state, TurnState::Done),
                _ => assert!(matches!(turn.state, TurnState::Failed(_))),
            }
            // The thread goes on after it.
            rig.agents().reply("Short again.");
            rig.turn(&session, &mut thread, &mut updates, "And now?")
                .await;
            let turn = thread.turns().last().expect("a turn");
            assert_eq!(turn.state, TurnState::Done);
            assert_eq!(turn.reply(), "Short again.");
            rig.forget_requests();
        }
        assert!(same_turns(&thread, &rig.replay(&session)));
    });
}

#[test]
fn long_replies_and_long_tool_results_arrive_whole() {
    let Some(rig) = Rig::opted_in("long_replies_and_long_tool_results_arrive_whole") else {
        return;
    };
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        // Never repeating, since the host stops a reply that repeats itself.
        let long = varied_text(700_000);
        rig.agents().with(|memory| {
            memory.model.text(&long);
            memory.model.text("A long reply");
        });
        rig.turn(&session, &mut thread, &mut updates, "Write a lot")
            .await;
        assert_eq!(thread.turns()[0].reply().len(), long.len());

        rig.offer(&session, &["act"]).await;
        rig.agents().with(|memory| {
            memory.model.calls(&[("act", "{}")]);
            memory.model.text("Read it.");
        });
        within(30, rig.sdk.send(&session, text("Fetch a lot")))
            .await
            .expect("send");
        until(30, &mut thread, &mut updates, |t| {
            t.turns()
                .get(1)
                .is_some_and(|turn| turn.pending_approval().is_some())
        })
        .await;
        let asked = thread.turns()[1]
            .pending_approval()
            .map(|a| a.id.clone())
            .expect("an approval waits");
        let allow = conversation_model::schema::Decision::Allow;
        within(30, rig.sdk.decide(&session, &asked, allow))
            .await
            .expect("decide");
        let call = thread.turns()[1].tools[0].call.to_string();
        rig.result(&session, &call, &"c".repeat(700_000)).await;
        until(30, &mut thread, &mut updates, |t| over(t, 1)).await;
        assert_eq!(thread.turns()[1].state, TurnState::Done);
        assert_eq!(thread.turns()[1].reply(), "Read it.");
    });
}

#[test]
fn text_that_is_hard_to_carry_comes_back_unchanged() {
    let Some(rig) = Rig::opted_in("text_that_is_hard_to_carry_comes_back_unchanged") else {
        return;
    };
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        let odd = [
            "nul \u{0} and controls \u{1}\u{7f}\u{85}",
            "right to left \u{202e}txet\u{202c} and marks e\u{301}\u{301}\u{301}",
            "astral \u{1F600}\u{10FFFF} and joiners \u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}",
            "quotes \" \\ \\u0000 </script> \r\n\t",
            "\u{feff}a byte order mark first, a line separator \u{2028} last",
        ];
        for sent in odd {
            rig.agents().reply(sent);
            rig.turn(&session, &mut thread, &mut updates, sent).await;
            let turn = thread.turns().last().expect("a turn");
            assert_eq!(turn.prompt, sent);
            assert_eq!(turn.reply(), sent);
        }
        // Two thousand blocks in one message.
        let blocks: Vec<Block> = (0..scaled(2_000))
            .map(|n| Block::text(format!("{n} ")))
            .collect();
        let index = thread.turns().len();
        within(30, rig.sdk.send(&session, blocks))
            .await
            .expect("send");
        until(30, &mut thread, &mut updates, |t| over(t, index)).await;
        assert_eq!(last_state(&thread), Some(TurnState::Done));
        assert!(same_turns(&thread, &rig.replay(&session)));
    });
}

/// stress-report S1.
#[test]
#[ignore = "known breakage: stress-report S1"]
fn a_message_over_the_frame_limit_is_refused_alone() {
    let rig = Rig::new();
    rig.run(async {
        let (other, mut other_thread, mut other_updates) = rig.open().await;
        let (session, _, _) = rig.open().await;
        let refused = within(30, rig.sdk.send(&session, text(&"a".repeat(1_100_000)))).await;
        let code = refused.expect_err("over the frame limit").code;

        // Only that call fails, and it says why.
        assert_ne!(code, "disconnected");
        assert!(
            settle(300, &mut other_thread, &mut other_updates).await,
            "another session's stream ended"
        );
        rig.turn(&other, &mut other_thread, &mut other_updates, "Hello")
            .await;
        assert_eq!(last_state(&other_thread), Some(TurnState::Done));
    });
}

/// stress-report S2.
#[test]
#[ignore = "known breakage: stress-report S2"]
fn a_reply_over_the_frame_limit_does_not_take_the_connection_with_it() {
    let rig = Rig::new();
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.agents().with(|memory| {
            memory.model.text(&"b".repeat(1_100_000));
            memory.model.text("A very long reply");
        });
        within(30, rig.sdk.send(&session, text("Write a lot")))
            .await
            .expect("send");
        settle(500, &mut thread, &mut updates).await;

        // Whatever the view shows for the reply, the turn is over for it,
        // and the engine still answers.
        let listed = maybe(5, rig.sdk.list(SessionQuery::default())).await;
        assert!(listed.is_some(), "sessions.list never answered");
        assert!(over(&thread, 0), "the turn still shows as running");
        let fresh = maybe(5, rig.sdk.subscribe(&session, thread.last_seq())).await;
        assert!(fresh.is_some(), "sessions.subscribe never answered");
    });
}

/// stress-report S2 and H7.
#[test]
#[ignore = "known breakage: stress-report S2, H7"]
fn long_titles_do_not_stop_the_list() {
    let rig = Rig::new();
    rig.run(async {
        for _ in 0..3 {
            let session = rig.session().await;
            // Refused or cut short are both fine; taken whole is not, when
            // three of them no longer fit one page.
            let _ = within(30, rig.sdk.rename(&session, "t".repeat(400_000))).await;
        }
        let listed = maybe(5, rig.sdk.list(SessionQuery::default())).await;
        let listed = listed.expect("sessions.list never answered");
        assert_eq!(listed.expect("list").len(), 3);
        assert!(maybe(5, rig.session()).await.is_some());
    });
}
