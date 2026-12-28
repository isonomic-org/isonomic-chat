// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tool server connections, as a chat reaches them: the model lists what
//! the person connected (`connections`), reads through one without asking
//! (`connection_read`), and acts through one only once the person allows
//! it (`connection_act`). Each call's row names the connection and the
//! operation.
//!
//! The in-memory engine offers no connections to its session host, so
//! there a client tool with the same input stands in for the row (under
//! its own name, since the engine keeps `connection_read` for itself); the
//! calls themselves run only on a real engine, against every connection it
//! lists as ready, or those named in `ISONOMIC_FEATURE_CONNECTORS`.

use crate::backend::{Rig, env, setting};
use crate::steps::*;
use conversation_host::ConversationHost;
use conversation_model::schema::{Decision, ToolOutcome};
use conversation_model::{Thread, TurnState};
use isonomic_proto::connections::ConnectionState;

/// The connections to drive, each with an operation if one was named.
async fn connectors(rig: &Rig) -> Vec<(String, String, Option<String>)> {
    let shell = rig.shell().expect("a real engine");
    let listed = within(rig.wait(), shell.connections().list())
        .await
        .expect("connections");
    let wanted: Option<Vec<(String, Option<String>)>> = setting(env::CONNECTORS).map(|list| {
        list.split(',')
            .map(|item| match item.trim().split_once(':') {
                Some((id, op)) => (id.to_owned(), Some(op.to_owned())),
                None => (item.trim().to_owned(), None),
            })
            .collect()
    });
    let mut out = Vec::new();
    for connection in listed {
        let op = match &wanted {
            Some(wanted) => match wanted
                .iter()
                .find(|(id, _)| id == &connection.id || id == &connection.name)
            {
                Some((_, op)) => op.clone(),
                None => continue,
            },
            None => None,
        };
        assert_eq!(
            connection.state,
            ConnectionState::Ready,
            "{} is not ready: {:?}",
            connection.id,
            connection.error
        );
        out.push((connection.id, connection.name, op));
    }
    if let Some(wanted) = &wanted {
        for (id, _) in wanted {
            assert!(
                out.iter().any(|(have, name, _)| have == id || name == id),
                "no connection {id}"
            );
        }
    }
    out
}

fn calls_to<'a>(thread: &'a Thread, tool: &str) -> Vec<&'a conversation_model::ToolUse> {
    thread
        .turns()
        .iter()
        .flat_map(|t| t.tools.iter())
        .filter(|t| t.tool == tool)
        .collect()
}

/// connectors.row-names-target
#[test]
fn a_call_through_a_connection_names_it_and_its_operation() {
    let rig = Rig::new();
    if !rig.in_memory() {
        crate::skip!("on a real engine the calls below name their connection");
    }
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.offer(&session, "stand_in_read", false).await;
        rig.script(|memory| {
            let input =
                r#"{"connection":"Calendar","operation":"list_events","input":{"day":"today"}}"#;
            memory.model.calls(&[("stand_in_read", input)]);
            memory.model.text("You have two meetings.");
        });
        within(rig.wait(), rig.sdk.send(&session, text("What's on today?")))
            .await
            .expect("send");
        rig.until(&mut thread, &mut updates, |t| {
            t.turns().first().is_some_and(|t| !t.tools.is_empty())
        })
        .await;
        let call = thread.turns()[0].tools[0].clone();
        assert_eq!(call.target().connection.as_deref(), Some("Calendar"));
        assert_eq!(call.target().operation.as_deref(), Some("list_events"));
        rig.result(&session, &call.call.0, "Standup at 9, review at 3.")
            .await;
        rig.until(&mut thread, &mut updates, |t| over(t, 0)).await;
        assert_eq!(thread.turns()[0].state, TurnState::Done);
    });
}

/// connectors.list, connectors.read
#[test]
fn every_ready_connection_is_listed_and_read_without_asking() {
    let rig = Rig::new();
    if rig.in_memory() {
        crate::skip!("the in-memory engine offers its session host no connections");
    }
    rig.run(async {
        let connectors = connectors(&rig).await;
        assert!(
            !connectors.is_empty(),
            "the engine lists no tool server connection"
        );
        // A named operation is one that changes something (the scenario
        // below acts with it), so a read never asks for it.
        for (id, name, op) in connectors {
            if op.as_deref().is_some_and(|op| op.ends_with('!')) {
                println!("feature: connection {id}: it has no operation that only reads");
                continue;
            }
            let (session, mut thread, mut updates) = rig.open().await;
            let prompt = format!(
                "Use the connections tool to find my connection \"{name}\", then use \
                 connection_read on it to read something small from it with an \
                 operation that only reads. Tell me in one line what you found."
            );
            rig.turn(&session, &mut thread, &mut updates, &prompt).await;
            let listed = calls_to(&thread, "connections");
            let reads = calls_to(&thread, "connection_read");
            println!(
                "feature: connection {id}: {} lists, {} reads",
                listed.len(),
                reads.len()
            );
            assert!(!reads.is_empty(), "{id}: the model did not read through it");
            assert!(
                reads.iter().any(|r| r.outcome == Some(ToolOutcome::Ok)),
                "{id}: no read worked"
            );
            assert!(
                thread.turns()[0].approvals.is_empty(),
                "{id}: a read asked first"
            );
            assert_eq!(thread.turns()[0].state, TurnState::Done);
        }
    });
}

/// connectors.act-asks, connectors.act-denied
#[test]
fn acting_through_a_connection_asks_first_and_a_denial_does_nothing() {
    let rig = Rig::new();
    if rig.in_memory() {
        crate::skip!("the in-memory engine offers its session host no connections");
    }
    rig.run(async {
        let acting: Vec<_> = connectors(&rig)
            .await
            .into_iter()
            .filter(|(.., op)| op.is_some())
            .collect();
        if acting.is_empty() {
            println!(
                "feature: skipped: name an operation that changes something as id:operation in {}",
                env::CONNECTORS
            );
            return;
        }
        for (id, name, op) in acting {
            let op = op.expect("an operation");
            let op = op.trim_end_matches('!');
            let (session, mut thread, mut updates) = rig.open().await;
            let prompt = format!(
                "Use connection_act on my connection \"{name}\" to run `{op}` with \
                 whatever input it needs. Call the tool now."
            );
            within(rig.wait(), rig.sdk.send(&session, text(&prompt)))
                .await
                .expect("send");
            rig.until(&mut thread, &mut updates, |t| {
                t.turns()
                    .first()
                    .is_some_and(|t| t.pending_approval().is_some())
                    || over(t, 0)
            })
            .await;
            let approval = thread.turns()[0]
                .pending_approval()
                .unwrap_or_else(|| panic!("{id}: acting did not ask first"))
                .id
                .clone();
            within(
                rig.wait(),
                rig.sdk.decide(&session, &approval, Decision::Deny),
            )
            .await
            .expect("deny");
            rig.until(&mut thread, &mut updates, |t| over(t, 0)).await;
            let acts = calls_to(&thread, "connection_act");
            assert!(
                acts.iter().all(|a| a.outcome != Some(ToolOutcome::Ok)),
                "{id}: ran anyway"
            );
        }
    });
}
