// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Hosted models beside local ones: a provider connected with the person's
//! key lists its models, a hosted and a local one both answer, and its
//! models leave with it.
//!
//! In memory the provider is the test engine's. On a real engine
//! `ISONOMIC_FEATURE_PROVIDER` names one as `format url` (`chat` or
//! `messages`), `ISONOMIC_FEATURE_PROVIDER_KEY` holds its key, and
//! `ISONOMIC_FEATURE_PROVIDER_MODEL` the provider's own id of the model to
//! ask (unset: the first it lists). The turn is paid for by that key. The
//! provider is removed at the end, whether or not the turns passed.

use crate::backend::{Rig, setting};
use crate::steps::*;
use conversation_host::ConversationHost;
use conversation_model::{ModelOption, TurnState};
use isonomic_proto::connections::ConnectionSecret;
use isonomic_proto::providers::{AddProvider, ProviderFormat};

/// The provider to connect, as `format url`.
const PROVIDER: &str = "ISONOMIC_FEATURE_PROVIDER";
/// The provider's key. Never printed.
const KEY: &str = "ISONOMIC_FEATURE_PROVIDER_KEY";
/// The provider's own id of the model to ask.
const MODEL: &str = "ISONOMIC_FEATURE_PROVIDER_MODEL";

/// The provider the run's settings name; `None` when they name none.
fn provider() -> Option<AddProvider> {
    let line = setting(PROVIDER)?;
    let (format, url) = line
        .trim()
        .split_once(' ')
        .unwrap_or_else(|| panic!("{PROVIDER} is `format url`"));
    let format = match format {
        "chat" => ProviderFormat::Chat,
        "messages" => ProviderFormat::Messages,
        other => panic!("{PROVIDER}: no format {other}"),
    };
    let key = setting(KEY).unwrap_or_else(|| panic!("set {KEY} to the provider's key"));
    Some(AddProvider {
        name: "Feature provider".into(),
        key: None,
        format,
        url: url.trim().into(),
        secret: ConnectionSecret::new(key),
    })
}

/// Ask `model` in a new chat; how the turn ended and its reply.
async fn ask(rig: &Rig, model: &ModelOption) -> (TurnState, String) {
    let (session, mut thread, mut updates) = rig.open_on(Some(&model.id)).await;
    rig.turn(
        &session,
        &mut thread,
        &mut updates,
        "Say hello in one word.",
    )
    .await;
    let turn = &thread.turns()[0];
    println!(
        "feature: {} model {}: {:?} {:?}",
        if model.remote { "hosted" } else { "local" },
        model.id,
        turn.state,
        turn.reply()
    );
    (turn.state.clone(), turn.reply())
}

/// models.hosted, models.hosted-removed
#[test]
fn a_hosted_model_and_a_local_one_both_answer() {
    let rig = Rig::new();
    let (shell, add) = match (rig.memory(), rig.shell()) {
        (Some(host), _) => {
            let add = AddProvider {
                name: "Example Models".into(),
                key: Some("example".into()),
                format: ProviderFormat::Chat,
                url: "https://models.example.com/v1".into(),
                secret: ConnectionSecret::new("test-key"),
            };
            (host.engine().client_on(host.runtime()), add)
        }
        (None, Some(shell)) => {
            let Some(add) = provider() else {
                crate::skip!("set {PROVIDER} and {KEY} to a provider to connect");
            };
            (shell.clone(), add)
        }
        (None, None) => unreachable!("an engine is one or the other"),
    };
    rig.run(async {
        let connected = within(rig.wait(), shell.models().add_provider(add))
            .await
            .expect("the provider is connected");
        let asked = async {
            let catalog = within(rig.wait(), rig.sdk.models()).await.expect("models");
            let prefix = format!("{}/", connected.id);
            let wanted = setting(MODEL).map(|id| format!("{prefix}{id}"));
            let hosted = catalog
                .options()
                .iter()
                .filter(|m| m.id.starts_with(&prefix))
                .find(|m| wanted.as_ref().is_none_or(|id| *id == m.id))
                .expect("the provider's model is listed")
                .clone();
            assert!(hosted.remote && hosted.availability.can_answer());
            let local = catalog
                .options()
                .iter()
                .find(|m| !m.remote && m.availability.can_answer())
                .expect("a local model that can answer")
                .clone();
            (ask(&rig, &hosted).await, ask(&rig, &local).await)
        };
        // Whatever the turns do, the provider and its key go.
        let asked = futures::FutureExt::catch_unwind(std::panic::AssertUnwindSafe(asked)).await;
        let removed = within(rig.wait(), shell.models().remove_provider(&connected.id)).await;
        let (hosted, local) = asked.unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        for (state, reply) in [hosted, local] {
            assert_eq!(state, TurnState::Done);
            assert!(!reply.trim().is_empty(), "it replied");
        }
        removed.expect("the provider is removed");
        let left = within(rig.wait(), rig.sdk.models()).await.expect("models");
        assert!(left.options().iter().all(|m| !m.remote), "{left:?}");
    });
}
