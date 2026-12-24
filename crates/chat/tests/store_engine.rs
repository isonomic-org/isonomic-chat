// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chat's own data, pins and general settings, end to end through the
//! SDK's `sql` interface in Chat's own schema.
//!
//! On the in-memory engine, whose database is scripted, this checks every
//! statement Chat sends and how it reads the rows that come back. With
//! `ISONOMIC_ENGINE_SOCKET` set it runs on a real engine's database
//! instead: pins and settings written, read back, changed and cleared.
//! Use a test engine, never a person's: it clears Chat's pins there.

#[path = "../../conversation-host/tests/found/steps.rs"]
mod found;
#[path = "../../conversation-host/tests/kept/steps.rs"]
mod kept;

use conversation_host::WaitingState;
use conversation_host::files::Cut;
use conversation_host::kept::new_id;
use conversation_host::library::LibraryFile;
use conversation_host::unsent::without_texts;
use conversation_model::Prompt;

use conversation_model::schema::{Attachment, BlobId};
use conversation_sdk::{CONFLICT, KeptPreset, PresetStore as _};
use conversation_ui::ReasoningDisplay;
use isonomic_app::App as _;
use isonomic_app::testing::TestHost;
use isonomic_chat::settings::GeneralSettings;
use isonomic_chat::store::projects::ProjectChange;
use isonomic_chat::store::{SCHEMA, SqlStore, Store, migrations, sql};
#[cfg(windows)]
use isonomic_client::pipe_connector as engine_connector;
#[cfg(unix)]
use isonomic_client::unix_connector as engine_connector;
use isonomic_proto::SqlValue;
use isonomic_proto::sql::{Column, Rows};

fn text_rows(columns: &[&str], rows: &[&[&str]]) -> Rows {
    Rows {
        columns: columns
            .iter()
            .map(|name| Column {
                name: (*name).into(),
                kind: "text".into(),
            })
            .collect(),
        rows: rows
            .iter()
            .map(|row| row.iter().map(|v| SqlValue::Text((*v).into())).collect())
            .collect(),
    }
}

fn changed() -> GeneralSettings {
    GeneralSettings {
        default_model: Some("chat-small".into()),
        reasoning: ReasoningDisplay::Expanded,
        share_location: true,
        instructions: "Use metric units.".into(),
    }
}

/// store.pins, store.pins-order, store.pin, store.unpin, store.clear-pins
#[test]
fn pins_are_written_read_in_pin_order_and_cleared_in_chats_schema() {
    let host = TestHost::new();
    let (app, _) = host.context::<isonomic_chat::Chat>();
    let store = SqlStore::new(app.client().sql());
    let db = host.engine().sql();
    db.respond(
        SCHEMA,
        sql::LOAD,
        text_rows(&["session"], &[&["b"], &["a"], &["b"]]),
    );
    host.runtime().block_on(async {
        assert_eq!(store.pins().await, Ok(vec!["b".into(), "a".into()]));
        store.set_pinned("c", true).await.expect("pin");
        store.set_pinned("a", false).await.expect("unpin");
        store.clear_pins().await.expect("clear");
    });
    let sent: Vec<_> = db
        .statements()
        .into_iter()
        .filter(|s| s.schema == SCHEMA)
        .map(|s| (s.sql, s.params))
        .collect();
    let has = |statement: &str, params: Vec<SqlValue>| {
        sent.iter()
            .any(|(sql, p)| sql.as_str() == statement && *p == params)
    };
    assert!(has(sql::CREATE, vec![]), "the table is made if missing");
    assert!(has(sql::PIN, vec![SqlValue::Text("c".into())]));
    assert!(has(sql::UNPIN, vec![SqlValue::Text("a".into())]));
    assert!(has(sql::CLEAR, vec![]));
}

/// store.settings, store.settings-defaults, store.settings-unknown
#[test]
fn settings_are_kept_one_row_each_and_unknown_rows_are_skipped() {
    let host = TestHost::new();
    let (app, _) = host.context::<isonomic_chat::Chat>();
    let store = SqlStore::new(app.client().sql());
    let db = host.engine().sql();
    db.respond(
        SCHEMA,
        sql::LOAD_SETTINGS,
        text_rows(
            &["key", "value"],
            &[
                &["default_model", "chat-small"],
                &["reasoning", "expanded"],
                &["share_location", "true"],
                &["instructions", "Use metric units."],
                &["from_a_later_version", "x"],
            ],
        ),
    );
    host.runtime().block_on(async {
        assert_eq!(store.settings().await, Ok(changed()));
        store
            .save_settings(&GeneralSettings::default())
            .await
            .expect("save");
    });
    let sent: Vec<_> = db
        .statements()
        .into_iter()
        .filter(|s| s.schema == SCHEMA)
        .collect();
    // The default model is the recommended one: no row, so it is forgotten.
    assert!(
        sent.iter()
            .any(|s| s.sql == sql::UNSET && s.params == [SqlValue::Text("default_model".into())])
    );
    assert!(sent.iter().any(|s| s.sql == sql::SET
        && s.params
            == [
                SqlValue::Text("share_location".into()),
                SqlValue::Text("false".into())
            ]));
}

/// store.refused
#[test]
fn a_store_the_engine_refuses_says_why() {
    let host = TestHost::new();
    let (app, _) = host.context::<isonomic_chat::Chat>();
    let store = SqlStore::new(app.client().sql());
    host.engine().sql().fail(sql::PIN, "the disk is full");
    let refused = host.runtime().block_on(store.set_pinned("a", true));
    assert!(refused.is_err_and(|why| why.message.contains("the disk is full")));
}

/// store.engine-round-trip
#[test]
fn on_a_real_engine_pins_and_settings_survive_a_new_connection() {
    let Ok(socket) = std::env::var("ISONOMIC_ENGINE_SOCKET") else {
        println!("feature: skipped: set ISONOMIC_ENGINE_SOCKET to run on a real engine");
        return;
    };
    let runtime = tokio::runtime::Runtime::new().expect("a runtime");
    let connect = || {
        let options = isonomic_client::Options::new("chat-store-features");
        let shell = isonomic_client::Client::start(
            runtime.handle(),
            engine_connector(socket.as_str()),
            options,
        );
        runtime.block_on(async {
            let mut live = shell.live();
            let up = tokio::time::timeout(
                std::time::Duration::from_secs(30),
                live.wait_for(|l| l.connected),
            );
            assert!(matches!(up.await, Ok(Ok(_))), "the engine did not answer");
            let token = shell
                .grant(isonomic_chat::Chat::manifest())
                .await
                .expect("grant");
            SqlStore::new(shell.scoped(token).sql())
        })
    };
    let store = connect();
    runtime.block_on(async {
        store.clear_pins().await.expect("clear");
        store.set_pinned("first", true).await.expect("pin");
        store.set_pinned("second", true).await.expect("pin");
        store.set_pinned("first", true).await.expect("pin twice");
        store.save_settings(&changed()).await.expect("save");
    });
    let again = connect();
    runtime.block_on(async {
        assert_eq!(
            again.pins().await,
            Ok(vec!["first".into(), "second".into()])
        );
        assert_eq!(again.settings().await, Ok(changed()));
        again.set_pinned("first", false).await.expect("unpin");
        assert_eq!(again.pins().await, Ok(vec!["second".into()]));
        again.clear_pins().await.expect("clear");
        assert_eq!(again.pins().await, Ok(vec![]));
        again
            .save_settings(&GeneralSettings::default())
            .await
            .expect("defaults");
        assert_eq!(again.settings().await, Ok(GeneralSettings::default()));
    });
    runtime.block_on(presets_kept_once(&store, &again));
    runtime.block_on(projects_and_their_chats(&store, &again));
    runtime.block_on(files_of_a_project(&store, &again));
    runtime.block_on(archived_chats(&store, &again));
    runtime.block_on(what_was_not_sent(&store, &again));
    let id = new_id();
    runtime.block_on(found::keeps_and_finds(store.texts(), again.texts(), &id));
    let slowest = runtime.block_on(found::finds_among_ten_thousand(store.texts(), &id));
    assert!(slowest < 100, "found in {slowest} ms");
    runtime.block_on(kept::keeps_every_version(
        store.artifacts(),
        again.artifacts(),
    ));
    runtime.block_on(kept::refuses_a_second_write(store.artifacts()));
    runtime.block_on(kept::lists_and_deletes(
        store.artifacts(),
        again.artifacts(),
    ));
    runtime.block_on(kept::lists_five_hundred(store.artifacts()));
}

/// store.presets: on a real database, a version is kept once and never
/// replaced, and one window at a time has the lease, until it gives it back.
async fn presets_kept_once(store: &SqlStore, again: &SqlStore) {
    let before = store.kept().await.expect("the migrations are made");
    let id = format!("test-{:?}", std::time::UNIX_EPOCH.elapsed().expect("now"));
    let preset = |version, text: &str| KeptPreset {
        id: id.clone(),
        version,
        text: text.into(),
    };
    store.keep(preset(1, "it's \"one\"")).await.expect("kept");
    (again.keep(preset(1, "it's \"one\"")).await).expect("the same again");
    let other = again.keep(preset(1, "another")).await;
    assert!(other.is_err_and(|why| why.code == CONFLICT));
    again.keep(preset(2, "two")).await.expect("the next");
    let mut kept = store.kept().await.expect("read");
    kept.retain(|preset| !before.contains(preset));
    assert_eq!(kept, [preset(1, "it's \"one\""), preset(2, "two")]);

    // More than one answer of the database may hold.
    let long = "x".repeat(40_000);
    for version in 3..=62 {
        store.keep(preset(version, &long)).await.expect("kept");
    }
    let mut kept = again.kept().await.expect("read in pages");
    kept.retain(|kept| kept.id == id);
    let versions: Vec<_> = kept.iter().map(|kept| kept.version).collect();
    assert_eq!(versions, (1..=62).collect::<Vec<_>>());

    assert_eq!(store.lease("one").await, Ok(true));
    assert_eq!(store.lease("one").await, Ok(true), "its own, again");
    assert_eq!(again.lease("other").await, Ok(false));
    again.release("other").await.expect("not its own");
    assert_eq!(again.lease("other").await, Ok(false));
    store.release("one").await.expect("given back");
    assert_eq!(again.lease("other").await, Ok(true));
    again.release("other").await.expect("given back");
    // The settings beside the lease are untouched by it.
    assert_eq!(store.settings().await, Ok(GeneralSettings::default()));
}

/// store.unsent: a draft and the messages that wait, kept in one window and
/// read in another; one is taken once.
async fn what_was_not_sent(store: &SqlStore, again: &SqlStore) {
    let (here, there, place) = (store.unsent(), again.unsent(), new_id());
    let file = Attachment {
        blob: BlobId::new(format!("{place}-file")),
        name: "It's \"1\" שלום.csv".into(),
        media_type: "text/csv".into(),
        bytes: 3,
        text: Some("a,'b'\nשל".into()),
    };
    let prompt = |text: &str| Prompt {
        text: text.into(),
        files: vec![file.clone()],
    };
    for words in ["First", "It's \"this\"\nשלום"] {
        here.keep_draft(&place, &prompt(words)).await.expect("kept");
    }
    let draft = there.draft(&place).await.expect("read").expect("there");
    assert_eq!(draft, without_texts(&prompt("It's \"this\"\nשלום")));

    let ids = [new_id(), new_id(), new_id()];
    for (id, words) in ids.iter().zip(["One", "Two", "Three"]) {
        here.wait(&place, id, &prompt(words)).await.expect("kept");
    }
    let waiting = there.waiting(&place).await.expect("read");
    let read: Vec<_> = waiting
        .iter()
        .map(|m| (&m.id, &m.prompt, m.state))
        .collect();
    let still = WaitingState::Waiting;
    let (one, two, three) = (prompt("One"), prompt("Two"), prompt("Three"));
    let all = [
        (&ids[0], &one, still),
        (&ids[1], &two, still),
        (&ids[2], &three, still),
    ];
    assert_eq!(read, all);
    assert_eq!(here.take(&ids[0]).await, Ok(true));
    assert_eq!(there.take(&ids[0]).await, Ok(false));
    assert_eq!(there.withdraw(&ids[0]).await, Ok(false));
    let state = there.waiting(&place).await.expect("read")[0].state;
    assert_eq!(state, WaitingState::Going);
    here.doubt(&ids[0]).await.expect("noted");
    let state = there.waiting(&place).await.expect("read")[0].state;
    assert_eq!(state, WaitingState::Unsure);
    here.give_back(&ids[0]).await.expect("given back");
    assert_eq!(there.take(&ids[0]).await, Ok(true));
    there.sent(&ids[0]).await.expect("sent");
    assert_eq!(there.withdraw(&ids[1]).await, Ok(true));
    let long = Prompt::from("שלום\n".repeat(60_000));
    here.wait(&place, &ids[1], &long).await.expect("a long one");
    let read = there.waiting(&place).await.expect("read");
    assert_eq!((&read[1].prompt, read.len()), (&long, 2));
    let files = there.forget(&place).await.expect("forgotten");
    assert_eq!(files, [file.blob.clone(), file.blob.clone()]);
    assert_eq!(here.draft(&place).await, Ok(None));
    assert_eq!(here.waiting(&place).await, Ok(Vec::new()));
}

/// store.archived: noted in one window and read in another, the last
/// archived first.
async fn archived_chats(store: &SqlStore, again: &SqlStore) {
    let [one, two] = [new_id(), new_id()];
    let read = async || {
        let mut all = again.archived().await.expect("read");
        all.retain(|chat| [&one, &two].contains(&chat));
        all
    };
    for chat in [&one, &two, &one] {
        store.set_archived(chat, true).await.expect("noted");
    }
    assert_eq!(read().await, [one.clone(), two.clone()]);
    store.set_archived(&one, false).await.expect("taken off");
    store.set_archived(&one, false).await.expect("and again");
    assert_eq!(read().await, std::slice::from_ref(&two));
    store.set_archived(&two, false).await.expect("taken off");
    assert!(read().await.is_empty());
}

/// store.project-files: kept in one window, read in another, and gone with
/// their project.
async fn files_of_a_project(store: &SqlStore, again: &SqlStore) {
    let (projects, project) = (store.projects(), new_id());
    let (here, there) = (projects.files(), again.projects().files());
    projects.make(&project, "Files", "").await.expect("made");
    let file = |n: usize, cut| LibraryFile {
        file: BlobId::new(format!("{project}-{n}")),
        name: format!("It's \"{n}\" שלום.csv"),
        media_type: "text/csv".into(),
        bytes: 33_000_000,
        text_bytes: 10,
        cut,
    };
    let cut = Cut::Lines { kept: 2, of: 90 };
    let (one, two) = (file(1, None), file(2, Some(cut)));
    here.add(&project, &one, "a,'b'\nשל").await.expect("kept");
    here.add(&project, &two, "a,\"b\"\ncdef")
        .await
        .expect("kept");
    let kept = there.files(&project).await.expect("read");
    assert_eq!(kept, [one.clone(), two.clone()]);
    let text = there.text(&project, &one.file).await.expect("read");
    assert_eq!(text.as_deref(), Some("a,'b'\nשל"));
    // Near the most one message may hold.
    let long = "שלום\n".repeat(48_000);
    let three = file(3, None);
    here.add(&project, &three, &long).await.expect("a long one");
    assert_eq!(
        there.text(&project, &three.file).await.expect("read"),
        Some(long)
    );
    here.remove(&project, &one.file).await.expect("removed");
    assert_eq!(there.text(&project, &one.file).await.expect("read"), None);
    assert!(here.add("none", &one, "a").await.is_err());
    let gone = projects.change(&project, ProjectChange::Delete);
    gone.await.expect("deleted");
    assert_eq!(there.files(&project).await.expect("read"), []);
}

/// store.projects: made, changed, pinned, put away and deleted in one
/// window and read in another, with the chats that are in them.
async fn projects_and_their_chats(store: &SqlStore, again: &SqlStore) {
    let (here, there) = (store.projects(), again.projects());
    let [one, two] = [new_id(), new_id()];
    let (chat, other) = (format!("{one}-chat"), format!("{one}-other"));
    here.make(&one, "It's \"one\"", "").await.expect("made");
    here.make(&two, "Two", "About it").await.expect("made");
    let read = async |id: &str| {
        let all = there.all().await.expect("read");
        all.into_iter().find(|project| project.id == *id)
    };
    let made = read(&one).await.expect("there");
    assert_eq!(
        (made.name.as_str(), made.about.as_str()),
        ("It's \"one\"", "")
    );
    assert_eq!((made.pinned_at, made.archived), (None, false));
    assert!(made.updated_at > 1_700_000_000_000, "{}", made.updated_at);

    let told = ProjectChange::Instruct("Be brief; 'yes'.\nשלום".into());
    let described = ProjectChange::Describe {
        name: "One".into(),
        about: "First".into(),
    };
    for change in [
        told,
        described,
        ProjectChange::Pin(true),
        ProjectChange::Archive(true),
    ] {
        here.change(&one, change).await.expect("changed");
    }
    let changed = read(&one).await.expect("there");
    assert_eq!(changed.instructions, "Be brief; 'yes'.\nשלום");
    assert_eq!(
        (changed.name.as_str(), changed.about.as_str()),
        ("One", "First")
    );
    assert!(changed.pinned_at.is_some() && changed.archived);
    here.change(&one, ProjectChange::Pin(false))
        .await
        .expect("changed");
    (here.change(&one, ProjectChange::Archive(false)).await).expect("changed");
    let back = read(&one).await.expect("there");
    assert_eq!((back.pinned_at, back.archived), (None, false));

    let placed = async |chat: &str| there.chats().await.expect("read").get(chat).cloned();
    here.place(&chat, Some(&one)).await.expect("placed");
    here.place(&other, Some(&two)).await.expect("placed");
    assert_eq!(placed(&chat).await, Some(one.clone()));
    here.place(&chat, Some(&two)).await.expect("moved");
    assert_eq!(placed(&chat).await, Some(two.clone()));
    here.place(&chat, None).await.expect("moved out");
    assert_eq!(placed(&chat).await, None);
    assert!(here.place(&chat, Some("none")).await.is_err());
    here.change(&two, ProjectChange::Delete)
        .await
        .expect("deleted");
    assert_eq!(read(&two).await, None);
    assert_eq!(placed(&other).await, None, "its chats are in none");
    here.change(&one, ProjectChange::Delete)
        .await
        .expect("deleted");
}

/// store.migrations
#[test]
fn migrations_are_made_once_each_as_a_whole() {
    let host = TestHost::new();
    let (app, _) = host.context::<isonomic_chat::Chat>();
    let store = SqlStore::new(app.client().sql());
    let db = host.engine().sql();
    let made = |version| Rows {
        rows: vec![vec![SqlValue::Int(version)]],
        ..text_rows(&["version"], &[])
    };
    let newest = i64::try_from(migrations::ALL.len()).expect("few");
    let tables = || {
        let sent = db.statements();
        let made = sent.iter().filter(|s| s.sql == migrations::MADE);
        made.count()
    };
    assert_eq!(host.runtime().block_on(store.kept()), Ok(Vec::new()));
    assert_eq!(tables(), migrations::ALL.len());
    db.respond(SCHEMA, migrations::NEWEST, made(newest));
    assert_eq!(host.runtime().block_on(store.kept()), Ok(Vec::new()));
    assert_eq!(tables(), migrations::ALL.len(), "nothing is made twice");
    db.respond(SCHEMA, migrations::NEWEST, made(0));
    db.fail(migrations::ALL[0][0], "the disk is full");
    let refused = host.runtime().block_on(store.kept());
    assert!(refused.is_err_and(|why| why.message.contains("the disk is full")));
}
