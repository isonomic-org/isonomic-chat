// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Approvals: a call that acts outward waits for the person. Only a clear
//! allow runs it; a denial, a stop or no answer in time does not. An allow
//! may be remembered for the chat; a denial never is. Without the window's
//! token the engine refuses the answer.

use crate::backend::Rig;
use crate::steps::*;
use conversation_host::{ConversationHost, UpdateStream};
use conversation_model::schema::{ApprovalId, Basis, Decision, Remember, SessionId, ToolOutcome};
use conversation_model::{Thread, TurnState};

const TOOL: &str = "record_note";
const CALL_NOT_RUN: &str = "the app's tool call did not run";

fn waiting(thread: &Thread) -> Option<ApprovalId> {
    let turn = thread.turns().last()?;
    turn.pending_approval().map(|approval| approval.id.clone())
}

/// A session offering the tool, and a prompt that has the model call it:
/// scripted in memory, asked in words on a real engine.
async fn asking(rig: &Rig, model: Option<&str>, reply: &str) -> (SessionId, Thread, UpdateStream) {
    let (session, mut thread, mut updates) = rig.open_on(model).await;
    rig.offer(&session, TOOL, true).await;
    rig.script(|memory| {
        memory.model.calls(&[(TOOL, r#"{"note":"Book the room"}"#)]);
        memory.model.text(reply);
    });
    let prompt = format!(
        "Use the {TOOL} tool now to record the note \"Book the room\". \
         Call the tool; do not answer in text first."
    );
    let index = thread.turns().len();
    within(rig.wait(), rig.sdk.send(&session, text(&prompt)))
        .await
        .expect("send");
    rig.until(&mut thread, &mut updates, |t| {
        waiting(t).is_some() || over(t, index)
    })
    .await;
    assert!(
        waiting(&thread).is_some(),
        "the model did not call {TOOL}; it answered {:?}",
        thread.turns()[index].reply()
    );
    (session, thread, updates)
}

/// approvals.allow
#[test]
fn an_allowed_call_runs_and_the_reply_follows() {
    let rig = Rig::new();
    // A real engine does not hand app tool calls to the app yet.
    rig.run_known("isonomic-capsule#117", CALL_NOT_RUN, async {
        for model in rig.models_under_test().await {
            let (session, mut thread, mut updates) = asking(&rig, model.as_deref(), "Noted.").await;
            let approval = waiting(&thread).expect("waits");
            let call = thread.turns()[0].tools[0].call.clone();
            within(
                rig.wait(),
                rig.sdk.decide(&session, &approval, Decision::Allow),
            )
            .await
            .expect("decide");
            rig.result(&session, &call.0, "Recorded.").await;
            rig.until(&mut thread, &mut updates, |t| over(t, 0)).await;
            let turn = &thread.turns()[0];
            assert_eq!(
                turn.state,
                TurnState::Done,
                "{}: {CALL_NOT_RUN}",
                label(&model)
            );
            assert_eq!(
                turn.tools[0].outcome,
                Some(ToolOutcome::Ok),
                "{CALL_NOT_RUN}"
            );
            assert_eq!(
                turn.approvals[0].decision,
                Some((Decision::Allow, Basis::User))
            );
        }
    });
}

/// approvals.deny
#[test]
fn a_denied_call_is_not_run() {
    let rig = Rig::new();
    rig.run(async {
        for model in rig.models_under_test().await {
            let (session, mut thread, mut updates) =
                asking(&rig, model.as_deref(), "I did not record it.").await;
            let approval = waiting(&thread).expect("waits");
            within(
                rig.wait(),
                rig.sdk.decide(&session, &approval, Decision::Deny),
            )
            .await
            .expect("decide");
            rig.until(&mut thread, &mut updates, |t| over(t, 0)).await;
            let turn = &thread.turns()[0];
            assert_eq!(
                turn.tools[0].outcome,
                Some(ToolOutcome::Denied),
                "{}",
                label(&model)
            );
            assert!(!turn.approvals[0].allowed());
        }
    });
}

/// approvals.remember-chat, approvals.remember-held-to-offer
#[test]
fn an_allow_for_the_chat_is_kept_as_far_as_the_request_offered() {
    let rig = Rig::new();
    rig.run(async {
        let (session, mut thread, mut updates) = asking(&rig, None, "Noted.").await;
        let first = thread.turns()[0].pending_approval().expect("waits").clone();
        let call = thread.turns()[0].tools[0].call.clone();
        let remember = Some(Remember::Session);
        within(
            rig.wait(),
            rig.sdk
                .decide_remembering(&session, &first.id, Decision::Allow, remember),
        )
        .await
        .expect("decide");
        rig.result(&session, &call.0, "Recorded.").await;
        rig.until(&mut thread, &mut updates, |t| over(t, 0)).await;
        let offered = first.remember;
        let kept = thread.turns()[0].approvals[0].remembered.clone();
        println!("feature: offered {offered:?}, kept {kept:?}");

        // The same tool again in this chat.
        rig.script(|memory| {
            memory.model.calls(&[(TOOL, r#"{"note":"Order lunch"}"#)]);
            memory.model.text("Noted again.");
        });
        let prompt = format!("Use the {TOOL} tool again to record \"Order lunch\".");
        within(rig.wait(), rig.sdk.send(&session, text(&prompt)))
            .await
            .expect("send");
        rig.until(&mut thread, &mut updates, |t| {
            t.turns().len() > 1 && (!t.turns()[1].tools.is_empty() || over(t, 1))
        })
        .await;
        rig.settle(300, &mut thread, &mut updates).await;
        let asked_again = waiting(&thread).is_some();
        match offered {
            // Offered for the chat: kept, and not asked again.
            Some(Remember::Session | Remember::Always) => {
                assert_eq!(kept, Some(Remember::Session));
                assert!(!asked_again, "an allow for this chat is remembered");
            }
            // Offered once only: the engine holds the allow to that.
            _ => {
                assert_eq!(kept, None, "an allow is kept no longer than offered");
                assert!(asked_again, "an allow offered once is asked again");
            }
        }
        within(rig.wait(), rig.sdk.cancel(&session))
            .await
            .expect("stop");
    });
}

/// approvals.token-required
#[test]
fn without_the_windows_token_the_answer_is_refused() {
    let rig = Rig::new();
    rig.run(async {
        let (session, thread, _updates) = asking(&rig, None, "Never written.").await;
        let approval = waiting(&thread).expect("waits");
        let bare = conversation_sdk::SdkHost::new(rig.app.agents());
        let refused = within(
            rig.wait(),
            bare.decide(&session, &approval, Decision::Allow),
        )
        .await;
        assert_eq!(
            refused.map_err(|e| e.code),
            Err("missing_user_action".into())
        );
        within(rig.wait(), rig.sdk.cancel(&session))
            .await
            .expect("stop");
    });
}

/// approvals.stop-denies
#[test]
fn a_stop_while_a_call_waits_denies_it() {
    let rig = Rig::new();
    rig.run(async {
        let (session, mut thread, mut updates) = asking(&rig, None, "Never written.").await;
        within(rig.wait(), rig.sdk.cancel(&session))
            .await
            .expect("stop");
        rig.until(&mut thread, &mut updates, |t| over(t, 0)).await;
        let turn = &thread.turns()[0];
        assert_eq!(turn.state, TurnState::Stopped);
        assert_eq!(turn.tools[0].outcome, Some(ToolOutcome::Cancelled));
        assert_eq!(
            turn.approvals[0].decision,
            Some((Decision::Deny, Basis::Cancelled))
        );
    });
}

/// approvals.timeout, approvals.late-answer
#[test]
fn an_approval_nobody_answers_is_denied_when_its_time_is_up() {
    let rig = Rig::new();
    let Some(agents) = rig.agents() else {
        crate::skip!("the engine's ten minutes are only moved by hand in memory");
    };
    rig.run(async {
        let (session, mut thread, mut updates) = asking(&rig, None, "I did not do it.").await;
        let approval = waiting(&thread).expect("waits");
        agents.advance(600_001);
        agents.advance(1_001);
        rig.until(&mut thread, &mut updates, |t| over(t, 0)).await;
        let turn = &thread.turns()[0];
        assert_eq!(
            turn.approvals[0].decision,
            Some((Decision::Deny, Basis::Timeout))
        );
        let late = rig.sdk.decide(&session, &approval, Decision::Allow).await;
        assert_eq!(late.map_err(|e| e.code), Err("already_decided".into()));
    });
}
