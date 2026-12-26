// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Links that open a place in Chat: a chat, a project, a new chat with
//! words in it. They open and never send.

extern crate ui as gpui;

use conversation_host::{ConversationHost, HostError, NewSession, ScriptedHost, ScriptedReply};
use isonomic_chat::store::MemoryStore;
use isonomic_chat::{ChatShell, Place, Route, copy};
use std::rc::Rc;
use ui::component::WindowExt as _;
use ui::test::TestWindowExt as _;
use ui::{
    AppContext as _, Bounds, Context, Entity, Focusable as _, SharedString, TestAppContext, Window,
    WindowBounds, WindowHandle, WindowOptions, base::Root, px, size,
};

struct Opened {
    host: ScriptedHost,
    window: WindowHandle<Root>,
    shell: Entity<ChatShell>,
}

impl Opened {
    fn new(cx: &mut TestAppContext, host: &ScriptedHost) -> Self {
        cx.update(|cx| {
            ui::init(cx);
            isonomic_chat::init(cx);
        });
        Self::on(cx, host, &Rc::default())
    }

    /// Chat in a window of its own, on what another may have kept.
    fn on(cx: &mut TestAppContext, host: &ScriptedHost, store: &Rc<MemoryStore>) -> Self {
        let shared: Rc<dyn ConversationHost> = Rc::new(host.clone());
        let backend = isonomic_chat::Backend {
            host: shared,
            store: store.clone(),
            install_model: None,
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Default::default(),
                size: size(px(1_280.), px(900.)),
            })),
            ..Default::default()
        };
        let (window, shell) = cx.update(|cx| {
            let (window, shell) = ui::open_window(options, cx, |window, cx| {
                cx.new(|cx| ChatShell::new(Some(backend), window, cx))
            })
            .expect("open the test window");
            (window.downcast::<Root>().expect("a root view"), shell)
        });
        let opened = Self {
            host: host.clone(),
            window,
            shell,
        };
        opened.act(cx, |_, window, _| window.activate_window());
        opened
    }

    fn act<R>(
        &self,
        cx: &mut TestAppContext,
        act: impl FnOnce(&mut ChatShell, &mut Window, &mut Context<ChatShell>) -> R,
    ) -> R {
        let shell = self.shell.clone();
        let done = cx.update_window(self.window.into(), |_, window, cx| {
            shell.update(cx, |shell, cx| act(shell, window, cx))
        });
        self.settle(cx);
        done.expect("the window is open")
    }

    /// Let everything asked for end, and draw.
    fn settle(&self, cx: &mut TestAppContext) {
        for _ in 0..4 {
            cx.run_until_parked();
            self.host.finish();
            cx.update_window(self.window.into(), |_, window, cx| window.render_frame(cx))
                .expect("the window is open");
        }
    }

    fn open(&self, cx: &mut TestAppContext, link: &str) -> bool {
        self.act(cx, |shell, window, cx| shell.open_place(link, window, cx))
    }

    fn route(&self, cx: &mut TestAppContext) -> Route {
        self.shell.read_with(cx, |shell, _| shell.route().clone())
    }

    fn draft(&self, cx: &mut TestAppContext) -> SharedString {
        self.shell.read_with(cx, |shell, cx| shell.draft(cx))
    }

    /// How many notices are on screen.
    fn said(&self, cx: &mut TestAppContext) -> usize {
        cx.update_window(self.window.into(), |_, window, cx| {
            window.notifications(cx).len()
        })
        .expect("the window is open")
    }
}

/// A chat made outside this window, and its link.
fn made(host: &ScriptedHost, title: &str) -> (Route, String) {
    let new = NewSession {
        preset: "chat".into(),
        title: Some(title.into()),
        ..Default::default()
    };
    let id = futures::executor::block_on(host.create(new)).expect("a chat");
    let link = format!("isonomic://chat/s/{}", id.as_str());
    (Route::Session(id.0.into()), link)
}

#[test]
fn a_link_names_a_place_or_nothing() {
    let of = |rest: &str| Place::of(&format!("isonomic://chat/{rest}"));
    assert_eq!(of("s/ses_1"), Some(Place::Chat("ses_1".into())));
    assert_eq!(of("s/ses_1/#t4"), Some(Place::Chat("ses_1".into())));
    assert_eq!(of("p/0a1b"), Some(Place::Project("0a1b".into())));
    assert_eq!(of("new"), Some(Place::New(String::new())));
    let text = "Is 1+1=2 & why?\nשלום".to_owned();
    let link = "new?from=box&text=Is%201%2B1%3D2+%26+why%3F%0A%D7%A9%D7%9C%D7%95%D7%9D";
    assert_eq!(of(link), Some(Place::New(text)));
    for none in ["", "s", "s/", "s/a/b", "s/a b", "x/1", "news", "../s/1"] {
        assert_eq!(of(none), None, "{none:?}");
    }
    assert_eq!(Place::of("isonomic://docs/s/ses_1"), None);
}

/// chat.links
#[ui::test]
fn a_link_opens_a_chat_made_before_or_after_the_list_was_read(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let (first, link) = made(&host, "First");
    let chat = Opened::new(cx, &host);
    assert!(chat.open(cx, &link));
    assert_eq!(chat.route(cx), first);
    let (second, link) = made(&host, "Second");
    assert!(chat.open(cx, &link));
    assert_eq!(chat.route(cx), second);
    assert_eq!(chat.said(cx), 0);
}

/// chat.links: handed over as Chat starts, while the engine is not up yet.
#[ui::test]
fn a_link_waits_for_the_list(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let (there, link) = made(&host, "First");
    host.refuse_list(HostError::new("disconnected", "Not connected."));
    let chat = Opened::new(cx, &host);
    host.refuse_list(HostError::new("disconnected", "Not connected."));
    assert!(chat.open(cx, &link));
    assert_eq!((chat.route(cx), chat.said(cx)), (Route::Home, 0));
    for _ in 0..8 {
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(5));
        chat.settle(cx);
    }
    assert_eq!((chat.route(cx), chat.said(cx)), (there, 0));
}

/// chat.links
#[ui::test]
fn a_link_to_what_is_gone_says_so(cx: &mut TestAppContext) {
    let chat = Opened::new(cx, &ScriptedHost::new());
    assert!(chat.open(cx, "isonomic://chat/s/ses_gone"));
    assert_eq!((chat.route(cx), chat.said(cx)), (Route::Home, 1));
    assert!(chat.open(cx, "isonomic://chat/p/0a1b"));
    assert_eq!((chat.route(cx), chat.said(cx)), (Route::Home, 2));
    assert!(!chat.open(cx, "isonomic://chat/elsewhere"));
    assert_eq!(copy::CHAT_GONE, "This chat isn't here any more.");
}

#[ui::test]
fn a_person_who_went_elsewhere_is_left_there(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let chat = Opened::new(cx, &host);
    let (_, link) = made(&host, "First");
    chat.act(cx, |shell, window, cx| {
        shell.open_place(&link, window, cx);
        shell.open_projects(cx);
    });
    assert_eq!((chat.route(cx), chat.said(cx)), (Route::Projects, 0));
}

/// A chat made after the answer on its way was written, that answer and
/// the later ones held.
fn held(cx: &mut TestAppContext) -> (ScriptedHost, Opened, (Route, String)) {
    let host = ScriptedHost::new();
    let chat = Opened::new(cx, &host);
    host.hold_lists();
    chat.act(cx, |shell, _, cx| shell.reload(cx));
    let made = made(&host, "First");
    (host, chat, made)
}

fn release(cx: &mut TestAppContext, host: &ScriptedHost, chat: &Opened) {
    host.release_lists();
    chat.settle(cx);
}

/// chat.links
#[ui::test]
fn an_answer_older_than_the_chat_does_not_call_it_gone(cx: &mut TestAppContext) {
    let (host, chat, (there, link)) = held(cx);
    assert!(chat.open(cx, &link));
    assert_eq!(chat.route(cx), Route::Home);
    release(cx, &host, &chat);
    assert_eq!((chat.route(cx), chat.said(cx)), (there, 0));
}

/// chat.links
#[ui::test]
fn the_newer_of_two_links_wins(cx: &mut TestAppContext) {
    let (host, chat, (_, first)) = held(cx);
    let (there, second) = made(&host, "Second");
    assert!(chat.open(cx, &first));
    assert!(chat.open(cx, &second));
    release(cx, &host, &chat);
    assert_eq!((chat.route(cx), chat.said(cx)), (there, 0));
}

/// chat.links
#[ui::test]
fn a_late_answer_takes_nobody_from_their_words(cx: &mut TestAppContext) {
    let (host, chat, (_, link)) = held(cx);
    assert!(chat.open(cx, &link));
    chat.act(cx, |shell, window, cx| {
        shell.set_draft("half a ", window, cx)
    });
    release(cx, &host, &chat);
    assert_eq!((chat.route(cx), chat.said(cx)), (Route::Home, 0));
    assert_eq!(chat.draft(cx), "half a ");
}

type Open = fn(&mut ChatShell, &mut Window, &mut Context<ChatShell>);

/// What can lie over the screen, or be typed in beside the composer.
const FIELDS: [Open; 3] = [
    |shell, window, cx| shell.ask_new_project(window, cx),
    |shell, window, cx| shell.open_search(window, cx),
    |shell, window, cx| shell.begin_rename(window, cx),
];

/// chat.links: nor from a dialog, the search, or a chat's new name.
#[ui::test]
fn a_late_answer_leaves_every_other_field_alone(cx: &mut TestAppContext) {
    for (at, open) in FIELDS.into_iter().enumerate() {
        for words in ["", "abc"] {
            let host = ScriptedHost::new();
            let (here, old) = made(&host, "Old");
            let chat = Opened::new(cx, &host);
            assert!(chat.open(cx, &old));
            host.hold_lists();
            let (_, link) = made(&host, "First");
            assert!(chat.open(cx, &link));
            chat.act(cx, open);
            cx.simulate_input(chat.window.into(), words);
            release(cx, &host, &chat);
            assert_eq!((chat.route(cx), chat.said(cx)), (here, 0), "{at}");
        }
    }
}

/// chat.links-new: the Enter meant for a dialog, the search or a message
/// begun elsewhere sends no link's words, and no draft of the person's.
#[ui::test]
fn an_enter_on_its_way_sends_nothing(cx: &mut TestAppContext) {
    let begun: Open = |shell, window, cx| {
        shell.new_chat(window, cx);
        shell.set_draft("Mine", window, cx);
    };
    let delete: Open = |shell, window, cx| {
        let id = shell.sessions()[0].id.clone();
        shell.confirm_delete(&id, window, cx);
    };
    for (at, open) in FIELDS.into_iter().chain([begun, delete]).enumerate() {
        for (link, words) in [("new?text=Plan", "Plan"), ("s/ses_gone", "")] {
            let host = ScriptedHost::new();
            let (_, old) = made(&host, "Old");
            let chat = Opened::new(cx, &host);
            assert!(chat.open(cx, &old));
            chat.act(cx, open);
            cx.simulate_input(chat.window.into(), "My proj");
            assert!(chat.open(cx, &format!("isonomic://chat/{link}")));
            for _ in 0..2 {
                cx.update_window(chat.window.into(), |_, window, cx| {
                    assert!(!window.has_active_dialog(cx), "{at}");
                    window.press("enter", cx);
                })
                .expect("the window is open");
                // The kit may give the keyboard back some time after.
                cx.executor()
                    .advance_clock(std::time::Duration::from_secs(1));
                chat.settle(cx);
            }
            assert_eq!(host.created().len(), 1, "{at} {link}");
            assert_eq!(chat.shell.read_with(cx, |s, _| s.sessions().len()), 1);
            assert!(chat.draft(cx).contains(words), "{at}");
            assert!(!(chat.shell).read_with(cx, |shell, _| shell.is_searching()));
        }
    }
}

/// chat.links: nor a project's own draft, nor after a second link, nor
/// once a late answer comes.
#[ui::test]
fn an_enter_on_its_way_sends_nothing_after_any_link(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let chat = Opened::new(cx, &host);
    let enter = |cx: &mut TestAppContext| {
        cx.update_window(chat.window.into(), |_, window, cx| {
            window.press("enter", cx)
        })
        .expect("the window is open");
        chat.settle(cx);
        assert!(host.created().iter().all(|new| new.title.is_some()));
        assert!(host.created().len() <= 1, "{:?}", host.created());
    };
    chat.act(cx, |shell, _, cx| shell.make_project("One", "", cx));
    let there = chat.route(cx);
    let Route::Project(id) = &there else {
        panic!("not on its page: {there:?}");
    };
    // Its own composer has the keyboard as its page opens.
    cx.simulate_input(chat.window.into(), "Mine");
    chat.act(cx, |shell, window, cx| shell.new_chat(window, cx));

    let begin = |cx: &mut TestAppContext| {
        chat.act(cx, FIELDS[0]);
        cx.simulate_input(chat.window.into(), "My proj");
    };
    begin(cx);
    assert!(chat.open(cx, &format!("isonomic://chat/p/{id}")));
    assert_eq!(chat.route(cx), there);
    enter(cx);
    assert_eq!(chat.route(cx), there, "nothing was sent");

    begin(cx);
    assert!(chat.open(cx, "isonomic://chat/new?text=Plan"));
    assert!(chat.open(cx, "isonomic://chat/new?text=Trip"));
    enter(cx);
    assert_eq!(chat.draft(cx), "Plan\nTrip");

    begin(cx);
    host.hold_lists();
    let (late, link) = made(&host, "First");
    assert!(chat.open(cx, &link));
    release(cx, &host, &chat);
    assert_eq!(chat.route(cx), late);
    cx.simulate_input(chat.window.into(), "zz");
    let Route::Session(id) = &late else {
        panic!("not a chat: {late:?}");
    };
    let typed = chat.shell.read_with(cx, |shell, cx| {
        let thread = shell.thread(id).expect("a chat");
        thread.read(cx).composer_text(cx)
    });
    assert_eq!(typed, "", "no field took the keyboard");
}

/// chat.links-new: once the person took the keyboard back, the next link
/// finds nobody busy, wherever the keyboard is by then.
#[ui::test]
fn the_keyboard_rests_only_until_it_is_taken(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let chat = Opened::new(cx, &host);
    chat.act(cx, FIELDS[0]);
    cx.simulate_input(chat.window.into(), "My proj");
    assert!(chat.open(cx, "isonomic://chat/new"));
    chat.act(cx, |shell, window, cx| shell.set_draft("a", window, cx));
    chat.act(cx, |shell, window, cx| shell.set_draft("", window, cx));
    // A screen without a composer: the keyboard is on Chat's frame.
    chat.act(cx, |shell, _, cx| shell.open_settings(cx));
    chat.act(cx, |shell, window, cx| {
        window.focus(&shell.focus_handle(cx), cx)
    });
    assert!(chat.open(cx, "isonomic://chat/new?text=Plan"));
    cx.simulate_input(chat.window.into(), "ZZ");
    assert!(chat.draft(cx).contains("ZZ"), "{}", chat.draft(cx));
}

/// chat.links-new: with nothing begun, the person can type at once.
#[ui::test]
fn a_link_leaves_the_composer_ready(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let (_, old) = made(&host, "Old");
    let chat = Opened::new(cx, &host);
    assert!(chat.open(cx, &old));
    assert!(chat.open(cx, "isonomic://chat/new?text=Plan"));
    cx.simulate_input(chat.window.into(), " it");
    // Wherever the caret is: the kit puts it before a text it is given.
    let draft = chat.draft(cx);
    assert!(draft.contains(" it") && draft.contains("Plan"), "{draft}");
}

/// chat.links
#[ui::test]
fn a_list_refused_for_good_ends_the_wait(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let chat = Opened::new(cx, &host);
    let (_, link) = made(&host, "First");
    host.refuse_list(HostError::new("capability_denied", "Not allowed."));
    assert!(chat.open(cx, &link));
    chat.act(cx, |shell, _, cx| shell.reload(cx));
    assert_eq!((chat.route(cx), chat.said(cx)), (Route::Home, 0));
}

/// chat.links: opened before the host has named the chat on screen.
#[ui::test]
fn a_link_opens_from_a_chat_with_no_name_yet(cx: &mut TestAppContext) {
    let (host, chat, (there, link)) = held(cx);
    // A reply, so that no refusal renames the chat while the list is held.
    host.script(ScriptedReply::text("Hi."));
    chat.act(cx, |shell, window, cx| shell.set_draft("Hello", window, cx));
    cx.update_window(chat.window.into(), |_, window, cx| {
        window.press("enter", cx);
    })
    .expect("the window is open");
    let here = chat.route(cx);
    cx.update_window(chat.window.into(), |_, window, cx| {
        let shell = &chat.shell;
        assert!(shell.update(cx, |shell, cx| shell.open_place(&link, window, cx)));
    })
    .expect("the window is open");
    chat.settle(cx);
    assert!(matches!(here, Route::Session(_)));
    assert_ne!(chat.route(cx), here, "the host named it");
    assert_ne!(chat.route(cx), there);
    release(cx, &host, &chat);
    assert_eq!((chat.route(cx), chat.said(cx)), (there, 0));
}

/// chat.links
#[ui::test]
fn a_link_opens_a_project(cx: &mut TestAppContext) {
    let chat = Opened::new(cx, &ScriptedHost::new());
    chat.act(cx, |shell, _, cx| shell.make_project("One", "", cx));
    let there = chat.route(cx);
    let Route::Project(id) = &there else {
        panic!("not on its page: {there:?}");
    };
    let link = format!("isonomic://chat/p/{id}");
    chat.act(cx, |shell, window, cx| shell.new_chat(window, cx));
    assert!(chat.open(cx, &link));
    assert_eq!(chat.route(cx), there);
}

/// chat.links-new
#[ui::test]
fn a_new_chat_link_fills_the_composer_and_sends_nothing(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let chat = Opened::new(cx, &host);
    chat.act(cx, |shell, _, cx| shell.open_projects(cx));
    assert!(chat.open(cx, "isonomic://chat/new?text=Plan+a+trip%0A"));
    assert_eq!(chat.route(cx), Route::Home);
    assert_eq!(chat.draft(cx), "Plan a trip");
    // What is there already is not lost, and no text leaves it alone.
    assert!(chat.open(cx, "isonomic://chat/new?text=to+Lisbon"));
    assert!(chat.open(cx, "isonomic://chat/new"));
    assert_eq!(chat.draft(cx), "Plan a trip\nto Lisbon");
    assert!(host.created().is_empty());
}
