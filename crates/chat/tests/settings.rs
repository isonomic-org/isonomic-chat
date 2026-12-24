// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Settings › General: what the store keeps comes back at the start, a new
//! default model runs the next chat, reasoning shows as set in every open
//! conversation, a write the store refuses says so, and each turn reads the
//! settings as they are now.

extern crate ui as gpui;

use conversation_host::{HostError, ScriptedHost};
use conversation_model::{Availability, ModelCatalog, ModelOption};
use conversation_ui::ReasoningDisplay;
use isonomic_chat::settings::{self, GeneralSettings, Shared};
use isonomic_chat::store::{MemoryStore, Store, StoreFuture};
use isonomic_chat::{ChatShell, ConversationHost, Route, SettingsPage};
use std::rc::Rc;
use ui::test::TestWindowExt as _;
use ui::{Entity, TestAppContext, VisualTestContext};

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
        share_location: true,
        instructions: "Use metric units.".into(),
    }
}

#[test]
fn the_memory_store_keeps_the_settings() {
    let store = MemoryStore::default();
    let read = |store: &MemoryStore| futures::executor::block_on(store.settings());
    assert_eq!(read(&store), Ok(GeneralSettings::default()));
    futures::executor::block_on(store.save_settings(&stored())).expect("saved");
    assert_eq!(read(&store), Ok(stored()));
    // The recommended model is no row at all.
    let recommended = GeneralSettings {
        default_model: None,
        ..stored()
    };
    futures::executor::block_on(store.save_settings(&recommended)).expect("saved");
    assert_eq!(read(&store), Ok(recommended));
}

#[ui::test]
fn stored_settings_apply_at_the_start(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    host.set_models(models());
    let store = Rc::new(MemoryStore::default());
    futures::executor::block_on(store.save_settings(&stored())).expect("saved");
    let (shell, vcx) = open(cx, host.clone(), store);
    vcx.update(|_, cx| {
        let shell = shell.read(cx);
        assert_eq!(shell.general_settings(), stored());
        assert_eq!(shell.model(), Some("large"));
        assert_eq!(shell.settings_error(), None);
    });

    // The next chat runs on the default model and shows reasoning open.
    vcx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.set_draft("Hello", window, cx));
    });
    vcx.simulate_keystrokes("enter");
    vcx.run_until_parked();
    assert_eq!(host.created()[0].model.as_deref(), Some("large"));
    vcx.update(|_, cx| {
        let shell = shell.read(cx);
        let Route::Session(id) = shell.route().clone() else {
            panic!("the chat opened");
        };
        let thread = shell.thread(&id).expect("its conversation").read(cx);
        assert_eq!(thread.reasoning(), ReasoningDisplay::Expanded);
    });
}

#[ui::test]
fn a_change_applies_and_is_kept(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    host.set_models(models());
    let store = Rc::new(MemoryStore::default());
    let (shell, vcx) = open(cx, host, store.clone());
    vcx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.set_draft("Hello", window, cx));
    });
    vcx.simulate_keystrokes("enter");
    vcx.run_until_parked();

    vcx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_settings_page(SettingsPage::General, cx);
            shell.set_general_settings(stored(), cx);
        })
    });
    vcx.run_until_parked();
    let kept = futures::executor::block_on(store.settings());
    assert_eq!(kept, Ok(stored()));
    vcx.update(|_, cx| {
        let shell = shell.read(cx);
        assert_eq!(shell.route(), &Route::Settings);
        assert_eq!(shell.model(), Some("large"));
        // The chat already open shows reasoning as set now.
        let id = shell.sessions()[0].id.clone();
        let thread = shell.thread(&id).expect("its conversation").read(cx);
        assert_eq!(thread.reasoning(), ReasoningDisplay::Expanded);
    });
}

#[ui::test]
fn a_refused_write_says_so_until_one_lands(cx: &mut TestAppContext) {
    let store = Rc::new(MemoryStore::default());
    let (shell, vcx) = open(cx, ScriptedHost::new(), store.clone());
    store.refuse_writes("disk full");
    vcx.update(|_, cx| shell.update(cx, |shell, cx| shell.set_general_settings(stored(), cx)));
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let shell = shell.read(cx);
        assert!(shell.settings_error().is_some());
        // The change still applies here.
        assert_eq!(shell.general_settings(), stored());
    });
    store.accept_writes();
    let calmer = GeneralSettings {
        reasoning: ReasoningDisplay::Hidden,
        ..stored()
    };
    vcx.update(|_, cx| shell.update(cx, |shell, cx| shell.set_general_settings(calmer, cx)));
    vcx.run_until_parked();
    vcx.update(|_, cx| assert_eq!(shell.read(cx).settings_error(), None));
}

#[ui::test]
fn unreadable_settings_keep_the_defaults(cx: &mut TestAppContext) {
    let store = Rc::new(MemoryStore::default());
    store.refuse_reads("locked");
    let (shell, vcx) = open(cx, ScriptedHost::new(), store);
    vcx.update(|_, cx| {
        let shell = shell.read(cx);
        assert!(shell.settings_error().is_some());
        assert_eq!(shell.general_settings(), GeneralSettings::default());
    });
}

/// Two windows on one store: a change in one leaves alone what the other
/// kept since, and takes it over.
#[ui::test]
fn a_change_in_one_window_keeps_what_another_kept(cx: &mut TestAppContext) {
    let store = Rc::new(MemoryStore::default());
    let (shell, vcx) = open(cx, ScriptedHost::new(), store.clone());
    let elsewhere = GeneralSettings {
        instructions: "Use metric units.".into(),
        ..GeneralSettings::default()
    };
    futures::executor::block_on(store.save_settings(&elsewhere)).expect("saved");
    let here = GeneralSettings {
        share_location: true,
        ..GeneralSettings::default()
    };
    vcx.update(|_, cx| shell.update(cx, |shell, cx| shell.set_general_settings(here, cx)));
    vcx.run_until_parked();
    let both = GeneralSettings {
        share_location: true,
        ..elsewhere
    };
    let kept = futures::executor::block_on(store.settings());
    assert_eq!(kept, Ok(both.clone()));
    vcx.update(|_, cx| assert_eq!(shell.read(cx).general_settings(), both));
    // A change back to the default is a change.
    vcx.update(|_, cx| {
        let off = GeneralSettings {
            share_location: false,
            ..both
        };
        shell.update(cx, |shell, cx| shell.set_general_settings(off, cx))
    });
    vcx.run_until_parked();
    let kept = futures::executor::block_on(store.settings());
    assert_eq!(kept.map(|kept| kept.share_location), Ok(false));
}

/// A store whose saves are written at once and answered when let go.
#[derive(Default)]
struct Slow {
    store: MemoryStore,
    answers: std::cell::RefCell<Vec<futures::channel::oneshot::Sender<Result<(), HostError>>>>,
}

impl Store for Slow {
    fn texts(&self) -> Rc<dyn conversation_host::found::TextStore> {
        self.store.texts()
    }

    fn artifacts(&self) -> Rc<dyn conversation_host::ArtifactStore> {
        self.store.artifacts()
    }

    fn projects(&self) -> Rc<dyn isonomic_chat::store::projects::ProjectStore> {
        self.store.projects()
    }

    fn unsent(&self) -> Rc<dyn conversation_host::UnsentStore> {
        self.store.unsent()
    }

    fn pins(&self) -> StoreFuture<Vec<String>> {
        self.store.pins()
    }
    fn set_pinned(&self, session: &str, pinned: bool) -> StoreFuture<()> {
        self.store.set_pinned(session, pinned)
    }
    fn clear_pins(&self) -> StoreFuture<()> {
        self.store.clear_pins()
    }
    fn archived(&self) -> StoreFuture<Vec<String>> {
        self.store.archived()
    }

    fn set_archived(&self, session: &str, archived: bool) -> StoreFuture<()> {
        self.store.set_archived(session, archived)
    }

    fn settings(&self) -> StoreFuture<GeneralSettings> {
        self.store.settings()
    }
    fn save_settings(&self, settings: &GeneralSettings) -> StoreFuture<()> {
        let written = self.store.save_settings(settings);
        let (answer, answered) = futures::channel::oneshot::channel();
        self.answers.borrow_mut().push(answer);
        Box::pin(async move {
            written.await?;
            answered.await.expect("answered")
        })
    }
}

/// Changed and changed back while the first save is on its way, or after it
/// failed with its rows written: the last choice wins.
#[ui::test]
fn a_change_taken_back_before_its_save_ends_stays_back(cx: &mut TestAppContext) {
    let store = Rc::new(Slow::default());
    let (shell, vcx) = open(cx, ScriptedHost::new(), store.clone());
    let set = |vcx: &mut VisualTestContext, on: bool| {
        let settings = GeneralSettings {
            share_location: on,
            ..GeneralSettings::default()
        };
        vcx.update(|_, cx| shell.update(cx, |s, cx| s.set_general_settings(settings, cx)));
        vcx.run_until_parked();
    };
    let answer = |vcx: &mut VisualTestContext, with: Result<(), HostError>| {
        let waiting = store.answers.borrow_mut().remove(0);
        waiting.send(with).expect("the save waits");
        vcx.run_until_parked();
    };
    let shared = |vcx: &mut VisualTestContext| {
        let kept = futures::executor::block_on(store.settings()).expect("read");
        let shown = vcx.update(|_, cx| shell.read(cx).general_settings());
        (kept.share_location, shown.share_location)
    };
    set(vcx, true);
    set(vcx, false);
    answer(vcx, Ok(()));
    answer(vcx, Ok(()));
    assert_eq!(shared(vcx), (false, false));

    set(vcx, true);
    answer(vcx, Err(HostError::new("timed_out", "No answer.")));
    assert_eq!(shared(vcx), (true, true), "written, though it failed");
    set(vcx, false);
    answer(vcx, Ok(()));
    assert_eq!(shared(vcx), (false, false));
    assert!(store.answers.borrow().is_empty());
}

#[ui::test]
fn a_change_after_a_failed_read_keeps_the_rest_as_stored(cx: &mut TestAppContext) {
    let store = Rc::new(MemoryStore::default());
    futures::executor::block_on(store.save_settings(&stored())).expect("saved");
    store.refuse_reads("locked");
    let (shell, vcx) = open(cx, ScriptedHost::new(), store.clone());
    // While the store cannot be read, a change is not written over it.
    let detailed = GeneralSettings {
        default_model: Some("small".into()),
        ..GeneralSettings::default()
    };
    vcx.update(|_, cx| {
        shell.update(cx, |shell, cx| {
            shell.set_general_settings(detailed.clone(), cx)
        })
    });
    vcx.run_until_parked();
    vcx.update(|_, cx| assert!(shell.read(cx).settings_error().is_some()));
    store.accept_reads();
    assert_eq!(futures::executor::block_on(store.settings()), Ok(stored()));
    // Once it reads, only what was changed here goes over what it holds.
    let hidden = GeneralSettings {
        reasoning: ReasoningDisplay::Hidden,
        ..detailed
    };
    vcx.update(|_, cx| shell.update(cx, |shell, cx| shell.set_general_settings(hidden, cx)));
    vcx.run_until_parked();
    let merged = GeneralSettings {
        default_model: Some("small".into()),
        reasoning: ReasoningDisplay::Hidden,
        ..stored()
    };
    assert_eq!(
        futures::executor::block_on(store.settings()),
        Ok(merged.clone())
    );
    vcx.update(|_, cx| {
        let shell = shell.read(cx);
        assert_eq!(shell.settings_error(), None);
        assert_eq!(shell.general_settings(), merged);
    });
}

#[ui::test]
fn each_turn_reads_the_settings_as_they_are_now(cx: &mut TestAppContext) {
    let (shell, vcx) = open(cx, ScriptedHost::new(), Rc::new(MemoryStore::default()));
    let shared = Shared::default();
    let context = settings::turn_context(shared.clone());
    vcx.update(|_, cx| shell.update(cx, |shell, _| shell.share_settings(shared)));
    let before = context();
    assert!(!before.location, "off until the person opts in");
    let date = before.date.expect("today's date");
    assert_eq!(date.len(), "2026-12-05".len());

    vcx.update(|_, cx| shell.update(cx, |shell, cx| shell.set_general_settings(stored(), cx)));
    let after = context();
    assert!(after.location);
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
