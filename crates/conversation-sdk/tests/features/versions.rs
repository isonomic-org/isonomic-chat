// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Versions of a reply: try again, edit a prompt, branch. Each is a fork
//! that shares the history before it, lists its parent, leaves the parent
//! as it was, and sends the model only the path it is on.

use crate::backend::Rig;
use crate::steps::*;
use conversation_host::{ConversationHost, ForkAt, SessionQuery};
use conversation_model::TurnState;
use conversation_model::schema::{ForkReason, SessionId};

/// The text of the last request the scripted model was sent.
fn last_request(rig: &Rig) -> Option<String> {
    let agents = rig.agents()?;
    agents.with(|memory| {
        let requests = memory
            .model
            .requests
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        requests
            .iter()
            .rev()
            .find(|r| !r.messages.is_empty() && !r.system.contains("title"))
            .map(|r| String::from_utf8_lossy(&r.bytes()).into_owned())
    })
}

async fn parent_of(rig: &Rig, fork: &SessionId) -> Option<(SessionId, u64)> {
    let entries = within(rig.wait(), rig.sdk.list(SessionQuery::default()))
        .await
        .expect("list");
    entries.into_iter().find(|e| &e.id == fork)?.forked_from
}

/// versions.regenerate, versions.selected-path
#[test]
fn trying_a_reply_again_forks_before_its_turn_and_sends_only_that_path() {
    let rig = Rig::new();
    let scripted = rig.script(|memory| {
        memory.model.text("Start with the harbour.");
        memory.model.text("A title");
        memory.model.text("Then the old town.");
        memory.model.text("Then the castle, instead.");
    });
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.turn(&session, &mut thread, &mut updates, "Where should I start?")
            .await;
        rig.turn(&session, &mut thread, &mut updates, "And after that?")
            .await;
        let second = thread.turns()[1].ids[0].clone();
        let first_reply = thread.turns()[1].reply();

        let at = ForkAt::Before(second);
        let fork = within(
            rig.wait(),
            rig.sdk.fork(&session, at, ForkReason::Regenerate),
        )
        .await
        .expect("fork");
        assert_ne!(fork, session);
        let (parent, shared) = parent_of(&rig, &fork)
            .await
            .expect("a fork lists its parent");
        assert_eq!(parent, session);
        assert!(shared > 0 && shared < thread.last_seq());

        let (mut version, mut stream) = rig.follow(&fork, 0).await;
        rig.turn(&fork, &mut version, &mut stream, "And after that?")
            .await;
        let again = version.turns().last().expect("a turn");
        assert_eq!(again.state, TurnState::Done);
        if scripted {
            assert_eq!(again.reply(), "Then the castle, instead.");
            let sent = last_request(&rig).expect("a request");
            assert!(
                sent.contains("Where should I start?"),
                "the shared turn is sent"
            );
            assert!(
                !sent.contains("Then the old town."),
                "the replaced reply is not"
            );
        }

        // The parent is as it was.
        let (mut old, mut replay) = rig.follow(&session, 0).await;
        rig.until(&mut old, &mut replay, |t| over(t, 1)).await;
        assert_eq!(old.turns().len(), 2);
        assert_eq!(old.turns()[1].reply(), first_reply);
    });
}

/// versions.edit
#[test]
fn an_edited_prompt_forks_with_reason_edit_and_runs_the_new_words() {
    let rig = Rig::new();
    let scripted = rig.script(|memory| {
        memory.model.text("Paris is lovely in spring.");
        memory.model.text("A title");
        memory.model.text("Rome is lovely in autumn.");
    });
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.turn(&session, &mut thread, &mut updates, "Tell me about Paris")
            .await;
        let first = thread.turns()[0].ids[0].clone();
        let fork = within(
            rig.wait(),
            rig.sdk
                .fork(&session, ForkAt::Before(first), ForkReason::Edit),
        )
        .await
        .expect("fork");
        let (parent, _) = parent_of(&rig, &fork).await.expect("a parent");
        assert_eq!(parent, session);
        let (mut version, mut stream) = rig.follow(&fork, 0).await;
        rig.turn(&fork, &mut version, &mut stream, "Tell me about Rome")
            .await;
        let edited = version.turns().last().expect("a turn");
        assert_eq!(edited.prompt, "Tell me about Rome");
        assert_eq!(edited.state, TurnState::Done);
        if scripted {
            let sent = last_request(&rig).expect("a request");
            assert!(sent.contains("Tell me about Rome"));
            assert!(
                !sent.contains("Tell me about Paris"),
                "the old prompt is not sent"
            );
        }
    });
}

/// versions.branch
#[test]
fn a_branch_after_a_turn_keeps_it_and_goes_its_own_way() {
    let rig = Rig::new();
    let scripted = rig.script(|memory| {
        memory.model.text("Pack light.");
        memory.model.text("A title");
        memory.model.text("Bring a raincoat.");
    });
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.turn(&session, &mut thread, &mut updates, "Packing tips?")
            .await;
        let first = thread.turns()[0].ids[0].clone();
        let fork = within(
            rig.wait(),
            rig.sdk
                .fork(&session, ForkAt::After(first), ForkReason::Branch),
        )
        .await
        .expect("fork");
        let (_, shared) = parent_of(&rig, &fork).await.expect("a parent");
        assert!(shared >= thread.turns()[0].start_seq);
        let (mut branch, mut stream) = rig.follow(&fork, 0).await;
        rig.turn(&fork, &mut branch, &mut stream, "And for rain?")
            .await;
        if scripted {
            let sent = last_request(&rig).expect("a request");
            assert!(sent.contains("Packing tips?") && sent.contains("Pack light."));
            assert!(sent.contains("And for rain?"));
        }
        // The parent did not get the branch's turn.
        let (mut old, mut replay) = rig.follow(&session, 0).await;
        rig.until(&mut old, &mut replay, |t| over(t, 0)).await;
        assert!(rig.settle(200, &mut old, &mut replay).await);
        assert_eq!(old.turns().len(), 1);
    });
}

/// versions.fork-refused
#[test]
fn a_fork_at_a_turn_that_does_not_exist_is_refused() {
    let rig = Rig::new();
    rig.run(async {
        let session = rig.session().await;
        let at = ForkAt::After(conversation_model::schema::TurnId("no-such-turn".into()));
        let refused = within(rig.wait(), rig.sdk.fork(&session, at, ForkReason::Branch)).await;
        assert!(refused.is_err());
    });
}
