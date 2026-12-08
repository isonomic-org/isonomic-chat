// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tool servers the person connects, as the engine keeps them: a local
//! server added, ready, and listing its tools; one that cannot start fails
//! in plain words and can be removed; and every connection comes back
//! after the engine restarts. The chat's own calls through them are in
//! `connectors`.
//!
//! On a real engine only. `ISONOMIC_FEATURE_SERVERS` names local servers to
//! add, as `name=program arg arg`, separated by `;`. One already listed
//! under the same name is kept as it is, so a run can be repeated.

use crate::backend::{Rig, env, setting};
use crate::steps::*;
use isonomic_client::Client;
use isonomic_proto::connections::{AddConnection, Connection, ConnectionState, Server};
use std::time::Duration;

/// Local servers to add.
const SERVERS: &str = "ISONOMIC_FEATURE_SERVERS";

/// The servers named in the run's settings: name, program and arguments.
fn servers() -> Vec<(String, String, Vec<String>)> {
    let Some(list) = setting(SERVERS) else {
        return Vec::new();
    };
    list.split(';')
        .filter_map(|item| {
            let (name, line) = item.split_once('=')?;
            let mut words = line.split_whitespace().map(str::to_owned);
            let program = words.next()?;
            Some((name.trim().to_owned(), program, words.collect()))
        })
        .collect()
}

/// Wait until `id` is no longer connecting; its last listing.
async fn settled(rig: &Rig, shell: &Client, id: &str) -> Connection {
    within(rig.wait(), async {
        loop {
            let listed = shell.connections().list().await.expect("connections");
            match listed.into_iter().find(|c| c.id == id) {
                Some(c) if c.state != ConnectionState::Connecting => return c,
                Some(_) => {}
                None => panic!("{id} is no longer listed"),
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    })
    .await
}

/// connectors.add, connectors.tools: each local server named is added,
/// comes ready and lists its tools.
#[test]
fn a_local_server_is_added_comes_ready_and_lists_its_tools() {
    let rig = Rig::new();
    let Some(shell) = rig.shell().cloned() else {
        crate::skip!("connections are kept by a real engine only");
    };
    let wanted = servers();
    if wanted.is_empty() {
        crate::skip!("set {SERVERS} to the local servers to add");
    }
    rig.run(async {
        let listed = within(rig.wait(), shell.connections().list())
            .await
            .expect("connections");
        for (name, program, args) in wanted {
            let id = match listed.iter().find(|c| c.name == name) {
                Some(c) => c.id.clone(),
                None => {
                    let add = AddConnection {
                        name: name.clone(),
                        key: None,
                        server: Server::Local {
                            command: program,
                            args,
                        },
                        secret: None,
                    };
                    within(rig.wait(), shell.connections().add(add))
                        .await
                        .expect("add")
                        .id
                }
            };
            let connection = settled(&rig, &shell, &id).await;
            assert_eq!(
                connection.state,
                ConnectionState::Ready,
                "{name}: {:?}",
                connection.error
            );
            let tools = within(rig.wait(), shell.connections().tools(&id))
                .await
                .expect("tools");
            println!(
                "feature: server {name} ({id}): {} tools: {:?}",
                tools.len(),
                tools.iter().map(|t| t.name.as_str()).collect::<Vec<_>>()
            );
            assert!(!tools.is_empty(), "{name} lists its tools");
            assert_eq!(connection.tools as usize, tools.len());
        }
    });
}

/// connectors.failed, connectors.remove: a server whose program is not
/// there fails with words to show, and is gone once removed.
#[test]
fn a_server_that_cannot_start_fails_in_plain_words_and_can_be_removed() {
    let rig = Rig::new();
    let Some(shell) = rig.shell().cloned() else {
        crate::skip!("connections are kept by a real engine only");
    };
    rig.run(async {
        let add = AddConnection {
            name: "Missing program".into(),
            key: None,
            server: Server::Local {
                command: "/nonexistent/tool-server".into(),
                args: vec![],
            },
            secret: None,
        };
        let id = within(rig.wait(), shell.connections().add(add))
            .await
            .expect("an add is taken even when the server cannot start")
            .id;
        let connection = settled(&rig, &shell, &id).await;
        println!(
            "feature: missing program: {:?} {:?}",
            connection.state, connection.error
        );
        assert_eq!(connection.state, ConnectionState::Failed);
        let words = connection.error.unwrap_or_default();
        assert!(!words.trim().is_empty(), "the failure says why");
        within(rig.wait(), shell.connections().remove(&id))
            .await
            .expect("remove");
        let listed = within(rig.wait(), shell.connections().list())
            .await
            .expect("connections");
        assert!(listed.iter().all(|c| c.id != id), "removed");
        let again = within(rig.wait(), shell.connections().remove(&id)).await;
        assert!(again.is_err(), "a second removal is refused");
    });
}

/// connectors.restart: every connection is listed again after the engine
/// restarts, and each that was ready is ready again.
#[test]
fn connections_come_back_after_the_engine_restarts() {
    let rig = Rig::new();
    let Some(shell) = rig.shell().cloned() else {
        crate::skip!("connections are kept by a real engine only");
    };
    let Some(restart) = setting(env::RESTART) else {
        crate::skip!("set {} to a command that restarts the engine", env::RESTART);
    };
    rig.run(async {
        let before = within(rig.wait(), shell.connections().list())
            .await
            .expect("connections");
        if before.is_empty() {
            println!("feature: skipped: no connection to keep; set {SERVERS}");
            return;
        }
        let status = std::process::Command::new("sh")
            .args(["-c", &restart])
            .status()
            .expect("run the restart command");
        assert!(status.success(), "the restart command failed: {status}");
        crate::backend::connected(&shell, rig.wait()).await;
        let after = within(rig.wait(), async {
            loop {
                if let Ok(listed) = shell.connections().list().await {
                    return listed;
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        })
        .await;
        for was in before {
            assert!(
                after.iter().any(|c| c.id == was.id && c.name == was.name),
                "{} is listed after the restart",
                was.name
            );
            if was.state == ConnectionState::Ready {
                let now = settled(&rig, &shell, &was.id).await;
                assert_eq!(
                    now.state,
                    ConnectionState::Ready,
                    "{}: {:?}",
                    was.name,
                    now.error
                );
            }
        }
    });
}
