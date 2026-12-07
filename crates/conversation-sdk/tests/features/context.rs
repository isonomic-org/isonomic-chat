// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The request context each turn carries: the date and language always,
//! the location only for a chat started with the person's opt-in, and a
//! chat keeps the choice it started with.

use crate::backend::Rig;
use crate::steps::*;
use conversation_host::{ConversationHost, NewSession};
use conversation_model::Update;
use conversation_model::schema::{Event, RequestContext, SessionId};
use conversation_sdk::{SdkHost, TurnContext};
use futures::StreamExt as _;
use std::cell::Cell;
use std::rc::Rc;

/// Send one message on `session` and read the context its turn carried.
async fn context_of(rig: &Rig, sdk: &SdkHost, session: &SessionId) -> RequestContext {
    let mut updates = within(rig.wait(), sdk.subscribe(session, 0))
        .await
        .expect("subscribe");
    within(rig.wait(), sdk.send(session, text("Where and when am I?")))
        .await
        .expect("send");
    within(rig.wait(), async {
        while let Some(update) = updates.next().await {
            if let Update::Event(event) = update
                && let Event::System(system) = event.event
                && let Some(context) = system.context
            {
                return context;
            }
        }
        panic!("the turn carried no context");
    })
    .await
}

/// context.date-language, context.location-off, context.location-opt-in,
/// context.location-kept
#[test]
fn the_location_goes_only_with_the_opt_in_the_chat_started_with() {
    let rig = Rig::new();
    let shared = Rc::new(Cell::new(false));
    let read = shared.clone();
    let sdk = rig
        .sdk
        .clone()
        .with_turn_context(Rc::new(move || TurnContext {
            location: read.get(),
            language: Some("en-GB".into()),
            date: None,
        }));
    rig.run(async {
        let new = || NewSession {
            preset: rig.preset.clone(),
            ..NewSession::default()
        };
        let off = within(rig.wait(), sdk.create(new())).await.expect("create");
        let context = context_of(&rig, &sdk, &off).await;
        assert_eq!(context.location, None, "no location without the opt-in");
        assert!(!context.date.is_empty(), "the date goes with every turn");
        assert!(!context.language.is_empty(), "so does the language");

        shared.set(true);
        let on = within(rig.wait(), sdk.create(new())).await.expect("create");
        let context = context_of(&rig, &sdk, &on).await;
        println!("feature: context with the opt-in: {context:?}");
        if rig.in_memory() {
            assert!(context.location.is_some(), "the opt-in shares it");
        }

        // The first chat keeps the choice it started with.
        let context = context_of(&rig, &sdk, &off).await;
        assert_eq!(context.location, None);
    });
}
