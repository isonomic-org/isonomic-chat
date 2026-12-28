// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Memory growth. These read the process's resident size, so each is best
//! run alone (`-- --ignored <name>` or `-- <name>`); in a full run they
//! still hold, only with less room to see growth.

use crate::rig::*;
use conversation_host::{ConversationHost, ForkAt};
use conversation_model::schema::ForkReason;
use futures::StreamExt as _;
use isonomic_testkit::varied_text;
use std::time::Duration;

/// A long text: twenty thousand bytes that never repeat, since the host
/// stops a reply that repeats itself.
fn long() -> String {
    varied_text(20_000)
}

/// `count` sessions, each with one turn of a long prompt and a long reply,
/// each turn over before the next session starts, so that nothing is still
/// running when a scenario purges or reads the resident size.
async fn fill(rig: &Rig, count: usize) {
    let long = long();
    for _ in 0..count {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.agents().with(|memory| memory.model.text(&long));
        rig.turn(&session, &mut thread, &mut updates, &long).await;
        rig.forget_requests();
    }
}

#[test]
fn sessions_that_come_and_go_leave_nothing_behind() {
    let Some(rig) = Rig::opted_in("sessions_that_come_and_go_leave_nothing_behind") else {
        return;
    };
    rig.run(async {
        let count = scaled(400);
        let mut after = Vec::new();
        for _ in 0..6 {
            let before = resident_kib();
            fill(&rig, count).await;
            let full = resident_kib();
            let report = within(60, rig.purge_app()).await.expect("purge");
            assert_eq!(report.sessions, count as u64);
            after.push(resident_kib());
            println!(
                "stress: {count} sessions of 40 KB: {} KiB each while they live; \
                 {} KiB resident once purged",
                full.saturating_sub(before) / count as u64,
                resident_kib()
            );
        }
        // The first rounds fill the allocator; later ones must not grow.
        let (early, late) = (after[2], after[5]);
        assert!(
            late <= early + early / 4 + 16_384,
            "resident memory grew from {early} to {late} KiB over three rounds"
        );
    });
}

#[test]
fn streams_that_come_and_go_are_all_closed_on_the_engine() {
    let Some(rig) = Rig::opted_in("streams_that_come_and_go_are_all_closed_on_the_engine") else {
        return;
    };
    rig.run(async {
        let session = rig.session().await;
        fill(&rig, 1).await;
        let count = scaled(5_000);
        // The stream `fill` followed its turn on closes too; count after it.
        tokio::time::sleep(Duration::from_millis(300)).await;
        let already = unsubscribes(&rig);
        let before = resident_kib();
        for _ in 0..count {
            let mut updates = within(30, rig.sdk.subscribe(&session, 0))
                .await
                .expect("subscribe");
            within(30, updates.next()).await.expect("an event");
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        let closed = unsubscribes(&rig) - already;
        assert_eq!(closed, count, "streams opened one at a time");
        let grew = resident_kib().saturating_sub(before);
        println!("stress: {count} streams opened and dropped in turn: {grew} KiB");
        assert!(grew < 65_536, "resident memory grew by {grew} KiB");
    });
}

fn unsubscribes(rig: &Rig) -> usize {
    let calls = rig.host.engine().calls();
    calls
        .iter()
        .filter(|c| c.method == "sessions.unsubscribe")
        .count()
}

/// stress-report S4.
#[test]
#[ignore = "known breakage: stress-report S4"]
fn streams_dropped_together_are_all_closed_on_the_engine() {
    let rig = Rig::new();
    rig.run(async {
        let session = rig.session().await;
        let count = scaled(300);
        let mut streams = Vec::new();
        for _ in 0..count {
            let updates = within(30, rig.sdk.subscribe(&session, 0)).await;
            streams.push(updates.expect("subscribe"));
        }
        // As a window with many threads closes them all.
        drop(streams);
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert_eq!(unsubscribes(&rig), count);
    });
}

/// stress-report S5.
#[test]
#[ignore = "known breakage: stress-report S5"]
fn a_stream_nobody_reads_holds_a_bounded_amount() {
    let rig = Rig::new();
    rig.run(async {
        let long = "unread ".repeat(7_143);
        let rounds = scaled(600);
        let write = |session: conversation_model::schema::SessionId| {
            let (rig, long) = (&rig, &long);
            async move {
                for _ in 0..rounds {
                    rig.agents().with(|memory| memory.model.text(long));
                    within(30, rig.sdk.send(&session, text("More")))
                        .await
                        .expect("send");
                    rig.idle(&session).await;
                    rig.forget_requests();
                }
            }
        };
        // First with nobody following, for what the engine itself keeps.
        let before = resident_kib();
        write(rig.session().await).await;
        let alone = resident_kib().saturating_sub(before);
        // Then with a stream that is open and never read.
        let session = rig.session().await;
        let unread = within(30, rig.sdk.subscribe(&session, 0)).await;
        let before = resident_kib();
        write(session).await;
        let followed = resident_kib().saturating_sub(before);
        drop(unread);
        println!(
            "stress: {rounds} replies of 50 KB: {alone} KiB with no stream, \
             {followed} KiB with one unread stream"
        );
        assert!(
            followed <= alone + 16_384,
            "an unread stream held {} KiB",
            followed.saturating_sub(alone)
        );
    });
}

/// stress-report H5.
#[test]
#[ignore = "known breakage: stress-report H5"]
fn a_branch_does_not_copy_the_thread_it_leaves() {
    let rig = Rig::new();
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        let long = long();
        for _ in 0..25 {
            rig.agents().with(|memory| memory.model.text(&long));
            rig.turn(&session, &mut thread, &mut updates, &long).await;
            rig.forget_requests();
        }
        // About a megabyte of thread; branch from its end again and again.
        let last = thread.turns().last().expect("a turn").ids[0].clone();
        let forks = scaled(200);
        let before = resident_kib();
        for _ in 0..forks {
            let at = ForkAt::After(last.clone());
            within(30, rig.sdk.fork(&session, at, ForkReason::Branch))
                .await
                .expect("fork");
        }
        let grew = resident_kib().saturating_sub(before);
        println!("stress: {forks} branches of a 1 MB thread: {grew} KiB");
        // A branch's own log is one event.
        assert!(
            grew <= (forks as u64) * 64,
            "{forks} branches hold {grew} KiB"
        );
    });
}

/// stress-report H4.
#[test]
#[ignore = "known breakage: stress-report H4"]
fn a_session_at_rest_costs_little_more_than_its_text() {
    let rig = Rig::new();
    rig.run(async {
        let count = scaled(1_000);
        let before = resident_kib();
        fill(&rig, count).await;
        let each = resident_kib().saturating_sub(before) / count as u64;
        println!("stress: {count} sessions of 40 KB at rest: {each} KiB each");
        // Its text once, and as much again for everything else.
        assert!(each <= 80, "{each} KiB for a 40 KB session");
    });
}
