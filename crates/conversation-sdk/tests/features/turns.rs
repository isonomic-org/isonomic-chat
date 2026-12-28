// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A turn from send to its end: the reply, streaming, a queued message,
//! stop, continue, the output limit, reasoning, refusals and model errors.

use crate::backend::Rig;
use crate::steps::*;
use conversation_host::ConversationHost;
use conversation_model::schema::runtime::RETRY_WAIT_FIRST_MS;
use conversation_model::{InputState, Thread, TurnState, Update};
use futures::StreamExt as _;
use harness_host::ModelChunk;
use harness_log::ModelStop;
use isonomic_proto::agents::ErrorInfo;

fn done(stop: ModelStop) -> ModelChunk {
    ModelChunk::Done {
        stop,
        usage: Default::default(),
    }
}

/// turn.send, turn.reply, turn.replay
#[test]
fn every_model_answers_a_turn_and_the_reply_reads_the_same_replayed() {
    let rig = Rig::new();
    let scripted = rig.script(|memory| memory.model.text("Four."));
    rig.run(async {
        for model in rig.models_under_test().await {
            let (session, mut thread, mut updates) = rig.open_on(model.as_deref()).await;
            rig.turn(&session, &mut thread, &mut updates, "What is two plus two?")
                .await;
            let turn = &thread.turns()[0];
            assert_eq!(turn.state, TurnState::Done, "{}", label(&model));
            assert!(!turn.reply().trim().is_empty(), "{} replied", label(&model));
            if scripted {
                assert_eq!(turn.reply(), "Four.");
            }
            assert_eq!(thread.input_state(), InputState::Ready);
            println!("feature: {} answered: {:?}", label(&model), turn.reply());

            let (mut again, mut replay) = rig.follow(&session, 0).await;
            rig.until(&mut again, &mut replay, |t| over(t, 0)).await;
            assert_eq!(again.turns()[0].reply(), thread.turns()[0].reply());
            assert_eq!(again.turns()[0].prompt, "What is two plus two?");
        }
    });
}

/// turn.stream
#[test]
fn a_reply_streams_before_it_is_committed() {
    let rig = Rig::new();
    rig.script(|memory| {
        memory.model.push(vec![
            Ok(ModelChunk::Text("One, ".into())),
            Ok(ModelChunk::Text("two, ".into())),
            Ok(ModelChunk::Text("three.".into())),
            Ok(done(ModelStop::End)),
        ])
    });
    rig.run(async {
        for model in rig.models_under_test().await {
            let (session, mut thread, mut updates) = rig.open_on(model.as_deref()).await;
            within(rig.wait(), rig.sdk.send(&session, text("Count to three")))
                .await
                .expect("send");
            let (mut deltas, mut events) = (0, 0);
            within(rig.wait(), async {
                while !over(&thread, 0) {
                    let update = updates.next().await.expect("the stream ended early");
                    match &update {
                        Update::Delta(_) => deltas += 1,
                        Update::Event(_) => events += 1,
                        Update::Ended => panic!("the session ended"),
                        update => panic!("unexpected {update:?}"),
                    }
                    thread.apply(&update);
                }
            })
            .await;
            println!(
                "feature: {}: {deltas} deltas, {events} events",
                label(&model)
            );
            assert!(events > 0);
            assert!(!thread.turns()[0].reply().is_empty());
        }
    });
}

/// turn.queue
#[test]
fn a_message_sent_while_a_turn_runs_follows_it_in_order() {
    let rig = Rig::new();
    rig.script(|memory| {
        memory.model.text("First answer.");
        memory.model.text("A title");
        memory.model.text("Second answer.");
    });
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        within(rig.wait(), rig.sdk.send(&session, text("Say one.")))
            .await
            .expect("send");
        within(rig.wait(), rig.sdk.send(&session, text("Say two.")))
            .await
            .expect("send");
        rig.finish(&session, &mut thread, &mut updates, 0).await;
        rig.finish(&session, &mut thread, &mut updates, 1).await;
        let prompts: Vec<_> = thread.turns().iter().map(|t| t.prompt.as_str()).collect();
        assert_eq!(prompts, ["Say one.", "Say two."]);
        assert!(thread.turns().iter().all(|t| t.state == TurnState::Done));
    });
}

/// Send something that takes a while and wait until it is running.
async fn start_long(
    rig: &Rig,
    session: &conversation_model::schema::SessionId,
    thread: &mut Thread,
    updates: &mut conversation_host::UpdateStream,
) -> usize {
    let index = thread.turns().len();
    if let Some(agents) = rig.agents() {
        agents.with(|memory| memory.inject_hang(&cross(session)));
    }
    let prompt = "Write a long story, at least two thousand words, about a lighthouse.";
    within(rig.wait(), rig.sdk.send(session, text(prompt)))
        .await
        .expect("send");
    // A real model takes a while before its first word, and a stop before
    // it leaves nothing to continue: wait for some text there.
    let words = !rig.in_memory();
    rig.until(thread, updates, |t| {
        t.turns().len() > index
            && t.input_state() == InputState::Busy
            && (!words || !t.turns()[index].reply().trim().is_empty())
    })
    .await;
    index
}

/// turn.stop, turn.stop-repeat, turn.stop-idle
#[test]
fn a_stop_ends_the_turn_keeps_what_was_written_and_is_safe_to_repeat() {
    let rig = Rig::new();
    rig.run(async {
        for model in rig.models_under_test().await {
            let (session, mut thread, mut updates) = rig.open_on(model.as_deref()).await;
            // With nothing running, a stop does nothing and is not an error.
            within(rig.wait(), rig.sdk.cancel(&session))
                .await
                .expect("an idle stop");
            let index = start_long(&rig, &session, &mut thread, &mut updates).await;
            within(rig.wait(), rig.sdk.cancel(&session))
                .await
                .expect("stop");
            within(rig.wait(), rig.sdk.cancel(&session))
                .await
                .expect("again");
            rig.until(&mut thread, &mut updates, |t| over(t, index))
                .await;
            assert_eq!(
                thread.turns()[index].state,
                TurnState::Stopped,
                "{}",
                label(&model)
            );
            assert!(thread.turns()[index].state.can_continue());

            // The next message runs.
            rig.script(|memory| memory.model.text("Short this time."));
            rig.turn(
                &session,
                &mut thread,
                &mut updates,
                "Just one line, please.",
            )
            .await;
            assert_eq!(last_state(&thread), Some(TurnState::Done));
        }
    });
}

/// turn.continue, turn.continue-refused
#[test]
fn a_stopped_reply_continues_in_the_same_turn_and_a_finished_one_cannot() {
    let rig = Rig::new();
    let scripted = rig.script(|memory| {
        memory.model.push(vec![
            Ok(ModelChunk::Text("The keeper climbed ".into())),
            Ok(done(ModelStop::MaxTokens)),
        ]);
        memory.model.text("A title");
        memory.model.text("the stairs at dusk.");
    });
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        if scripted {
            rig.turn(&session, &mut thread, &mut updates, "Begin a story")
                .await;
            assert_eq!(thread.turns()[0].state, TurnState::Truncated);
        } else {
            start_long(&rig, &session, &mut thread, &mut updates).await;
            within(rig.wait(), rig.sdk.cancel(&session))
                .await
                .expect("stop");
            rig.until(&mut thread, &mut updates, |t| over(t, 0)).await;
        }
        let before = thread.turns()[0].reply();
        within(rig.wait(), rig.sdk.resume(&session))
            .await
            .expect("continue");
        rig.until(&mut thread, &mut updates, |t| {
            t.turns()[0].ids.len() > 1 && over(t, 0)
        })
        .await;
        assert_eq!(thread.turns().len(), 1, "a continue is the same turn");
        let after = thread.turns()[0].reply();
        assert!(after.starts_with(&before) && after.len() >= before.len());
        if scripted {
            assert_eq!(after, "The keeper climbed the stairs at dusk.");
            assert_eq!(thread.turns()[0].state, TurnState::Done);
            // Nothing is left to continue.
            let refused = within(rig.wait(), rig.sdk.resume(&session)).await;
            assert!(refused.is_err(), "a finished reply does not continue");
        }
    });
}

/// turn.reasoning
#[test]
fn reasoning_is_kept_apart_from_the_answer_and_timed() {
    let rig = Rig::new();
    let Some(_) = rig.agents() else {
        crate::skip!("a real model reasons only when it chooses to");
    };
    rig.script(|memory| {
        memory.model.push(vec![
            Ok(ModelChunk::Reasoning("Two and two make four.".into())),
            Ok(ModelChunk::Text("Four.".into())),
            Ok(done(ModelStop::End)),
        ])
    });
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.turn(&session, &mut thread, &mut updates, "Two plus two?")
            .await;
        let turn = &thread.turns()[0];
        assert_eq!(turn.thinking(), "Two and two make four.");
        assert_eq!(turn.reply(), "Four.");
        assert!(turn.thought_ms.is_some());
    });
}

/// turn.refusal, turn.model-error, turn.model-busy, turn.error-partial
#[test]
fn refusals_and_model_errors_end_the_turn_and_the_thread_goes_on() {
    let rig = Rig::new();
    let Some(engine) = rig.agents() else {
        crate::skip!("refusals and model errors need a scripted model");
    };
    let busy = || {
        Err(ErrorInfo::transient(
            "model.overloaded",
            "The model is busy.",
        ))
    };
    rig.script(|memory| {
        memory.model.text("Hello.");
        memory.model.text("A title");
        memory.model.push(vec![
            Ok(ModelChunk::Refusal("I can't help with that.".into())),
            Ok(done(ModelStop::End)),
        ]);
        memory
            .model
            .push(vec![Err(ErrorInfo::new("model.bad", "The model failed."))]);
        memory.model.push(vec![busy()]);
        memory.model.text("Back again.");
        memory.model.push(vec![
            Ok(ModelChunk::Text("Half an ".into())),
            Err(ErrorInfo::new("model.crash", "The model stopped.")),
        ]);
        memory.model.text("Whole.");
    });
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        // A first turn, so the host's title step is behind us.
        rig.turn(&session, &mut thread, &mut updates, "Hello").await;
        rig.turn(
            &session,
            &mut thread,
            &mut updates,
            "Something I may not ask",
        )
        .await;
        assert!(
            matches!(last_state(&thread), Some(TurnState::Refused(_))),
            "{:?}",
            last_state(&thread)
        );
        rig.turn(&session, &mut thread, &mut updates, "Again").await;
        let turn = thread.turns().last().expect("a turn");
        assert_eq!(turn.state, TurnState::Failed("The model failed.".into()));
        assert_eq!(turn.error_code.as_deref(), Some("model.bad"));
        assert!(turn.state.can_retry());
        // A passing error is retried: the person sees only the answer. The
        // host waits before it asks again, on the test engine's own clock.
        let index = thread.turns().len();
        within(rig.wait(), rig.sdk.send(&session, text("Once more")))
            .await
            .expect("send");
        rig.until(&mut thread, &mut updates, |t| {
            t.turns().get(index).is_some_and(|t| t.retrying.is_some())
        })
        .await;
        engine.advance(RETRY_WAIT_FIRST_MS);
        rig.finish(&session, &mut thread, &mut updates, index).await;
        let turn = thread.turns().last().expect("a turn");
        assert_eq!(
            (turn.state.clone(), turn.reply()),
            (TurnState::Done, "Back again.".into())
        );
        // What was written before a failure is kept.
        rig.turn(&session, &mut thread, &mut updates, "Go").await;
        assert_eq!(thread.turns().last().expect("a turn").reply(), "Half an ");
        rig.turn(&session, &mut thread, &mut updates, "Go on").await;
        assert_eq!(last_state(&thread), Some(TurnState::Done));
        assert_eq!(thread.input_state(), InputState::Ready);
    });
}

/// turn.large-message
#[test]
fn a_long_message_arrives_whole() {
    let rig = Rig::new();
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        // Long, but within what any chat model takes in.
        let long = "Please read this sentence. ".repeat(400);
        rig.turn(&session, &mut thread, &mut updates, &long).await;
        assert_eq!(thread.turns()[0].prompt, long);
        assert_eq!(thread.turns()[0].state, TurnState::Done);
    });
}
