// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The real-engine path itself, checked where no engine runs: the SDK's
//! test engine behind a Unix socket, reached the way a real engine is
//! (`Rig::real`: the shell's connection, `apps.grant`, the app's scoped
//! client, user-action tokens minted by the shell). It keeps that path
//! compiling and working with every pin, so a run against a real engine
//! fails only on what the engine does.

use crate::backend::Rig;
use crate::steps::*;
use conversation_host::{ConversationHost, SessionQuery};
use conversation_model::TurnState;
use conversation_model::schema::{Decision, ToolOutcome};
use isonomic_testkit::TestEngine;
use std::path::PathBuf;

/// The test engine on a socket under the target directory, served from a
/// thread of its own for as long as the test runs.
fn engine_on_a_socket() -> (TestEngine, PathBuf) {
    let engine = TestEngine::new();
    let dir = std::env::temp_dir().join(format!("features-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory for the socket");
    let socket = dir.join(format!("engine-{:?}.sock", std::thread::current().id()));
    let _ = std::fs::remove_file(&socket);
    let (path, connector) = (socket.clone(), engine.connector());
    let (ready, listening) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Runtime::new().expect("a runtime");
        runtime.block_on(async move {
            let listener = tokio::net::UnixListener::bind(&path).expect("bind");
            ready.send(()).expect("ready");
            loop {
                let Ok((mut outside, _)) = listener.accept().await else {
                    return;
                };
                let connector = connector.clone();
                tokio::spawn(async move {
                    if let Ok(mut inside) = connector().await {
                        let _ = tokio::io::copy_bidirectional(&mut outside, &mut inside).await;
                    }
                });
            }
        });
    });
    listening.recv().expect("the socket listens");
    (engine, socket)
}

/// socket.turn, socket.list, socket.approval
#[test]
fn the_real_engine_path_creates_lists_turns_and_decides_over_a_socket() {
    let (engine, socket) = engine_on_a_socket();
    let rig = Rig::real(socket.to_str().expect("a path"), "chat".into());
    assert!(!rig.in_memory());
    engine.agents().with(|memory| {
        memory.model.text("Hello over the socket.");
        memory.model.text("A title");
        memory
            .model
            .calls(&[("record_note", r#"{"note":"Book the room"}"#)]);
        memory.model.text("Noted.");
    });
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.turn(&session, &mut thread, &mut updates, "Hello").await;
        assert_eq!(thread.turns()[0].reply(), "Hello over the socket.");
        let listed = within(rig.wait(), rig.sdk.list(SessionQuery::default()))
            .await
            .expect("list");
        assert!(listed.iter().any(|e| e.id == session));
        let catalog = within(rig.wait(), rig.sdk.models()).await.expect("models");
        assert!(!catalog.options().is_empty());

        // An approval decided with a token the shell minted.
        rig.offer(&session, "record_note", true).await;
        within(rig.wait(), rig.sdk.send(&session, text("Note it")))
            .await
            .expect("send");
        rig.until(&mut thread, &mut updates, |t| {
            t.turns().len() > 1 && t.turns()[1].pending_approval().is_some()
        })
        .await;
        let approval = thread.turns()[1]
            .pending_approval()
            .expect("waits")
            .id
            .clone();
        let call = thread.turns()[1].tools[0].call.clone();
        within(
            rig.wait(),
            rig.sdk.decide(&session, &approval, Decision::Allow),
        )
        .await
        .expect("decide with the shell's token");
        rig.result(&session, &call.0, "Recorded.").await;
        rig.until(&mut thread, &mut updates, |t| over(t, 1)).await;
        assert_eq!(thread.turns()[1].state, TurnState::Done);
        assert_eq!(thread.turns()[1].tools[0].outcome, Some(ToolOutcome::Ok));

        // The app on a second connection finds the chat.
        let again = conversation_sdk::SdkHost::new(rig.reconnect_app().await.agents());
        let listed = within(rig.wait(), again.list(SessionQuery::default()))
            .await
            .expect("list");
        assert!(listed.iter().any(|e| e.id == session));
    });
    let _ = std::fs::remove_file(socket);
}
