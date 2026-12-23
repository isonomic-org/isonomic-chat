// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Components through `SdkHost`, against the SDK testkit's agents host: the
//! session's model is told which components it can call, and what the person
//! does on one goes back as their message.

use conversation_host::{ConversationHost, NewSession, UpdateStream};
use conversation_model::schema::{CallId, Value};
use conversation_model::{CATALOG, ComponentAction, Offer, Thread, components};
use conversation_sdk::SdkHost;
use futures::StreamExt as _;
use isonomic_app::testing::TestHost;
use isonomic_proto::manifest::AgentsAccess;

struct Probe;

impl isonomic_app::App for Probe {
    fn manifest() -> isonomic_app::Manifest {
        isonomic_app::Manifest {
            id: "com.isonomic.chat".into(),
            name: "Probe".into(),
            version: "0.1.0".into(),
            icon: "sparkle".into(),
            capabilities: isonomic_app::Capabilities {
                agents: Some(AgentsAccess::default()),
                ..Default::default()
            },
            schemas: vec![],
        }
    }

    fn build(_: isonomic_app::AppContext, _: &mut ui::Window, app: &mut ui::App) -> ui::AnyView {
        use ui::AppContext as _;
        app.new(|_| ui::Empty).into()
    }
}

fn sdk(host: &TestHost) -> SdkHost {
    let (app, _) = host.context::<Probe>();
    SdkHost::new(app.client().agents())
}

/// The components text for every component of the catalog, as this host
/// offers them.
fn catalog(sdk: &SdkHost) -> String {
    let drawn: Vec<_> = CATALOG.iter().map(|entry| entry.id).collect();
    components(&drawn, |id| sdk.offer(id)).expect("some components")
}

async fn until(thread: &mut Thread, updates: &mut UpdateStream, done: impl Fn(&Thread) -> bool) {
    while !done(thread) {
        let update = updates.next().await.expect("the stream ended early");
        thread.apply(&update);
    }
}

#[test]
fn the_sessions_model_is_given_the_components_text() {
    let host = TestHost::new();
    let sdk = sdk(&host);
    assert!(sdk.takes_components(), "the view builds the text for it");
    let text = catalog(&sdk);
    host.runtime().block_on(async {
        let new = NewSession {
            preset: "chat".into(),
            components: Some(text.clone()),
            ..NewSession::default()
        };
        let session = sdk.create(new).await.expect("create");
        let session = conversation_sdk::cross(&session).expect("crosses");
        let given = host.engine().agents().components(&session);
        assert_eq!(given, Some(text));
    });
}

#[test]
fn the_model_is_told_of_no_component_the_engine_does_not_list() {
    let host = TestHost::new();
    let sdk = sdk(&host);
    for id in [
        "show_cards",
        "show_recommendation",
        "ask_review",
        "ask_amount",
    ] {
        assert_eq!(sdk.offer(id), Offer::Never, "{id}");
    }
    assert_eq!(sdk.offer("show_metrics"), Offer::Always);
    let text = catalog(&sdk);
    assert!(!text.contains("find_widget"), "{text}");
    assert!(!text.contains("ask_review:"), "{text}");
}

#[test]
fn an_action_goes_back_as_the_persons_message() {
    let host = TestHost::new();
    let sdk = sdk(&host);
    assert!(sdk.takes_actions());
    host.engine()
        .agents()
        .with(|memory| memory.model.text("The blue one it is."));
    let action = ComponentAction {
        component: "show_cards".into(),
        call: CallId::new("call_1"),
        action: "pick".into(),
        values: Value::object([("id", Value::from("blue"))]),
        text: "Pick the blue one".into(),
    };
    host.runtime().block_on(async {
        let new = NewSession {
            preset: "chat".into(),
            ..NewSession::default()
        };
        let session = sdk.create(new).await.expect("create");
        let mut updates = sdk.subscribe(&session, 0).await.expect("subscribe");
        let mut thread = Thread::for_session(session.clone());
        sdk.act(&session, action.clone()).await.expect("act");
        until(&mut thread, &mut updates, |t| {
            t.turns().last().is_some_and(|turn| !turn.state.is_open())
        })
        .await;
        assert_eq!(thread.action_on(&action.call), Some(&action));
        assert_eq!(thread.turns()[0].reply(), "The blue one it is.");
    });
}
