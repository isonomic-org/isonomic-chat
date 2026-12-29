// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding words in a conversation, and going to a turn found elsewhere.

extern crate ui as gpui;

use conversation_host::{ConversationHost, ScriptedHost, ScriptedReply};
use conversation_ui::{ConversationCopy, ConversationView};
use std::rc::Rc;
use std::time::Duration;
use ui::test::TestWindowExt as _;
use ui::{
    App, AppContext as _, Bounds, Entity, Focusable as _, TestAppContext, Window, WindowBounds,
    WindowHandle, WindowOptions, base::Root, px, size,
};

struct Opened {
    host: ScriptedHost,
    window: WindowHandle<Root>,
    view: Entity<ConversationView>,
}

impl Opened {
    fn new(cx: &mut TestAppContext) -> Self {
        cx.update(ui::init);
        let host = ScriptedHost::new();
        let shared: Rc<dyn ConversationHost> = Rc::new(host.clone());
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Default::default(),
                size: size(px(900.), px(600.)),
            })),
            ..Default::default()
        };
        let copy = ConversationCopy::default();
        let (window, view) = cx.update(|cx| {
            let (window, view) = ui::open_window(options, cx, |window, cx| {
                let view = cx.new(|cx| ConversationView::new(shared, "test", copy, window, cx));
                window.focus(&view.focus_handle(cx), cx);
                view
            })
            .expect("open the test window");
            (window.downcast::<Root>().expect("a root view"), view)
        });
        Self { host, window, view }
    }

    fn act<R>(&self, cx: &mut TestAppContext, act: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let done = cx.update_window(self.window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            act(window, cx)
        });
        cx.run_until_parked();
        done.expect("the window is open")
    }

    /// Twenty turns; every fifth says "needle".
    fn fill(&self, cx: &mut TestAppContext) {
        for n in 0..20 {
            let reply = match n % 5 {
                0 => format!("Turn {n} has the N\u{e9}edle.\n\n{}", "More. ".repeat(60)),
                _ => format!("Turn {n}.\n\n{}", "Hay. ".repeat(60)),
            };
            self.host.script(ScriptedReply::text(reply));
            self.say(cx, "Go on");
        }
    }

    fn say(&self, cx: &mut TestAppContext, words: &str) {
        let words = words.to_owned();
        cx.update(|cx| self.view.update(cx, |view, cx| view.send(words, cx)));
        cx.run_until_parked();
        self.host.finish();
        cx.run_until_parked();
    }

    fn open(&self, cx: &mut TestAppContext) {
        let view = self.view.clone();
        self.act(cx, |window, cx| {
            view.update(cx, |view, cx| view.open_find(window, cx))
        });
    }

    fn press(&self, cx: &mut TestAppContext, key: &str) {
        self.act(cx, |window, cx| window.press(key, cx));
    }

    fn says(&self, cx: &mut TestAppContext) -> (Option<String>, Option<usize>) {
        self.view.read_with(cx, |view, _| {
            let status = view.find_status().map(|status| status.to_string());
            (status, view.marked_turn())
        })
    }
}

fn at(says: &str, turn: usize) -> (Option<String>, Option<usize>) {
    (Some(says.into()), Some(turn))
}

/// chat.find
#[ui::test]
fn words_are_counted_and_gone_through_by_key_and_by_button(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.fill(cx);
    h.open(cx);
    assert_eq!(h.says(cx), (None, None), "nothing typed");
    // The last turns show, so the last hit is the nearest.
    h.act(cx, |window, cx| window.input("NEEDLE", cx));
    assert_eq!(h.says(cx), at("4 of 4", 15));
    h.press(cx, "enter");
    assert_eq!(h.says(cx), at("1 of 4", 0), "round again");
    h.press(cx, "enter");
    assert_eq!(h.says(cx), at("2 of 4", 5));
    h.press(cx, "shift-enter");
    h.press(cx, "shift-enter");
    assert_eq!(h.says(cx), at("4 of 4", 15));
    h.act(cx, |window, cx| window.click("find-next", cx));
    assert_eq!(h.says(cx), at("1 of 4", 0));
    h.act(cx, |window, cx| window.click("find-previous", cx));
    assert_eq!(h.says(cx), at("4 of 4", 15));
    h.act(cx, |window, _| {
        assert!(window.try_find("find-status").is_some());
    });
}

#[ui::test]
fn closing_from_the_toolbar_returns_typing_to_the_composer(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.fill(cx);
    h.open(cx);
    h.act(cx, |window, cx| window.click("find-close", cx));
    assert!(!h.view.read_with(cx, |view, _| view.is_finding()));
    h.act(cx, |window, cx| window.input("Continue", cx));
    let draft = h.view.read_with(cx, |view, cx| view.composer_text(cx));
    assert_eq!(draft, "Continue");
}

/// chat.find-none, chat.find-close
#[ui::test]
fn nothing_found_is_said_and_escape_gives_the_composer_the_keyboard(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.fill(cx);
    h.open(cx);
    h.act(cx, |window, cx| window.input("zzz", cx));
    assert_eq!(h.says(cx), (Some("No results".into()), None));
    h.press(cx, "enter");
    assert_eq!(h.says(cx), (Some("No results".into()), None));
    h.press(cx, "escape");
    assert!(!h.view.read_with(cx, |view, _| view.is_finding()));
    h.act(cx, |window, cx| window.input("Written", cx));
    let draft = h.view.read_with(cx, |view, cx| view.composer_text(cx));
    assert_eq!(draft, "Written");
}

/// chat.find-live
#[ui::test]
fn a_reply_that_comes_while_the_bar_is_open_is_counted(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.host.script(ScriptedReply::text("One needle."));
    h.say(cx, "Go on");
    h.open(cx);
    h.act(cx, |window, cx| window.input("needle", cx));
    assert_eq!(h.says(cx), at("1 of 1", 0));
    h.host.script(ScriptedReply::text("Another needle."));
    h.say(cx, "Go on");
    assert_eq!(h.says(cx), at("1 of 2", 0));
}

/// chat.go-to-turn
#[ui::test]
fn a_turn_found_elsewhere_is_shown_and_marked_for_a_moment(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.fill(cx);
    let turn = h
        .view
        .read_with(cx, |view, _| view.thread().turns()[5].ids[0].0.clone());
    let session = h.view.read_with(cx, |view, _| view.session()).expect("one");
    let shows = |cx: &mut TestAppContext, h: &Opened| {
        h.view.read_with(cx, |view, cx| view.first_turn_shown(cx))
    };
    // Opened anew, it is not here yet when it is asked for.
    h.act(cx, |_, cx| {
        h.view.update(cx, |view, cx| {
            view.load_now(session, cx);
            view.go_to_turn(&turn, cx);
        })
    });
    h.act(cx, |_, _| ());
    assert_eq!((h.says(cx).1, shows(cx, &h)), (Some(5), 5));
    cx.executor().advance_clock(Duration::from_secs(4));
    cx.run_until_parked();
    assert_eq!((h.says(cx).1, shows(cx, &h)), (None, 5));

    // It is the one marked, also while the bar is open on another.
    h.open(cx);
    h.act(cx, |window, cx| window.input("needle", cx));
    h.press(cx, "enter");
    let hit = h.says(cx).1;
    let other = h
        .view
        .read_with(cx, |view, _| view.thread().turns()[7].ids[0].0.clone());
    h.act(cx, |_, cx| {
        h.view.update(cx, |view, cx| view.go_to_turn(&other, cx))
    });
    assert_eq!(h.says(cx).1, Some(7));
    h.press(cx, "enter");
    assert_ne!(h.says(cx).1, Some(7), "the next one, from {hit:?}");
}
