// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Headless tests of how the shell's frame lines up: the two panes share
//! the width, the bar's columns sit over the panels, the rail takes over
//! the sidebar's first rows when it closes, and the toggles have names
//! and keys.

extern crate ui as gpui;

use isonomic_chat::{ChatShell, Route};
use ui::test::TestWindowExt as _;
use ui::{
    AppContext as _, Bounds, Entity, Focusable as _, Pixels, TestAppContext, Window, WindowBounds,
    WindowHandle, WindowOptions, base::Root, px, size,
};

#[cfg(target_os = "macos")]
const SECOND_PANE_KEY: &str = "cmd-\\";
#[cfg(not(target_os = "macos"))]
const SECOND_PANE_KEY: &str = "ctrl-\\";

/// A panel's border, between its edge and what it holds.
const BORDER: f32 = 1.;

/// The shell on the static example chats, in a window this wide.
fn open(cx: &mut TestAppContext, width: f32) -> (WindowHandle<Root>, Entity<ChatShell>) {
    cx.update(|cx| {
        ui::init(cx);
        isonomic_chat::init(cx);
    });
    cx.update(|cx| {
        let (window, shell) = ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Default::default(),
                    size: size(px(width), px(900.)),
                })),
                ..Default::default()
            },
            cx,
            |window, cx| {
                let shell = cx.new(|cx| ChatShell::new(None, window, cx));
                let focus = shell.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
                shell
            },
        )
        .expect("open the test window");
        (window.downcast::<Root>().expect("a root view"), shell)
    })
}

fn with_window<R>(
    cx: &mut TestAppContext,
    window: WindowHandle<Root>,
    f: impl FnOnce(&mut Window, &mut ui::App) -> R,
) -> R {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        f(window, cx)
    })
    .expect("the window is open")
}

fn bounds(window: &Window, id: &'static str) -> Bounds<Pixels> {
    window.find(id).bounds()
}

#[ui::test]
fn the_second_pane_is_as_wide_as_the_conversation(cx: &mut TestAppContext) {
    for (width, sidebar) in [(1440., true), (1440., false), (1280., true), (1700., true)] {
        let (window, shell) = open(cx, width);
        with_window(cx, window, |_, cx| {
            shell.update(cx, |shell, cx| {
                shell.set_sidebar_open(sidebar, cx);
                shell.set_second_pane_open(true, cx);
            });
        });
        with_window(cx, window, |window, _| {
            let conversation = bounds(window, "conversation_pane");
            let second = bounds(window, "second_pane");
            assert_eq!(
                conversation.size.width, second.size.width,
                "at {width}, sidebar open: {sidebar}"
            );
            assert_eq!(conversation.size.height, second.size.height);
            assert!(conversation.right() < second.left());
        });
    }
}

#[ui::test]
fn the_bars_columns_sit_over_the_panels(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, 1440.);
    with_window(cx, window, |_, cx| {
        shell.update(cx, |shell, cx| shell.set_second_pane_open(true, cx));
    });
    with_window(cx, window, |window, _| {
        let bar = bounds(window, "chat_title_bar");
        let title = bounds(window, "chat_header");
        let tab = bounds(window, "second_pane_header");
        let conversation = bounds(window, "conversation_pane");
        let second = bounds(window, "second_pane");
        // Each column starts at its panel's edge, a border before the
        // content, and the bar ends where the panels do.
        assert_eq!(title.left() + px(BORDER), conversation.left());
        assert_eq!(tab.left() + px(BORDER), second.left());
        assert_eq!(tab.right(), second.right() + px(BORDER));
        assert_eq!(bar.bottom(), title.bottom());
        assert!(bar.bottom() <= conversation.top());
    });

    // One pane: the title's column runs to the panel's right edge.
    with_window(cx, window, |_, cx| {
        shell.update(cx, |shell, cx| shell.set_second_pane_open(false, cx));
    });
    with_window(cx, window, |window, _| {
        let title = bounds(window, "chat_header");
        let conversation = bounds(window, "conversation_pane");
        assert_eq!(title.left() + px(BORDER), conversation.left());
        assert_eq!(title.right(), conversation.right() + px(BORDER));
    });
}

#[ui::test]
fn the_rail_carries_new_chat_search_and_projects_while_the_sidebar_is_closed(
    cx: &mut TestAppContext,
) {
    const MOVED: [&str; 3] = ["rail-new-chat", "rail-search", "rail-projects"];
    let (window, shell) = open(cx, 1440.);
    with_window(cx, window, |window, cx| {
        for id in MOVED {
            assert!(window.try_find(id).is_none(), "{id} is the sidebar's");
        }
        shell.update(cx, |shell, cx| shell.set_sidebar_open(false, cx));
    });
    with_window(cx, window, |window, cx| {
        let names = ["New chat", "Search", "Projects"];
        for (id, name) in MOVED.into_iter().zip(names) {
            assert_eq!(window.find(id).label(), Some(name));
        }
        // In a column under the header's box, above Settings.
        let tops = ["rail-app", MOVED[0], MOVED[1], MOVED[2], "rail-settings"]
            .map(|id| bounds(window, id).top());
        assert!(tops.is_sorted(), "{tops:?}");
        window.click("rail-projects", cx);
    });
    cx.run_until_parked();
    with_window(cx, window, |window, cx| {
        assert_eq!(shell.read(cx).route(), &Route::Projects);
        window.click("rail-search", cx);
    });
    cx.run_until_parked();
    with_window(cx, window, |window, cx| {
        assert!(shell.read(cx).is_searching());
        window.press("escape", cx);
    });
    cx.run_until_parked();
    with_window(cx, window, |window, cx| {
        window.click("rail-new-chat", cx);
    });
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(shell.read(cx).route(), &Route::Home));
}

#[ui::test]
fn a_window_too_narrow_for_the_sidebar_still_reaches_projects(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, 900.);
    with_window(cx, window, |window, cx| {
        assert!(!shell.read(cx).sidebar_open());
        window.click("rail-projects", cx);
    });
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(shell.read(cx).route(), &Route::Projects));
}

#[ui::test]
fn the_toggles_are_named_by_what_they_will_do(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, 1440.);
    with_window(cx, window, |window, cx| {
        let label = |id: &'static str| window.find(id).label().map(str::to_owned);
        assert_eq!(label("sidebar-toggle").as_deref(), Some("Collapse sidebar"));
        assert_eq!(
            label("second-pane-toggle").as_deref(),
            Some("Open second pane")
        );
        shell.update(cx, |shell, cx| {
            shell.set_sidebar_open(false, cx);
            shell.set_second_pane_open(true, cx);
        });
    });
    with_window(cx, window, |window, _| {
        let label = |id: &'static str| window.find(id).label().map(str::to_owned);
        assert_eq!(label("sidebar-toggle").as_deref(), Some("Expand sidebar"));
        assert_eq!(
            label("second-pane-toggle").as_deref(),
            Some("Close second pane")
        );
    });
}

#[ui::test]
fn its_key_opens_and_closes_the_second_pane(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, 1440.);
    for open in [true, false] {
        with_window(cx, window, |window, cx| {
            window.press(SECOND_PANE_KEY, cx);
        });
        cx.run_until_parked();
        cx.update(|cx| assert_eq!(shell.read(cx).second_pane_open(), open));
    }
    // Too narrow for two panes: the key opens nothing.
    cx.simulate_window_resize(window.into(), size(px(1100.), px(900.)));
    with_window(cx, window, |window, cx| {
        window.press(SECOND_PANE_KEY, cx);
    });
    cx.run_until_parked();
    cx.update(|cx| assert!(!shell.read(cx).second_pane_open()));
}
