// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chat's settings: the page the window draws, a default model that runs the
//! next chat, reasoning as set in every open conversation, a refusal that
//! shows, and what an earlier Chat kept moved to the window once.

extern crate ui as gpui;

use conversation_host::{HostError, ScriptedHost};
use conversation_model::{Availability, ModelCatalog, ModelOption};
use conversation_ui::ReasoningDisplay;
use isonomic_app::settings::{Json, ScriptedKeeper, named};
use isonomic_app::testing::{TestHost, check_page, wait_until};
use isonomic_chat::settings::{
    self, DEFAULT_MODEL, GeneralSettings, INSTRUCTIONS, REASONING, Reasoning,
};
use isonomic_chat::store::{MemoryStore, Store};
use isonomic_chat::{APP_ID, Chat, ChatShell, ConversationHost, Route, SettingsPage};
use std::rc::Rc;
use std::time::Duration;
use ui::test::TestWindowExt as _;
use ui::{AppContext as _, Entity, TestAppContext, VisualTestContext};

fn open(
    cx: &mut TestAppContext,
    host: ScriptedHost,
    store: Rc<dyn Store>,
) -> (Entity<ChatShell>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        isonomic_chat::init(cx);
    });
    let backend = isonomic_chat::Backend {
        host: Rc::new(host) as Rc<dyn ConversationHost>,
        store,
        install_model: None,
    };
    let (shell, vcx) = cx.add_window_view(|window, cx| ChatShell::new(Some(backend), window, cx));
    vcx.run_until_parked();
    (shell, vcx)
}

fn models() -> ModelCatalog {
    let option = |id: &str, name: &str| ModelOption {
        id: id.into(),
        name: name.into(),
        remote: false,
        availability: Availability::Installed,
    };
    ModelCatalog::new(
        vec![option("small", "Small"), option("large", "Large")],
        Some("small".into()),
    )
}

fn stored() -> GeneralSettings {
    GeneralSettings {
        default_model: Some("large".into()),
        reasoning: ReasoningDisplay::Expanded,
        instructions: "Use metric units.".into(),
    }
}

fn now(cx: &mut VisualTestContext) -> GeneralSettings {
    cx.update(|_, cx| GeneralSettings::now(cx))
}

/// Let the window say whether it kept what was moved, and the store note it.
fn moved(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
}

fn holds_old(store: &MemoryStore) -> bool {
    let old = futures::executor::block_on(store.old_settings());
    old.expect("read").is_some()
}

/// Start the window's settings with what `kept` holds.
fn keep_with(cx: &mut TestAppContext, kept: &[(&str, Json)]) -> Rc<ScriptedKeeper> {
    let keeper = Rc::new(ScriptedKeeper::default());
    for (key, value) in kept {
        let name = (APP_ID.to_owned(), (*key).to_owned());
        keeper.kept.borrow_mut().insert(name, value.clone());
    }
    cx.update(|cx| isonomic_app::settings::init(keeper.clone(), cx));
    keeper
}

/// settings.page
#[test]
fn the_page_holds_to_the_windows_rules() {
    check_page::<Chat>();
    let page = settings::page().data();
    let titles: Vec<_> = page.groups.iter().map(|g| g.title.as_str()).collect();
    assert_eq!(titles, ["New chats", "Replies"]);
    let json = serde_json::to_string(&page).expect("json");
    for said in [
        "chat.default_model",
        "chat.instructions",
        "chat.reasoning",
        "delete-all",
    ] {
        assert!(json.contains(said), "{said}");
    }
    assert!(!json.to_lowercase().contains("location"));
}

/// settings.moved: what an earlier Chat kept applies at the start.
#[ui::test]
fn what_an_earlier_chat_kept_is_moved_once(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    host.set_models(models());
    let store = Rc::new(MemoryStore::default());
    store.hold_old_settings(&stored());
    let (shell, vcx) = open(cx, host.clone(), store.clone());
    assert_eq!(now(vcx), stored());
    vcx.update(|_, cx| {
        assert_eq!(shell.read(cx).model(), Some("large"));
        assert_eq!(shell.read(cx).settings_error(cx), None);
    });
    moved(vcx);
    assert!(!holds_old(&store));

    // The next chat runs on the default model and shows reasoning open.
    vcx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.set_draft("Hello", window, cx));
    });
    vcx.simulate_keystrokes("enter");
    vcx.run_until_parked();
    assert_eq!(host.created()[0].model.as_deref(), Some("large"));
    let thread = vcx.update(|_, cx| {
        let shell = shell.read(cx);
        let id = shell.sessions()[0].id.clone();
        shell.thread(&id).expect("its conversation").clone()
    });
    vcx.update(|_, cx| assert_eq!(thread.read(cx).reasoning(), ReasoningDisplay::Expanded));

    // Back to the defaults, then a new start: they stay.
    vcx.update(|_, cx| GeneralSettings::default().keep(cx));
    vcx.run_until_parked();
    let backend = isonomic_chat::Backend {
        host: Rc::new(host) as Rc<dyn ConversationHost>,
        store,
        install_model: None,
    };
    let (_again, vcx) = vcx.add_window_view(|window, cx| ChatShell::new(Some(backend), window, cx));
    vcx.run_until_parked();
    moved(vcx);
    assert_eq!(now(vcx), GeneralSettings::default());
}

/// settings.moved-around: a choice made in the window since is kept.
#[ui::test]
fn a_value_already_chosen_in_the_window_is_not_moved_over(cx: &mut TestAppContext) {
    let chosen = [("chat.reasoning", Json::from("hidden"))];
    let keeper = keep_with(cx, &chosen);
    let store = Rc::new(MemoryStore::default());
    store.hold_old_settings(&stored());
    let (_shell, vcx) = open(cx, ScriptedHost::new(), store);
    let kept = GeneralSettings {
        reasoning: ReasoningDisplay::Hidden,
        ..stored()
    };
    assert_eq!(now(vcx), kept);
    let written: Vec<_> = keeper.calls.borrow().iter().map(|c| c.1.clone()).collect();
    assert_eq!(written, ["chat.default_model", "chat.instructions"]);
}

/// settings.moved-refused
#[ui::test]
fn what_the_window_did_not_keep_is_moved_again(cx: &mut TestAppContext) {
    let keeper = keep_with(cx, &[]);
    *keeper.refuse.borrow_mut() = Some("The disk is full.".into());
    let store = Rc::new(MemoryStore::default());
    store.hold_old_settings(&stored());
    let (shell, vcx) = open(cx, ScriptedHost::new(), store.clone());
    moved(vcx);
    assert!(holds_old(&store), "asked for again at the next start");
    vcx.update(|_, cx| assert!(shell.read(cx).settings_error(cx).is_some()));
    *keeper.refuse.borrow_mut() = None;
    vcx.update(|_, cx| stored().keep(cx));
    vcx.run_until_parked();
    vcx.update(|_, cx| assert_eq!(shell.read(cx).settings_error(cx), None));
    assert_eq!(now(vcx), stored());
}

/// settings.moved-refused: neither a refusal nor the move itself takes the
/// model the person picked meanwhile.
#[ui::test]
fn a_model_picked_during_a_refused_move_stays_picked(cx: &mut TestAppContext) {
    let keeper = keep_with(cx, &[]);
    *keeper.refuse.borrow_mut() = Some("The disk is full.".into());
    let store = Rc::new(MemoryStore::default());
    store.hold_old_settings(&stored());
    store.fail_reads(HostError::new("internal", "not up yet"));
    let (shell, vcx) = open(cx, ScriptedHost::new(), store.clone());
    vcx.update(|_, cx| shell.update(cx, |shell, cx| shell.pick_model("small".into(), cx)));
    store.accept_reads();
    moved(vcx);
    assert_eq!(now(vcx), GeneralSettings::default());
    vcx.update(|_, cx| assert_eq!(shell.read(cx).model(), Some("small")));
}

/// settings.moved-cleared: instructions cleared right after they were moved
/// are in no new chat, and noting the move is tried again.
#[ui::test]
fn moved_instructions_cleared_at_once_stay_cleared(cx: &mut TestAppContext) {
    let store = Rc::new(MemoryStore::default());
    store.hold_old_settings(&stored());
    let base = "id = 'chat'";
    let told = settings::Told::default();
    let drafts = isonomic_chat::preset::drafts(store.clone(), told.clone());
    let all = |drafts: &conversation_sdk::Drafts| {
        let made = futures::executor::block_on(drafts(base.to_owned())).expect("derived");
        made.iter().any(|draft| draft.text.contains("metric"))
    };
    assert!(all(&drafts), "until it is known, the old ones count");
    *told.borrow_mut() = Some(String::new());
    assert!(!all(&drafts));

    store.refuse_writes_with(HostError::new("internal", "not up"));
    let (_shell, vcx) = open(cx, ScriptedHost::new(), store.clone());
    vcx.update(|_, cx| INSTRUCTIONS.set(String::new(), cx).expect("taken"));
    moved(vcx);
    assert!(holds_old(&store));
    store.accept_writes();
    moved(vcx);
    assert!(!holds_old(&store));
}

/// settings.delete-all: a list refused for good is asked for again by the
/// press, and a second refusal calls the delete off.
#[ui::test]
fn a_delete_of_all_never_waits_for_a_later_list(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let new = conversation_host::NewSession {
        preset: "chat".into(),
        title: Some("Lisbon".into()),
        ..Default::default()
    };
    futures::executor::block_on(host.create(new)).expect("made");
    let refused = || HostError::new("capability_denied", "Not allowed.");
    host.refuse_list(refused());
    let (shell, vcx) = open(cx, host.clone(), Rc::new(MemoryStore::default()));
    let press = |vcx: &mut VisualTestContext| {
        vcx.update(|window, cx| shell.update(cx, |s, cx| s.delete_all_asked(window, cx)));
        vcx.run_until_parked();
    };
    let shown = |vcx: &mut VisualTestContext| vcx.update(|_, cx| shell.read(cx).sessions().len());
    host.refuse_list(refused());
    press(vcx);
    vcx.update(|_, cx| shell.update(cx, |shell, cx| shell.reload(cx)));
    vcx.run_until_parked();
    assert_eq!(shown(vcx), 1, "called off with the refusal");
    press(vcx);
    assert_eq!(shown(vcx), 0);
}

/// settings.live: a change on the window's page, by name, changes Chat now.
#[ui::test]
fn a_change_in_the_window_shows_in_chat_at_once(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    host.set_models(models());
    let (shell, vcx) = open(cx, host.clone(), Rc::new(MemoryStore::default()));
    let say = |vcx: &mut VisualTestContext, text: &str| {
        vcx.update(|window, cx| {
            shell.update(cx, |shell, cx| {
                shell.new_chat(window, cx);
                shell.set_draft(text, window, cx)
            });
        });
        vcx.simulate_keystrokes("enter");
        vcx.run_until_parked();
    };
    say(vcx, "Before");
    let set = |vcx: &mut VisualTestContext, key: &str, value: Json| {
        vcx.update(|_, cx| {
            let setting = named(APP_ID, key, cx).expect("Chat's");
            setting.set_json(&value, cx).expect("taken");
        });
        vcx.run_until_parked();
    };
    set(vcx, "chat.reasoning", "expanded".into());
    set(vcx, "chat.default_model", "large".into());
    vcx.update(|_, cx| {
        let shell = shell.read(cx);
        let id = shell.sessions()[0].id.clone();
        let thread = shell.thread(&id).expect("its conversation").read(cx);
        assert_eq!(thread.reasoning(), ReasoningDisplay::Expanded);
        assert_eq!(shell.model(), Some("large"));
        assert_eq!(DEFAULT_MODEL.get(cx).as_deref(), Some("large"));
        assert_eq!(REASONING.get(cx), Reasoning::Expanded);
    });
    say(vcx, "After");
    let made: Vec<_> = host.created().iter().map(|new| new.model.clone()).collect();
    assert_eq!(made, [Some("small".into()), Some("large".into())]);

    // A model that is gone gives way to the recommended one.
    set(vcx, "chat.default_model", "removed".into());
    let next = vcx.update(|_, cx| shell.read(cx).model_for_new_chat());
    assert_eq!(next.as_deref(), Some("small"));
}

#[ui::test]
fn unreadable_settings_keep_the_defaults(cx: &mut TestAppContext) {
    let store = Rc::new(MemoryStore::default());
    store.hold_old_settings(&stored());
    store.refuse_reads("locked");
    let (shell, vcx) = open(cx, ScriptedHost::new(), store.clone());
    vcx.update(|_, cx| assert!(shell.read(cx).settings_unread()));
    assert_eq!(now(vcx), GeneralSettings::default());
    moved(vcx);
    store.accept_reads();
    assert!(holds_old(&store));
}

/// settings.kept-by-chat: in a window that does not start the settings, they
/// are in the store it gave Chat.
#[ui::test]
fn a_window_that_does_not_start_the_settings_keeps_them_too(cx: &mut TestAppContext) {
    let host = TestHost::new();
    let (app, _) = host.context::<Chat>();
    app.settings().set("chat.instructions", &"Be brief.");
    cx.update(|cx| {
        settings::start(app.settings(), cx);
        assert_eq!(INSTRUCTIONS.get(cx), "Be brief.");
        REASONING.set(Reasoning::Hidden, cx).expect("taken");
        INSTRUCTIONS.reset(cx);
    });
    cx.run_until_parked();
    let kept: Option<String> = app.settings().get("chat.reasoning");
    assert_eq!(kept.as_deref(), Some("hidden"));
    assert_eq!(app.settings().get::<String>("chat.instructions"), None);
}

/// settings.delete-all: asked by the window, which may have opened Chat only
/// for this, before its chats are listed.
#[ui::test]
fn the_window_deletes_every_chat_once_they_are_listed(cx: &mut TestAppContext) {
    let host = TestHost::new();
    let (app, _) = host.context::<Chat>();
    let sdk = conversation_sdk::SdkHost::new(app.client().agents());
    for title in ["Lisbon", "Porto"] {
        let new = conversation_host::NewSession {
            preset: "chat".into(),
            title: Some(title.into()),
            ..Default::default()
        };
        let made = host.runtime().block_on(sdk.create(new));
        made.expect("made");
    }
    let open = host.open::<Chat>(cx);
    let chat = open.root::<Chat>(cx);
    let shell = chat.read_with(cx, |chat, _| chat.shell().clone());
    let act = |cx: &mut TestAppContext| {
        cx.update_window(open.window.into(), |_, window, cx| {
            chat.update(cx, |chat, cx| {
                isonomic_app::App::run_act(chat, "delete-all", window, cx)
            });
        })
        .expect("open");
    };
    let note = |cx: &mut TestAppContext, id: &str| {
        chat.read_with(cx, |chat, cx| isonomic_app::App::row_note(chat, id, cx))
    };
    assert!(!shell.read_with(cx, |shell, _| shell.is_loaded()));
    assert_eq!(note(cx, "delete-all/ask"), None);
    act(cx);
    wait_until(cx, &shell, |shell| {
        shell.is_loaded() && shell.sessions().is_empty() && !shell.is_saving()
    });
    let entries = sdk.list(Default::default());
    let left = host.runtime().block_on(entries).expect("listed");
    assert!(left.is_empty(), "{left:?}");
    assert!(note(cx, "delete-all").is_some_and(|note| note.contains("no chats")));
    // With none, a press does nothing.
    act(cx);
    assert!(shell.read_with(cx, |shell, _| !shell.is_saving()));
}

/// context.no-location
#[test]
fn a_turn_says_the_date_and_never_a_place() {
    let context = settings::turn_context()();
    assert!(!context.location);
    let date = context.date.expect("today's date");
    assert_eq!(date.len(), "2026-12-05".len());
}

#[ui::test]
fn settings_open_on_general_or_the_page_asked_for(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    host.set_models(models());
    let (shell, vcx) = open(cx, host, Rc::new(MemoryStore::default()));
    for page in [
        SettingsPage::Inference,
        SettingsPage::Chats,
        SettingsPage::General,
    ] {
        vcx.update(|_, cx| shell.update(cx, |shell, cx| shell.open_settings_page(page, cx)));
        vcx.run_until_parked();
        vcx.update(|window, cx| {
            window.render_frame(cx);
            assert_eq!(shell.read(cx).settings_page(), page);
        });
    }
    // Opened with no page asked for, it is on General again.
    vcx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_settings_page(SettingsPage::Chats, cx);
            shell.open_settings(cx);
        });
        assert_eq!(shell.read(cx).settings_page(), SettingsPage::General);
    });
    vcx.update(|_, cx| assert_eq!(shell.read(cx).route(), &Route::Settings));
}

#[test]
fn locales_read_as_language_tags() {
    assert_eq!(
        settings::language_tag("en_GB.UTF-8").as_deref(),
        Some("en-GB")
    );
    assert_eq!(settings::language_tag("fr").as_deref(), Some("fr"));
    assert_eq!(
        settings::language_tag("de_DE@euro").as_deref(),
        Some("de-DE")
    );
    assert_eq!(settings::language_tag("C"), None);
    assert_eq!(settings::language_tag("POSIX.UTF-8"), None);
    assert_eq!(settings::language_tag(""), None);
}
