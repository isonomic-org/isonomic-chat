// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The app's ask tools: offered to the session (`tools.register_client`),
//! called by the model, and answered with the person's values or as no
//! answer (`tools.result`), in the envelope every ask's answer shares.

use crate::backend::Rig;
use crate::steps::*;
use conversation_host::{ConversationHost, UpdateStream};
use conversation_model::schema::ask::{ASK_SPECS, ask_tool_spec};
use conversation_model::schema::{CallId, SessionId, ToolSpec, Value};
use conversation_model::{AskState, Reply, Thread, TurnState};

const FORM: &str = r#"{"title":"Your booking","fields":[{"name":"name","label":"Name","kind":"text","required":true},{"name":"guests","label":"Guests","kind":"number"}]}"#;

fn open_call(thread: &Thread) -> Option<CallId> {
    let ask = thread.turns().last()?.open_ask()?;
    ask.tool.as_ref()?;
    ask.call.clone()
}

/// A session offered the ask tools, whose model asks with `ask_form`.
async fn asked(rig: &Rig, then: &str) -> (SessionId, Thread, UpdateStream) {
    let (session, mut thread, mut updates) = rig.open_on(None).await;
    within(rig.wait(), rig.sdk.register_tools(&session, specs()))
        .await
        .expect("the ask tools are offered");
    rig.script(|memory| {
        memory.model.calls(&[("ask_form", FORM)]);
        memory.model.text(then);
    });
    let prompt = "Book me a table. Before you do, use the ask_form tool to ask for \
                  my name and the number of guests. Ask with the tool; do not guess.";
    within(rig.wait(), rig.sdk.send(&session, text(prompt)))
        .await
        .expect("send");
    rig.until(&mut thread, &mut updates, |t| {
        open_call(t).is_some() || over(t, 0)
    })
    .await;
    assert!(
        open_call(&thread).is_some(),
        "the model did not ask with the form; it answered {:?}",
        thread.turns()[0].reply()
    );
    (session, thread, updates)
}

/// Fold until the form is no longer open, so that only a question the model
/// asks after it counts as one more.
async fn settled(rig: &Rig, thread: &mut Thread, updates: &mut UpdateStream) {
    rig.until(thread, updates, |t| !t.turns()[0].asks[0].is_open())
        .await;
}

/// The ask tools the kit draws, as the engine defines them.
fn specs() -> Vec<ToolSpec> {
    ASK_SPECS
        .iter()
        .filter(|spec| spec.name != "ask_amount")
        .map(ask_tool_spec)
        .collect()
}

/// asks.tool-given
#[test]
fn an_ask_tool_answered_goes_on_with_the_persons_values() {
    let rig = Rig::new();
    rig.run(async {
        let (session, mut thread, mut updates) = asked(&rig, "Booked for Ana, four guests.").await;
        let call = open_call(&thread).expect("asked");
        let values = Value::object([
            ("name", Value::String("Ana".into())),
            ("guests", Value::String("4".into())),
        ]);
        let answer = Reply::Given(values).envelope().expect("an envelope");
        within(rig.wait(), rig.sdk.answer_call(&session, &call, answer))
            .await
            .expect("answer");
        settled(&rig, &mut thread, &mut updates).await;
        rig.finish(&session, &mut thread, &mut updates, 0).await;
        let turn = &thread.turns()[0];
        assert_eq!(turn.state, TurnState::Done);
        let AskState::Given(given) = &turn.asks[0].state else {
            panic!("not given: {:?}", turn.asks[0].state);
        };
        assert_eq!(given.get("name").and_then(Value::as_str), Some("Ana"));
        // The values reached the model: it does not ask for them again.
        let form = &turn.asks[0].input;
        assert!(
            turn.asks[1..].iter().all(|ask| ask.input != *form),
            "the answered form was asked again: {}",
            where_it_stands(&thread)
        );
    });
}

/// asks.tool-skip
#[test]
fn an_ask_tool_skipped_is_sent_as_no_answer() {
    let rig = Rig::new();
    rig.run(async {
        let (session, mut thread, mut updates) = asked(&rig, "I'll book it for two.").await;
        let call = open_call(&thread).expect("asked");
        let answer = Reply::Skipped.envelope().expect("an envelope");
        within(rig.wait(), rig.sdk.answer_call(&session, &call, answer))
            .await
            .expect("skip");
        settled(&rig, &mut thread, &mut updates).await;
        rig.finish(&session, &mut thread, &mut updates, 0).await;
        assert_eq!(thread.turns()[0].asks[0].state, AskState::Unanswered);
    });
}
