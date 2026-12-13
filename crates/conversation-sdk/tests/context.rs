// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The turn context through `SdkHost`, against the SDK testkit's in-memory
//! agents host: a session shares the person's location only when they
//! opted in as it was created, and the engine adds the date and language
//! to each turn.

use conversation_host::{ConversationHost, NewSession};
use conversation_model::Update;
use conversation_model::schema::{Block, Event, RequestContext};
use conversation_sdk::{SdkHost, TurnContext};
use futures::StreamExt as _;
use isonomic_app::testing::TestHost;
use isonomic_proto::manifest::AgentsAccess;
use std::cell::Cell;
use std::rc::Rc;

struct Probe;

impl isonomic_app::App for Probe {
    fn manifest() -> isonomic_app::Manifest {
        isonomic_app::Manifest {
            id: "com.example.probe".into(),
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

/// Create a session with `sdk`, send one message and read the context the
/// engine added to its turn.
async fn first_context(sdk: &SdkHost) -> RequestContext {
    let new = NewSession {
        preset: "chat".into(),
        title: None,
        model: None,
        components: None,
    };
    let session = sdk.create(new).await.expect("create");
    let mut updates = sdk.subscribe(&session, 0).await.expect("subscribe");
    sdk.send(&session, vec![Block::text("Where am I?")])
        .await
        .expect("send");
    while let Some(update) = updates.next().await {
        if let Update::Event(event) = update
            && let Event::System(system) = event.event
            && let Some(context) = system.context
        {
            return context;
        }
    }
    panic!("the turn had no context");
}

#[test]
fn the_location_is_shared_only_with_the_opt_in() {
    let host = TestHost::new();
    let (app, _) = host.context::<Probe>();
    let shared = Rc::new(Cell::new(false));
    let read = shared.clone();
    let sdk = SdkHost::new(app.client().agents()).with_turn_context(Rc::new(move || TurnContext {
        location: read.get(),
        ..Default::default()
    }));
    host.runtime().block_on(async {
        let off = first_context(&sdk).await;
        assert_eq!(off.location, None);
        assert!(!off.date.is_empty());
        assert!(!off.language.is_empty());

        // The opt-in is read as each session is created.
        shared.set(true);
        let on = first_context(&sdk).await;
        assert!(on.location.is_some());
    });
}

#[test]
fn without_a_turn_context_no_location_is_shared() {
    let host = TestHost::new();
    let (app, _) = host.context::<Probe>();
    let sdk = SdkHost::new(app.client().agents());
    host.runtime().block_on(async {
        assert_eq!(first_context(&sdk).await.location, None);
    });
}
