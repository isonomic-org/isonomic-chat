// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chat after a restart: opened again while the engine, or the database
//! behind it, is still starting, it shows its chats, their history, their
//! pins, the settings and the models once each can be read, with nobody
//! asking it to try again.

extern crate ui as gpui;

mod support;

use conversation_host::{ConversationHost, HostError, NewSession, ScriptedHost, SessionQuery};
use conversation_model::TurnState;
use conversation_sdk::SdkHost;
use conversation_ui::ReasoningDisplay;
use futures::channel::oneshot;
use isonomic_app::testing::{OpenApp, TestHost, wait_until};
use isonomic_chat::settings::GeneralSettings;
use isonomic_chat::store::{MemoryStore, SCHEMA, Store, StoreFuture, sql};
use isonomic_chat::{Backend, Chat, ChatShell};
use isonomic_proto::sql::{Column, Rows};
use isonomic_proto::{ErrorCode, SqlValue, WireError};
use isonomic_testkit::Interface;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;
use ui::test::TestWindowExt as _;
use ui::{AppContext as _, Entity, SharedString, TestAppContext};

fn open(cx: &mut TestAppContext, host: &TestHost) -> (OpenApp, Entity<ChatShell>) {
    let open = host.open::<Chat>(cx);
    let chat = open.root::<Chat>(cx);
    let shell = chat.read_with(cx, |chat, _| chat.shell().clone());
    (open, shell)
}

/// Let Chat's waits pass and the engine answer until `done` holds.
fn pass_until(
    cx: &mut TestAppContext,
    shell: &Entity<ChatShell>,
    what: &str,
    done: impl Fn(&ChatShell) -> bool,
) {
    for _ in 0..1_000 {
        cx.run_until_parked();
        if shell.read_with(cx, |shell, _| done(shell)) {
            return;
        }
        cx.executor().advance_clock(Duration::from_millis(250));
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("{what} never came back");
}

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

/// A chat with one finished turn, made in an earlier run of the app that has
/// since closed, with its pin and the settings kept in Chat's schema.
fn earlier_run(cx: &mut TestAppContext, host: &TestHost) -> SharedString {
    cx.update(ui::init);
    host.engine().agents().reply("Take the tram.");
    let (app, shell) = open(cx, host);
    wait_until(cx, &shell, |shell| shell.is_loaded());
    cx.update_window(app.window.into(), |_, window, cx| {
        shell.update(cx, |shell, cx| shell.set_draft("Lisbon trip", window, cx));
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .unwrap();
    let thread = shell.read_with(cx, |shell, _| {
        let id = shell.sessions()[0].id.clone();
        shell.thread(&id).cloned().expect("a conversation")
    });
    wait_until(cx, &thread, |view| {
        let thread = view.thread();
        (thread.turns().last()).is_some_and(|turn| turn.state == TurnState::Done)
    });
    let session = thread.read_with(cx, |view, _| view.session());
    let id = session.expect("a session").0;
    let db = host.engine().sql();
    db.respond(SCHEMA, sql::LOAD, text_rows(&["session"], &[&[&id]]));
    db.respond(
        SCHEMA,
        sql::LOAD_SETTINGS,
        text_rows(&["key", "value"], &[&["reasoning", "expanded"]]),
    );
    drop((shell, thread));
    cx.update_window(app.window.into(), |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    id.into()
}

/// tools.first-message
#[ui::test]
fn a_new_chat_offers_its_tools_before_its_first_message(cx: &mut TestAppContext) {
    let host = TestHost::new();
    support::name_engine_models(&host);
    earlier_run(cx, &host);
    let calls = host.engine().calls();
    let at = |method: &str| calls.iter().position(|call| call.method == method);
    let offered = at("tools.register_client").expect("the ask tools are offered");
    assert!(offered < at("sessions.send").expect("sent"));
}

/// Let the engine answer until `done` holds, with the view's clock still.
fn settle_until(cx: &mut TestAppContext, done: impl Fn(&mut TestAppContext) -> bool) {
    for _ in 0..1_000 {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("the engine never answered");
}

/// tools.desk-first
#[ui::test]
fn a_message_after_an_outage_goes_with_the_tools(cx: &mut TestAppContext) {
    let host = TestHost::new();
    support::name_engine_models(&host);
    let id = earlier_run(cx, &host);
    let (app, shell) = open(cx, &host);
    wait_until(cx, &shell, |shell| shell.is_loaded());
    let view = cx
        .update_window(app.window.into(), |_, window, cx| {
            shell.update(cx, |shell, cx| {
                shell.open_session(id.clone(), window, cx);
                shell.thread(&id).cloned().expect("a conversation")
            })
        })
        .unwrap();
    wait_until(cx, &view, |view| !view.thread().turns().is_empty());
    // Away long enough that the view waits seconds between its tries.
    host.engine().go_offline();
    for _ in 0..24 {
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(250));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(view.read_with(cx, |view, _| view.is_reconnecting()));
    let before = host.engine().calls().len();
    host.engine().go_online();
    host.engine().agents().reply("And the ferry.");
    // The connection comes back by itself; the view's clock stands still.
    settle_until(cx, |_| host.engine().calls().len() > before);
    cx.update(|cx| view.update(cx, |view, cx| view.send("And then?".into(), cx)));
    settle_until(cx, |cx| {
        view.read_with(cx, |view, _| view.pending_requests() == 0)
    });
    let calls = host.engine().calls().split_off(before);
    let at = |method: &str| calls.iter().position(|call| call.method == method);
    let sent = at("sessions.send").expect("sent");
    let offered = at("tools.register_client").expect("offered again");
    assert!(offered < sent);
}

fn pinned(shell: &ChatShell, id: &SharedString) -> bool {
    shell.sessions().iter().any(|s| s.id == *id && s.pinned)
}

/// persist.engine-late
#[ui::test]
fn chats_opened_before_the_engine_is_back_show_once_it_is(cx: &mut TestAppContext) {
    let host = TestHost::new();
    support::name_engine_models(&host);
    let id = earlier_run(cx, &host);

    // The engine stops, and Chat starts before it is up again.
    host.engine().go_offline();
    let (app, _) = host.context::<Chat>();
    let sdk = SdkHost::new(app.client().agents());
    host.runtime().block_on(async {
        while sdk.list(SessionQuery::default()).await.is_ok() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    });
    let (app, shell) = open(cx, &host);
    wait_until(cx, &shell, |shell| {
        shell.load_error().is_some() && shell.models_failed() && shell.settings_error().is_some()
    });
    assert!(shell.read_with(cx, |shell, _| shell.sessions().is_empty()));

    host.engine().go_online();
    pass_until(cx, &shell, "the chat", |shell| {
        shell.sessions().iter().any(|s| s.id == id) && shell.load_error().is_none()
    });
    pass_until(cx, &shell, "the pin", |shell| pinned(shell, &id));
    pass_until(cx, &shell, "the models", |shell| {
        !shell.models_failed() && shell.catalog().is_some_and(|c| !c.options().is_empty())
    });
    pass_until(cx, &shell, "the settings", |shell| {
        shell.general_settings().reasoning == ReasoningDisplay::Expanded
            && shell.settings_error().is_none()
    });

    // Its history is there too.
    cx.update_window(app.window.into(), |_, window, cx| {
        shell.update(cx, |shell, cx| shell.open_session(id.clone(), window, cx));
    })
    .unwrap();
    let thread = shell.read_with(cx, |shell, _| shell.thread(&id).cloned().expect("a view"));
    wait_until(cx, &thread, |view| !view.thread().turns().is_empty());
    thread.read_with(cx, |view, _| {
        let thread = view.thread();
        assert_eq!(thread.turns()[0].prompt, "Lisbon trip");
        assert_eq!(thread.turns()[0].reply(), "Take the tram.");
    });
}

/// persist.database-late: the engine answers before its database is up, so
/// the chats list while pins and settings cannot be read yet.
#[ui::test]
fn pins_and_settings_show_once_the_database_is_up(cx: &mut TestAppContext) {
    let host = TestHost::new();
    support::name_engine_models(&host);
    let id = earlier_run(cx, &host);
    host.engine().fail(
        Interface::Sql,
        WireError::new(ErrorCode::Internal, "the database is not available"),
    );
    let (_app, shell) = open(cx, &host);
    wait_until(cx, &shell, |shell| {
        shell.is_loaded() && shell.settings_error().is_some()
    });
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.sessions().len(), 1, "the chat does not wait");
        assert!(!pinned(shell, &id));
    });

    host.engine().recover(Interface::Sql);
    pass_until(cx, &shell, "the pin", |shell| pinned(shell, &id));
    pass_until(cx, &shell, "the settings", |shell| {
        shell.general_settings().reasoning == ReasoningDisplay::Expanded
            && shell.settings_error().is_none()
    });
}

/// What the engine answers while its database is not up.
fn starting() -> HostError {
    HostError::new("internal", "the database is not available")
}

fn scripted_chat(host: &ScriptedHost, title: &str) -> String {
    let new = NewSession {
        preset: isonomic_chat::PRESET.into(),
        title: Some(title.into()),
        ..Default::default()
    };
    futures::executor::block_on(host.create(new)).unwrap().0
}

fn scripted(
    cx: &mut TestAppContext,
    host: &ScriptedHost,
    store: Rc<dyn Store>,
) -> Entity<ChatShell> {
    cx.update(|cx| {
        ui::init(cx);
        isonomic_chat::init(cx);
    });
    let backend = Backend {
        host: Rc::new(host.clone()),
        store,
        install_model: None,
    };
    cx.update(|cx| {
        ui::open_window(Default::default(), cx, |window, cx| {
            cx.new(|cx| ChatShell::new(Some(backend), window, cx))
        })
        .expect("open the test window")
        .1
    })
}

/// Settings read late never undo a model picked while they were on the way.
#[ui::test]
fn settings_read_late_keep_the_model_picked_meanwhile(cx: &mut TestAppContext) {
    let (host, store) = (ScriptedHost::new(), Rc::new(MemoryStore::default()));
    let kept = GeneralSettings {
        default_model: Some("stored".into()),
        ..Default::default()
    };
    futures::executor::block_on(store.save_settings(&kept)).unwrap();
    store.fail_reads(starting());
    let shell = scripted(cx, &host, store.clone());
    cx.run_until_parked();
    shell.update(cx, |shell, cx| shell.pick_model("picked".into(), cx));

    store.accept_reads();
    pass_until(cx, &shell, "the settings", |shell| {
        shell.general_settings() == kept
    });
    shell.read_with(cx, |shell, _| assert_eq!(shell.model(), Some("picked")));
}

/// A refusal that waiting cannot change is shown once, not asked again.
#[ui::test]
fn a_list_refused_for_good_is_not_asked_again(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    host.refuse_list(HostError::new("capability_denied", "Not allowed."));
    let shell = scripted(cx, &host, Rc::new(MemoryStore::default()));
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_secs(60));
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.loads_finished(), 1);
        assert_eq!(shell.load_error().map(|e| e.as_ref()), Some("Not allowed."));
    });
}

/// Waiting for the pins never lists the chats again, which could undo what
/// the person did to them meanwhile.
#[ui::test]
fn pins_read_late_leave_the_chats_as_they_are(cx: &mut TestAppContext) {
    let (host, store) = (ScriptedHost::new(), Rc::new(MemoryStore::default()));
    let (lisbon, _) = (
        scripted_chat(&host, "Lisbon"),
        scripted_chat(&host, "Porto"),
    );
    futures::executor::block_on(store.set_pinned(&lisbon, true)).unwrap();
    store.fail_reads(starting());
    let shell = scripted(cx, &host, store.clone());
    cx.run_until_parked();
    let id = SharedString::from(lisbon);
    assert!(!shell.read_with(cx, |shell, _| pinned(shell, &id)));

    store.accept_reads();
    pass_until(cx, &shell, "the pin", |shell| pinned(shell, &id));
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.loads_finished(), 1, "the chats were listed once");
        assert_eq!(shell.sessions()[0].id, id, "pinned on top");
        assert_eq!(shell.sessions().len(), 2);
    });
}

type Pins = Result<Vec<String>, HostError>;

/// A store whose pins answer only when the test sends the answer.
#[derive(Default)]
struct SlowPins {
    kept: MemoryStore,
    asked: RefCell<Vec<oneshot::Sender<Pins>>>,
}

impl SlowPins {
    fn answer(&self, pins: Pins) {
        let asked = self.asked.borrow_mut().pop().expect("a read of the pins");
        asked.send(pins).expect("the read still waits");
    }
}

impl Store for SlowPins {
    fn texts(&self) -> Rc<dyn conversation_host::found::TextStore> {
        self.kept.texts()
    }

    fn artifacts(&self) -> Rc<dyn conversation_host::ArtifactStore> {
        self.kept.artifacts()
    }

    fn projects(&self) -> Rc<dyn isonomic_chat::store::projects::ProjectStore> {
        self.kept.projects()
    }

    fn unsent(&self) -> Rc<dyn conversation_host::UnsentStore> {
        self.kept.unsent()
    }

    fn pins(&self) -> StoreFuture<Vec<String>> {
        let (answer, read) = oneshot::channel();
        self.asked.borrow_mut().push(answer);
        Box::pin(async move { read.await.expect("an answer") })
    }

    fn set_pinned(&self, session: &str, pinned: bool) -> StoreFuture<()> {
        self.kept.set_pinned(session, pinned)
    }

    fn clear_pins(&self) -> StoreFuture<()> {
        self.kept.clear_pins()
    }

    fn archived(&self) -> StoreFuture<Vec<String>> {
        self.kept.archived()
    }

    fn set_archived(&self, session: &str, archived: bool) -> StoreFuture<()> {
        self.kept.set_archived(session, archived)
    }

    fn settings(&self) -> StoreFuture<GeneralSettings> {
        self.kept.settings()
    }

    fn save_settings(&self, settings: &GeneralSettings) -> StoreFuture<()> {
        self.kept.save_settings(settings)
    }
}

/// Pins read before the person pinned a chat never undo that pin.
#[ui::test]
fn a_pin_set_while_the_pins_are_read_late_stays(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let lisbon: SharedString = scripted_chat(&host, "Lisbon").into();
    let store = Rc::new(SlowPins::default());
    let shell = scripted(cx, &host, store.clone());
    cx.run_until_parked();
    store.answer(Err(starting()));
    let asked = |_: &ChatShell| !store.asked.borrow().is_empty();
    pass_until(cx, &shell, "a second read", asked);

    // Pinned while that read is on its way; its answer is from before.
    shell.update(cx, |shell, cx| shell.set_pinned(&lisbon, true, cx));
    cx.run_until_parked();
    store.answer(Ok(Vec::new()));
    cx.run_until_parked();
    assert!(shell.read_with(cx, |shell, _| pinned(shell, &lisbon)));

    // The pins are read again, and that answer has it.
    pass_until(cx, &shell, "a third read", asked);
    store.answer(Ok(vec![lisbon.to_string()]));
    cx.run_until_parked();
    assert!(shell.read_with(cx, |shell, _| pinned(shell, &lisbon)));
}
