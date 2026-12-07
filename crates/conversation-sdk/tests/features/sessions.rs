// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Sessions as the sidebar uses them: create, list newest first, page,
//! search, rename, the host's title, archive and bring back, delete every
//! one, and ids that do not exist.

use crate::backend::Rig;
use crate::steps::*;
use conversation_host::{ConversationHost, SessionQuery};
use conversation_model::schema::SessionId;

async fn listed(rig: &Rig, query: SessionQuery) -> Vec<conversation_host::SessionEntry> {
    within(rig.wait(), rig.sdk.list(query)).await.expect("list")
}

async fn ids(rig: &Rig, archived: bool) -> Vec<SessionId> {
    let query = SessionQuery {
        archived,
        ..SessionQuery::default()
    };
    listed(rig, query).await.into_iter().map(|e| e.id).collect()
}

/// sessions.create, sessions.list-order
#[test]
fn new_sessions_are_listed_newest_activity_first() {
    let rig = Rig::new();
    rig.run(async {
        let first = rig.session().await;
        rig.tick().await;
        let second = rig.session().await;
        rig.tick().await;
        let listed = ids(&rig, false).await;
        let at = |id: &SessionId| listed.iter().position(|s| s == id).expect("listed");
        assert!(at(&second) < at(&first), "the newer one comes first");

        // A turn in the older one moves it to the top.
        let (mut thread, mut updates) = rig.follow(&first, 0).await;
        rig.turn(&first, &mut thread, &mut updates, "Hello").await;
        rig.tick().await;
        let listed = ids(&rig, false).await;
        let at = |id: &SessionId| listed.iter().position(|s| s == id).expect("listed");
        assert!(at(&first) < at(&second), "activity moves a session up");
    });
}

/// sessions.list-paging
#[test]
fn the_list_pages_through_every_session_and_honours_a_limit() {
    let rig = Rig::new();
    rig.run(async {
        let mut made = Vec::new();
        for _ in 0..12 {
            made.push(rig.session().await);
        }
        let all = ids(&rig, false).await;
        assert!(made.iter().all(|id| all.contains(id)), "every one listed");
        let three = SessionQuery {
            limit: 3,
            ..SessionQuery::default()
        };
        assert_eq!(listed(&rig, three).await.len(), 3);
    });
}

/// sessions.rename, sessions.list-text
#[test]
fn a_renamed_session_is_listed_and_found_by_its_title() {
    let rig = Rig::new();
    rig.run(async {
        let session = rig.session().await;
        let other = rig.session().await;
        let title = format!("Trip notes {}", session.0);
        within(rig.wait(), rig.sdk.rename(&session, title.clone()))
            .await
            .expect("rename");
        let entry = listed(&rig, SessionQuery::default())
            .await
            .into_iter()
            .find(|e| e.id == session)
            .expect("listed");
        assert_eq!(entry.title.as_deref(), Some(title.as_str()));

        let query = SessionQuery {
            text: Some(title.clone()),
            ..SessionQuery::default()
        };
        let found: Vec<_> = listed(&rig, query)
            .await
            .into_iter()
            .map(|e| e.id)
            .collect();
        assert!(found.contains(&session));
        assert!(!found.contains(&other));

        // The open thread hears the new title too.
        let (mut thread, mut updates) = rig.follow(&session, 0).await;
        rig.until(&mut thread, &mut updates, |t| {
            t.title() == Some(title.as_str())
        })
        .await;
    });
}

/// sessions.auto-title
#[test]
fn the_first_turn_gives_the_session_a_title_from_the_host() {
    let rig = Rig::new();
    let scripted = rig.script(|memory| {
        memory
            .model
            .text("Lisbon in three days: walk Alfama first.");
        memory.model.text("Three days in Lisbon");
    });
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        rig.turn(
            &session,
            &mut thread,
            &mut updates,
            "Plan three days in Lisbon",
        )
        .await;
        rig.until(&mut thread, &mut updates, |t| t.title().is_some())
            .await;
        let title = thread.title().expect("a title").to_owned();
        assert!(!title.trim().is_empty());
        if scripted {
            assert_eq!(title, "Three days in Lisbon");
        }
        // The list may trail the title event by a moment on a real engine.
        let entry = within(rig.wait(), async {
            loop {
                let entry = listed(&rig, SessionQuery::default())
                    .await
                    .into_iter()
                    .find(|e| e.id == session)
                    .expect("listed");
                if entry.title.is_some() || rig.in_memory() {
                    return entry;
                }
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
        })
        .await;
        assert_eq!(entry.title.as_deref(), Some(title.as_str()));
    });
}

/// sessions.archive, sessions.unarchive
#[test]
fn an_archived_session_leaves_the_list_and_can_come_back() {
    let rig = Rig::new();
    rig.run(async {
        let session = rig.session().await;
        within(rig.wait(), rig.sdk.archive(&session, true))
            .await
            .expect("archive");
        assert!(!ids(&rig, false).await.contains(&session));
        assert!(ids(&rig, true).await.contains(&session));

        within(rig.wait(), rig.sdk.archive(&session, false))
            .await
            .expect("restore");
        assert!(ids(&rig, false).await.contains(&session));
        assert!(!ids(&rig, true).await.contains(&session));
    });
}

/// sessions.delete-all, sessions.delete-all-partial
#[test]
fn deleting_every_session_archives_each_and_names_what_was_refused() {
    let rig = Rig::new();
    rig.run(async {
        let mut sessions = Vec::new();
        for _ in 0..5 {
            sessions.push(rig.session().await);
        }
        within(rig.wait(), rig.sdk.archive_many(&sessions))
            .await
            .expect("archive all");
        let left = ids(&rig, false).await;
        assert!(sessions.iter().all(|s| !left.contains(s)));

        // One that does not exist: the others are still archived, and the
        // answer says one was refused.
        let mut more = vec![rig.session().await, rig.session().await];
        more.insert(1, SessionId("no-such-session".into()));
        let refused = within(rig.wait(), rig.sdk.archive_many(&more))
            .await
            .expect_err("one refused");
        assert!(!refused.code.is_empty());
        let left = ids(&rig, false).await;
        assert!(!left.contains(&more[0]) && !left.contains(&more[2]));
    });
}

/// sessions.unknown-ids
#[test]
fn ids_that_do_not_exist_are_refused_with_a_code() {
    let rig = Rig::new();
    rig.run(async {
        let missing = SessionId("no-such-session".into());
        let wait = rig.wait();
        let send = within(wait, rig.sdk.send(&missing, text("Hi"))).await;
        let rename = within(wait, rig.sdk.rename(&missing, "x".into())).await;
        let archive = within(wait, rig.sdk.archive(&missing, true)).await;
        let stop = within(wait, rig.sdk.cancel(&missing)).await;
        for (what, answer) in [
            ("send", send),
            ("rename", rename),
            ("archive", archive),
            ("stop", stop),
        ] {
            let error = answer.expect_err(what);
            assert!(!error.code.is_empty(), "{what} has a code");
        }
    });
}

/// sessions.model-kept
#[test]
fn a_session_lists_the_model_it_was_created_with() {
    let rig = Rig::new();
    rig.run(async {
        let catalog = within(rig.wait(), rig.sdk.models()).await.expect("models");
        let Some(model) = catalog
            .options()
            .iter()
            .find(|m| m.availability.can_answer())
        else {
            panic!("no chat model can answer");
        };
        let session = rig.session_on(Some(&model.id)).await;
        let plain = rig.session().await;
        let entries = listed(&rig, SessionQuery::default()).await;
        let model_of = |id: &SessionId| {
            let entry = entries.iter().find(|e| &e.id == id).expect("listed");
            entry.model.clone()
        };
        assert_eq!(model_of(&session).as_deref(), Some(model.id.as_str()));
        assert_eq!(model_of(&plain), None);
    });
}
