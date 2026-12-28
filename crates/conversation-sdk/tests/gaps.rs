// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A gap that never fills: an event too large for one frame is never sent,
//! and reading again from before it meets the same gap. `SdkHost` reports
//! it and passes over it, so the stream goes on and the view never follows
//! again.

use std::time::Duration;

use conversation_host::{ConversationHost as _, UpdateStream};
use conversation_model::Update;
use conversation_model::schema::Seq;
use conversation_sdk::SdkHost;
use futures::StreamExt as _;
use isonomic_proto::manifest::AgentsAccess;
use isonomic_proto::{Capabilities, Manifest};
use isonomic_testkit::{TestEngine, varied_text};

fn manifest() -> Manifest {
    Manifest {
        id: "com.example.gaps".into(),
        name: "Gaps".into(),
        version: "0.1.0".into(),
        icon: "bolt".into(),
        capabilities: Capabilities {
            agents: Some(AgentsAccess::default()),
            ..Default::default()
        },
        schemas: vec![],
    }
}

/// The `seq` of every event up to and including the next `turn.end`, and
/// every gap reported on the way as `(after, next)`.
async fn to_turn_end(updates: &mut UpdateStream) -> (Vec<Seq>, Vec<(Seq, Seq)>) {
    let (mut seqs, mut gaps) = (Vec::new(), Vec::new());
    loop {
        let update = tokio::time::timeout(Duration::from_secs(10), updates.next()).await;
        match update
            .expect("no update within 10 s")
            .expect("the stream ended at the gap")
        {
            Update::Event(event) => {
                seqs.push(event.seq);
                if event.event.type_name() == "turn.end" {
                    return (seqs, gaps);
                }
            }
            Update::Gap { after, next } => gaps.push((after, next)),
            Update::Delta(_) => {}
            update => panic!("unexpected {update:?}"),
        }
    }
}

/// The `seq` of every logged event after `from`, up to and including the
/// next `turn.end`.
fn upto_turn_end(log: &[isonomic_proto::agents::SessionEvent], from: Seq) -> Vec<Seq> {
    let mut seqs = Vec::new();
    for event in log.iter().filter(|e| e.seq > from) {
        seqs.push(event.seq);
        if event.event.type_name() == "turn.end" {
            break;
        }
    }
    seqs
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_permanent_gap_is_passed_over_and_the_stream_goes_on() {
    let engine = TestEngine::new();
    let agents = engine.app_client(&manifest()).agents();
    let session = agents.create("test").await.unwrap();
    let sdk = SdkHost::new(agents.clone());
    let mut updates = sdk
        .subscribe(&conversation_sdk::cross(&session).unwrap(), 0)
        .await
        .unwrap();

    // A reply over the frame limit: its `assistant` event is never sent.
    engine.agents().reply(&varied_text(1_100_000));
    agents.send_text(&session, "Hi").await.unwrap();
    let (first, gaps) = to_turn_end(&mut updates).await;
    let log = engine.agents().log(&session);
    let assistant = log
        .iter()
        .find(|e| e.event.type_name() == "assistant")
        .expect("the engine kept the reply")
        .seq;
    let expected: Vec<Seq> = upto_turn_end(&log, 0)
        .into_iter()
        .filter(|&s| s != assistant)
        .collect();
    assert_eq!(first, expected, "every event but the one in the gap");
    assert_eq!(
        gaps,
        [(assistant - 1, assistant + 1)],
        "the gap is reported"
    );

    // The same stream goes on to the next turn.
    engine.agents().reply("A short one.");
    agents.send_text(&session, "Again").await.unwrap();
    let (second, gaps) = to_turn_end(&mut updates).await;
    assert!(gaps.is_empty());
    let log = engine.agents().log(&session);
    let after = upto_turn_end(&log, *first.last().unwrap());
    assert_eq!(second, after);

    // One subscribe in all: the gap never made anyone follow again.
    let subscribes = engine
        .calls()
        .iter()
        .filter(|c| c.method == "sessions.subscribe")
        .count();
    assert_eq!(subscribes, 1);
}
