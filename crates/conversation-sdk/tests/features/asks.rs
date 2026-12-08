// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Questions the model asks the person (`ask_user`): answered with a
//! choice or their own words, skipped, or passed over by a new message.
//! Nothing is ever answered for them.

use crate::backend::Rig;
use crate::steps::*;
use conversation_host::{ConversationHost, UpdateStream};
use conversation_model::schema::{QuestionId, SessionId};
use conversation_model::{AskState, Reply, Thread, TurnState};

/// A real engine does not offer `ask_user` yet, so the model never asks.
const ASK_USER_NOT_OFFERED: &str = "isonomic-capsule#118";
const NOT_ASKED: &str = "the model did not ask";

fn open_ask(thread: &Thread) -> Option<QuestionId> {
    thread.turns().last()?.open_ask().map(|ask| ask.id.clone())
}

/// A session where the model asks which city, with two choices.
async fn asked(rig: &Rig, model: Option<&str>, then: &str) -> (SessionId, Thread, UpdateStream) {
    let (session, mut thread, mut updates) = rig.open_on(model).await;
    rig.script(|memory| {
        let input = r#"{"prompt":"Which city?","options":[{"id":"lis","label":"Lisbon"},{"id":"por","label":"Porto"}]}"#;
        memory.model.calls(&[("ask_user", input)]);
        memory.model.text(then);
    });
    let prompt = "Before you plan my trip, use the ask_user tool to ask me which \
                  city I want, Lisbon or Porto. Ask with the tool; do not guess.";
    within(rig.wait(), rig.sdk.send(&session, text(prompt)))
        .await
        .expect("send");
    // A real model that cannot ask may reach for another tool instead,
    // one that waits for an approval: that is a failure to ask too.
    rig.until(&mut thread, &mut updates, |t| {
        open_ask(t).is_some()
            || over(t, 0)
            || t.turns()
                .first()
                .is_some_and(|t| t.pending_approval().is_some())
    })
    .await;
    assert!(
        open_ask(&thread).is_some(),
        "the model did not ask; it answered {:?} and called {:?}",
        thread.turns()[0].reply(),
        thread.turns()[0]
            .tools
            .iter()
            .map(|t| t.tool.as_str())
            .collect::<Vec<_>>()
    );
    (session, thread, updates)
}

/// asks.choice, asks.answer-shown
#[test]
fn a_question_answered_with_a_choice_goes_on_with_that_answer() {
    let rig = Rig::new();
    rig.run_known(ASK_USER_NOT_OFFERED, NOT_ASKED, async {
        for model in rig.models_under_test().await {
            let (session, mut thread, mut updates) =
                asked(&rig, model.as_deref(), "Lisbon it is.").await;
            let question = open_ask(&thread).expect("asked");
            let ask = thread.turns()[0].open_ask().expect("open").clone();
            assert!(!ask.prompt.is_empty());
            let pick = ask
                .choices
                .iter()
                .find(|c| c.label.contains("Lisbon"))
                .map(|c| c.id.clone());
            let reply = Reply::Answered {
                selected: pick.into_iter().collect(),
                text: Some("Lisbon".into()),
            };
            within(rig.wait(), rig.sdk.answer(&session, &question, reply))
                .await
                .expect("answer");
            rig.until(&mut thread, &mut updates, |t| over(t, 0)).await;
            let turn = &thread.turns()[0];
            assert_eq!(turn.state, TurnState::Done, "{}", label(&model));
            assert!(matches!(turn.asks[0].state, AskState::Answered { .. }));
            assert!(
                turn.asks[0]
                    .answer_text()
                    .is_some_and(|a| a.contains("Lisbon"))
            );
        }
    });
}

/// asks.skip
#[test]
fn a_skipped_question_is_sent_as_no_answer() {
    let rig = Rig::new();
    rig.run_known(ASK_USER_NOT_OFFERED, NOT_ASKED, async {
        let (session, mut thread, mut updates) = asked(&rig, None, "I'll pick for you.").await;
        let question = open_ask(&thread).expect("asked");
        within(
            rig.wait(),
            rig.sdk.answer(&session, &question, Reply::Skipped),
        )
        .await
        .expect("skip");
        rig.until(&mut thread, &mut updates, |t| over(t, 0)).await;
        assert_eq!(thread.turns()[0].asks[0].state, AskState::Unanswered);
    });
}

/// asks.moved-on
#[test]
fn a_new_message_instead_of_an_answer_leaves_it_unanswered_and_is_sent() {
    let rig = Rig::new();
    rig.run_known(ASK_USER_NOT_OFFERED, NOT_ASKED, async {
        let (session, mut thread, mut updates) = asked(&rig, None, "Fine.").await;
        let question = open_ask(&thread).expect("asked");
        within(
            rig.wait(),
            rig.sdk.answer(&session, &question, Reply::MovedOn),
        )
        .await
        .expect("no answer");
        rig.script(|memory| memory.model.text("Porto, then."));
        within(rig.wait(), rig.sdk.send(&session, text("Actually, Porto.")))
            .await
            .expect("send");
        rig.until(&mut thread, &mut updates, |t| over(t, 1)).await;
        assert_eq!(thread.turns()[0].asks[0].state, AskState::Unanswered);
        assert_eq!(thread.turns()[1].prompt, "Actually, Porto.");
    });
}

/// asks.answer-twice
#[test]
fn a_question_answered_twice_is_refused_the_second_time() {
    let rig = Rig::new();
    rig.run_known(ASK_USER_NOT_OFFERED, NOT_ASKED, async {
        let (session, mut thread, mut updates) = asked(&rig, None, "Lisbon.").await;
        let question = open_ask(&thread).expect("asked");
        let reply = Reply::Answered {
            selected: vec![],
            text: Some("Lisbon".into()),
        };
        within(
            rig.wait(),
            rig.sdk.answer(&session, &question, reply.clone()),
        )
        .await
        .expect("answer");
        rig.until(&mut thread, &mut updates, |t| over(t, 0)).await;
        let again = within(rig.wait(), rig.sdk.answer(&session, &question, reply)).await;
        assert!(again.is_err(), "a second answer is refused");
    });
}
