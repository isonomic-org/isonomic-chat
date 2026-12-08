// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Models: the picker's catalog (chat models only, the recommended one
//! first), each one's availability, the model a chat was started on, and,
//! on a real engine, every chat model of the catalogue installed and
//! answering.

use crate::backend::Rig;
use crate::steps::*;
use conversation_host::ConversationHost;
use conversation_model::{Availability, TurnState};
use isonomic_proto::models::ModelInfo;

/// models.catalog, models.chat-only, models.recommended-first
#[test]
fn the_catalog_offers_chat_models_only_with_the_recommended_one_first() {
    let rig = Rig::new();
    if let Some(host) = rig.memory() {
        host.engine().models().add(ModelInfo {
            id: "embed-small".into(),
            name: "Embed small".into(),
            context_length: Some(512),
            capabilities: vec!["embed".into()],
            remote: false,
            recommended: false,
        });
    }
    rig.run(async {
        let catalog = within(rig.wait(), rig.sdk.models()).await.expect("models");
        assert!(!catalog.options().is_empty(), "a chat model is listed");
        assert!(catalog.get("embed-small").is_none(), "only chat models");
        if let Some(recommended) = catalog.recommended() {
            assert_eq!(catalog.options()[0].id, recommended.id);
        }
        for model in catalog.options() {
            assert!(!model.name.is_empty());
            println!(
                "feature: model {} ({}): {:?}{}",
                model.id,
                model.name,
                model.availability,
                if model.remote { ", remote" } else { "" }
            );
        }
    });
}

/// models.availability, models.unknown
#[test]
fn each_model_says_whether_it_can_answer_and_an_unknown_one_is_refused() {
    let rig = Rig::new();
    rig.run(async {
        let catalog = within(rig.wait(), rig.sdk.models()).await.expect("models");
        for model in catalog.options() {
            let now = within(rig.wait(), rig.sdk.availability(&model.id))
                .await
                .expect("availability");
            assert_ne!(now, Availability::Unknown, "{} has a state", model.id);
        }
        let unknown = within(rig.wait(), rig.sdk.availability("no-such-model")).await;
        assert!(unknown.is_err() || unknown == Ok(Availability::Unknown));
    });
}

/// models.picked-runs
#[test]
fn a_chat_runs_on_the_model_it_was_started_with() {
    let rig = Rig::new();
    rig.run(async {
        let catalog = within(rig.wait(), rig.sdk.models()).await.expect("models");
        let model = catalog
            .options()
            .iter()
            .find(|m| m.availability.can_answer())
            .expect("a model that can answer")
            .id
            .clone();
        let (session, mut thread, mut updates) = rig.open_on(Some(&model)).await;
        rig.turn(&session, &mut thread, &mut updates, "Hello").await;
        assert_eq!(thread.turns()[0].state, TurnState::Done);
        if let Some(agents) = rig.agents() {
            let asked: Vec<String> = agents.with(|memory| {
                let requests = memory
                    .model
                    .requests
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                requests.iter().map(|r| r.model.clone()).collect()
            });
            assert!(asked.iter().any(|m| m.contains(&model)), "{asked:?}");
        }
    });
}

/// models.unknown-model-refused
#[test]
fn a_chat_on_a_model_that_does_not_exist_is_refused() {
    let rig = Rig::new();
    rig.run(async {
        let new = conversation_host::NewSession {
            preset: rig.preset.clone(),
            model: Some("no-such-model".into()),
            ..Default::default()
        };
        let refused = within(rig.wait(), rig.sdk.create(new)).await;
        assert!(refused.is_err(), "a model nobody has is refused at create");
    });
}

/// models.every-catalogue-llm
#[test]
fn every_chat_model_in_the_catalogue_is_installed_and_answers() {
    let rig = Rig::new();
    let Some(shell) = rig.shell() else {
        crate::skip!("the catalogue of a real engine; in memory it is the scripted list");
    };
    let shell = shell.clone();
    if crate::backend::setting(crate::backend::env::MODELS).as_deref() != Some("all") {
        crate::skip!(
            "set {}=all once every chat model is installed; `install` installs them",
            crate::backend::env::MODELS
        );
    }
    rig.run(async {
        let entries = within(rig.wait(), shell.models().catalogue())
            .await
            .expect("catalogue");
        let chat: Vec<_> = entries
            .iter()
            .filter(|e| e.detail.info.capabilities.iter().any(|c| c == "chat"))
            .collect();
        assert!(!chat.is_empty(), "the catalogue has chat models");
        let mut missing = Vec::new();
        for entry in &chat {
            let id = &entry.detail.info.id;
            let state = conversation_sdk::availability(entry.detail.state);
            if !state.can_answer() {
                missing.push(format!(
                    "{id} ({:?}, fits: {})",
                    entry.detail.state, entry.fits
                ));
                continue;
            }
            let (session, mut thread, mut updates) = rig.open_on(Some(id)).await;
            rig.turn(
                &session,
                &mut thread,
                &mut updates,
                "Say hello in one word.",
            )
            .await;
            let turn = &thread.turns()[0];
            println!("feature: {id}: {:?} {:?}", turn.state, turn.reply());
            assert_eq!(turn.state, TurnState::Done, "{id}");
            assert!(!turn.reply().trim().is_empty(), "{id} replied");
        }
        assert!(
            missing.is_empty(),
            "catalogue chat models not installed: {missing:?}"
        );
    });
}
