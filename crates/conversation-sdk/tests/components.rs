// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Components through `SdkHost`, against the SDK testkit's agents host: the
//! session's model is told which components it can call, and what the person
//! does on one goes back as their message.

use conversation_host::{ConversationHost, NewSession, UpdateStream};
use conversation_model::schema::{Block, Value};
use conversation_model::{CATALOG, ComponentAction, Offer, Thread, components};
use conversation_sdk::SdkHost;
use futures::StreamExt as _;
use isonomic_app::testing::TestHost;
use isonomic_proto::manifest::AgentsAccess;

mod mint;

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
                models: Some(isonomic_app::ModelAccess {
                    ids: vec!["chat-small".into()],
                    ..Default::default()
                }),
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
        .with_user_actions(mint::mint(host.engine().agents(), "com.isonomic.chat"))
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
    assert!(!text.contains("ask_review"), "{text}");
    assert!(text.contains("show the draft and ask for feedback in plain text"));
    assert!(text.contains("wait for the person’s response before using the draft"));
    assert!(text.len() <= conversation_model::COMPONENTS_LIMIT);
    for entry in CATALOG {
        if sdk.offer(entry.id) == Offer::Always {
            assert!(text.contains(&format!("- {}:", entry.id)), "{}", entry.id);
        }
    }
}

/// A preset that finds `show_cards`, which the engine's own does not list.
async fn tier(host: &TestHost) -> String {
    let (app, _) = host.context::<Probe>();
    let agents = app.client().agents();
    let text = agents.preset("chat").await.expect("the preset").text;
    let shows = "tools = [\"show_table\", \"show_steps\", \"show_metrics\", \"show_chart\"]\n";
    let text = text
        .replace("id = \"chat\"", "id = \"chat-tier\"")
        .replace(shows, &format!("{shows}found = [\"show_cards\"]\n"))
        .replace("local:default", "chat-small")
        .replace("local:smallest", "chat-small");
    assert!(text.contains("found = [\"show_cards\"]"));
    agents.put_preset(&text).await.expect("put");
    "chat-tier".into()
}

#[test]
fn an_action_goes_back_as_the_persons_message_with_their_token() {
    let host = TestHost::new();
    let sdk = sdk(&host);
    assert!(sdk.takes_actions());
    host.engine().agents().with(|memory| {
        let model = &memory.model;
        model.calls(&[("find_widget", r#"{"name":"show_cards"}"#)]);
        model.calls(&[(
            "show_cards",
            r#"{"cards":[{"title":"Red"},{"title":"Blue"},{"title":"Green"}],"fallback_text":"Red, blue or green."}"#,
        )]);
        model.text("Here are three.");
    });
    host.runtime().block_on(async {
        let new = NewSession {
            preset: tier(&host).await,
            ..NewSession::default()
        };
        let session = sdk.create(new).await.expect("create");
        let mut updates = sdk.subscribe(&session, 0).await.expect("subscribe");
        let mut thread = Thread::for_session(session.clone());
        let over = |t: &Thread, n: usize| t.turns().get(n).is_some_and(|t| !t.state.is_open());
        let ask = vec![Block::text("Which colour?")];
        sdk.send(&session, ask).await.expect("send");
        until(&mut thread, &mut updates, |t| over(t, 0)).await;
        let mut tools = thread.turns()[0].tools.iter();
        let shown = tools.rfind(|t| t.tool == "show_cards");
        let action = ComponentAction {
            component: "show_cards".into(),
            call: shown.expect("shown").call.clone(),
            action: "pick".into(),
            values: Value::object([("index", Value::from(1u64))]),
            text: "Pick the blue one".into(),
        };

        // With no way to ask the window for the token, nothing is sent.
        let (app, _) = host.context::<Probe>();
        let bare = SdkHost::new(app.client().agents());
        let refused = bare.act(&session, action.clone()).await;
        assert_eq!(refused.expect_err("refused").code, "missing_user_action");

        let model = |text: &str| host.engine().agents().with(|m| m.model.text(text));
        model("The blue one it is.");
        sdk.act(&session, action.clone()).await.expect("act");
        until(&mut thread, &mut updates, |t| over(t, 1)).await;
        assert_eq!(thread.turns().len(), 2, "the refused one left no turn");
        assert_eq!(thread.action_on(&action.call), Some(&action));
        assert_eq!(thread.turns()[1].reply(), "The blue one it is.");
    });
}
