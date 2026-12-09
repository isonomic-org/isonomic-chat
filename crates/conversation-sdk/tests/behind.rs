// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A session stream read too slowly: the SDK closes it once it holds as much
//! as it keeps, and `SdkHost` opens it again from where it stopped, so the
//! view misses nothing and sees no break.

use std::time::Duration;

use conversation_host::ConversationHost as _;
use conversation_model::Update;
use conversation_model::schema::Seq;
use conversation_sdk::{Next, SdkHost};
use futures::StreamExt as _;
use isonomic_client::{SessionStream, SessionUpdate};
use isonomic_proto::manifest::AgentsAccess;
use isonomic_proto::{Capabilities, Manifest};
use isonomic_testkit::TestEngine;

/// About 50 KB a turn: well over what the SDK keeps for one stream.
const TURNS: usize = 150;

fn manifest() -> Manifest {
    Manifest {
        id: "com.example.behind".into(),
        name: "Behind".into(),
        version: "0.1.0".into(),
        icon: "bolt".into(),
        capabilities: Capabilities {
            agents: Some(AgentsAccess::default()),
            ..Default::default()
        },
        schemas: vec![],
    }
}

async fn turn_end(stream: &mut SessionStream) {
    loop {
        let update = tokio::time::timeout(Duration::from_secs(10), stream.next()).await;
        match update.expect("no event within 10 s").expect("ended") {
            SessionUpdate::Event(event) if event.event.type_name() == "turn.end" => return,
            SessionUpdate::Event(_) | SessionUpdate::Delta(_) => {}
            update => panic!("unexpected {update:?}"),
        }
    }
}

#[test]
fn a_stream_that_fell_behind_is_read_again_from_where_it_stopped() {
    assert_eq!(
        conversation_sdk::next(SessionUpdate::Behind { after: 7 }),
        Next::Again(7)
    );
    assert_eq!(
        conversation_sdk::update(SessionUpdate::Behind { after: 7 }),
        None
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unread_stream_reads_on_after_it_overflows_and_misses_nothing() {
    let engine = TestEngine::new();
    let agents = engine.app_client(&manifest()).agents();
    let session = agents.create("test").await.unwrap();
    let sdk = SdkHost::new(agents.clone());
    let mut unread = sdk.subscribe(&session, 0).await.unwrap();
    // Read as it comes, this one never fills; it paces the turns.
    let mut paced = agents.subscribe(&session, 0).await.unwrap();

    let reply = "word ".repeat(10_000);
    for _ in 0..TURNS {
        engine.agents().reply(&reply);
        agents.send_text(&session, "Go on.").await.unwrap();
        turn_end(&mut paced).await;
    }
    // Full, the SDK closes the unread stream on the engine.
    let closed = engine.wait_for_calls("sessions.unsubscribe", 1);
    tokio::time::timeout(Duration::from_secs(30), closed)
        .await
        .expect("the unread stream was never closed");
    drop(paced);

    let log: Vec<Seq> = engine
        .agents()
        .log(&session)
        .iter()
        .map(|e| e.seq)
        .collect();
    let last = *log.last().unwrap();
    let mut seqs: Vec<Seq> = Vec::new();
    while seqs.last() != Some(&last) {
        let update = tokio::time::timeout(Duration::from_secs(10), unread.next()).await;
        match update
            .expect("no update within 10 s")
            .expect("the stream ended")
        {
            Update::Event(event) => seqs.push(event.seq),
            Update::Delta(_) => {}
            update => panic!("unexpected {update:?}"),
        }
    }
    // Every durable event once, in order, across the reopened stream.
    assert_eq!(seqs, log);
    let subscribes = engine.calls();
    let subscribes = subscribes
        .iter()
        .filter(|c| c.method == "sessions.subscribe")
        .count();
    // The unread stream, the paced one, and the unread one again.
    assert_eq!(subscribes, 3);
}
