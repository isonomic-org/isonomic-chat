// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The session host stops and starts again over the same store. The
//! in-memory engine cannot restart its host, so these scenarios build the
//! host themselves, over a store that outlives it, and fold its log with
//! the kit's model.

use crate::rig::*;
use conversation_model::{InputState, Thread};
use harness_host::{
    AppKind, Caller, Deps, FixedLocale, Host, InProcessExecutor, Input, ManualClock, MemoryBlobs,
    MemoryClients, MemoryScopes, MemorySpawner, ScriptedModel, memory_config,
};
use harness_log::MemoryStore;
use isonomic_proto::agents::schema::{
    Concurrency, Effect, SessionEvent, SessionId, ToolKind, ToolSpec, Value,
};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The kit's thread over the host's log.
fn fold(log: &[SessionEvent]) -> Thread {
    let events: Vec<conversation_model::schema::SessionEvent> = cross(&log);
    Thread::from_events(events.iter())
}

/// One run of the host over `store`.
struct Boot {
    host: Host,
    spawner: Arc<MemorySpawner>,
    model: Arc<ScriptedModel>,
}

fn boot(store: &Arc<MemoryStore>) -> Boot {
    let clock = Arc::new(ManualClock::new(1_794_646_800_000));
    let spawner = Arc::new(MemorySpawner::new(clock.clone()));
    let model = Arc::new(ScriptedModel::default());
    let deps = Deps {
        store: store.clone(),
        model: model.clone(),
        clients: Arc::new(MemoryClients::default()),
        scopes: Arc::new(MemoryScopes::default()),
        blobs: Arc::new(MemoryBlobs::default()),
        spawner: spawner.clone(),
        clock,
        executor: Arc::new(InProcessExecutor::new(spawner.clone())),
        locale: Arc::new(FixedLocale),
        grants: None,
        files: None,
        skills: None,
        web: harness_host::WebDeps::default(),
        exec: None,
        kits: Default::default(),
        presets: Arc::new(harness_host::MemoryPresets::default()),
    };
    Boot {
        host: Host::new(deps, memory_config()),
        spawner,
        model,
    }
}

impl Boot {
    fn create(&self, caller: &Caller) -> SessionId {
        let create =
            self.host
                .create_session(caller, &preset().as_str().into(), Default::default());
        self.spawner.block_on(create).expect("create")
    }

    fn send(&self, caller: &Caller, session: &SessionId, prompt: &str) {
        let input = Input {
            content: cross(&text(prompt)),
            client_ref: None,
            user_action: None,
        };
        let send = self.host.send(caller, session, input);
        self.spawner.block_on(send).expect("send");
        self.spawner.run();
    }
}

#[test]
fn a_restart_ends_the_open_turn_and_the_thread_goes_on() {
    if !opted_in("a_restart_ends_the_open_turn_and_the_thread_goes_on") {
        return;
    }
    let store = Arc::new(MemoryStore::new());
    let caller = Caller::app(APP, AppKind::FirstParty);
    let first = boot(&store);
    let session = first.create(&caller);
    first.send(&caller, &session, "Hello");
    let tool = ToolSpec {
        name: "act".into(),
        description: "Runs an operation through a connection.".into(),
        input_schema: Value::object([("type", Value::from("object"))]),
        kind: ToolKind::Client,
        effects: vec![Effect::ActsOutward],
        concurrency: Concurrency::Serial,
        scope: None,
    };
    let register = first
        .host
        .register_client_tools(&caller, &session, vec![tool]);
    first.spawner.block_on(register).expect("register");
    // The second turn stops at an approval, and the host goes away there.
    first.model.calls(&[("act", "{}")]);
    first.send(&caller, &session, "Do it");
    let before = fold(&store.events(&session));
    assert!(before.turns()[1].pending_approval().is_some());
    drop(first);

    let second = boot(&store);
    let found = second.spawner.block_on(second.host.recover());
    assert_eq!(found.expect("recover"), 1);
    second.spawner.run();
    let after = fold(&store.events(&session));
    assert_eq!(after.turns().len(), 2);
    assert!(!after.turns()[1].state.is_open(), "the turn is still open");
    assert!(after.turns()[1].pending_approval().is_none());
    assert!(after.input_state().can_send());
    let waiting = second.spawner.block_on(second.host.list_approvals(&caller));
    assert!(waiting.expect("approvals").is_empty());

    // A new session never takes an old one's id, and the old one goes on.
    assert_ne!(second.create(&caller), session);
    second.model.text("Back again.");
    second.send(&caller, &session, "Still there?");
    let after = fold(&store.events(&session));
    assert_eq!(after.turns().len(), 3);
    assert_eq!(after.turns()[2].reply(), "Back again.");
    assert_ne!(after.input_state(), InputState::Closed);
    let log = store.events(&session);
    assert!(log.iter().enumerate().all(|(i, e)| e.seq == i as u64 + 1));
}

/// How long the host takes to start over `count` sessions.
fn start_over(count: usize) -> Duration {
    let store = Arc::new(MemoryStore::new());
    let caller = Caller::app(APP, AppKind::FirstParty);
    let first = boot(&store);
    for _ in 0..count {
        first.create(&caller);
    }
    drop(first);
    let second = boot(&store);
    let started = Instant::now();
    let found = second.spawner.block_on(second.host.recover());
    assert_eq!(found.expect("recover"), count as u64);
    started.elapsed()
}

/// stress-report H6.
#[test]
#[ignore = "known breakage: stress-report H6"]
fn starting_takes_time_in_step_with_the_number_of_sessions() {
    let (few, many) = (scaled(1_000), scaled(8_000));
    let (quick, slow) = (start_over(few), start_over(many));
    println!("stress: start over {few} sessions: {quick:?}; over {many}: {slow:?}");
    // Eight times the sessions, and some slack: sixteen times the time.
    assert!(
        slow <= quick * 16,
        "{many} sessions took {slow:?}, {few} took {quick:?}"
    );
}
