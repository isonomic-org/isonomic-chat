// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Headless tests of how the shell's frame lines up: the panels sit
//! inside the window with their headers in them, the second pane keeps
//! its width, a Mac's 1024 window keeps the sidebar, and the toggles have
//! names and keys.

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

/// The gap between the window's edges and the panels, and between them.
const GAP: f32 = 8.;

/// The second pane's width, with nothing open in it.
const SECOND_PANE: f32 = 300.;

/// The shell on the static example chats, in a window this wide.
fn open(cx: &mut TestAppContext, width: f32) -> (WindowHandle<Root>, Entity<ChatShell>) {
    open_with(cx, width, None)
}

fn open_with(
    cx: &mut TestAppContext,
    width: f32,
    backend: Option<isonomic_chat::Backend>,
) -> (WindowHandle<Root>, Entity<ChatShell>) {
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
                let shell = cx.new(|cx| ChatShell::new(backend, window, cx));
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
fn the_panels_sit_inside_the_window_with_their_headers_in_them(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, 1440.);
    with_window(cx, window, |window, cx| {
        let panel = bounds(window, "chat_panel");
        let header = bounds(window, "chat_header");
        assert_eq!(header.size.height, px(52.));
        let conversation = bounds(window, "conversation_pane");
        // The window's top bar sits above; the gap runs round the rest.
        assert_eq!(panel.left(), px(GAP));
        assert_eq!(panel.top(), px(0.));
        assert_eq!(panel.right(), px(1440. - GAP));
        assert_eq!(panel.bottom(), px(900. - GAP));
        // The header heads the conversation's pane, edge to edge.
        assert_eq!(header.top(), conversation.top());
        assert_eq!(header.left(), conversation.left());
        assert_eq!(header.right(), conversation.right());
        shell.update(cx, |shell, cx| shell.set_second_pane_open(true, cx));
    });
    with_window(cx, window, |window, _| {
        let first = bounds(window, "chat_panel");
        let header = bounds(window, "second_pane_header");
        assert_eq!(header.size.height, px(52.));
        let second = bounds(window, "second_pane");
        assert_eq!(header.size.width, px(SECOND_PANE));
        assert_eq!(header.left(), first.right() + px(GAP));
        assert_eq!(header.right(), px(1440. - GAP));
        assert_eq!(second.top(), header.bottom());
    });
}

#[ui::test]
fn the_second_pane_keeps_its_width_and_the_conversation_takes_the_rest(cx: &mut TestAppContext) {
    for (width, sidebar) in [(1440., true), (1440., false), (1700., true)] {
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
            let first = bounds(window, "chat_panel");
            assert_eq!(second.size.width, px(SECOND_PANE), "at {width}");
            // The first panel takes everything else, with no room left over.
            assert_eq!(first.left(), px(GAP));
            assert_eq!(first.right() + px(GAP), second.left(), "at {width}");
            assert_eq!(second.right(), px(width - GAP), "at {width}");
            assert_eq!(conversation.right(), first.right());
        });
    }
}

#[ui::test]
fn a_macs_1024_window_keeps_the_sidebar_and_the_whole_column(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, 1024.);
    with_window(cx, window, |window, cx| {
        assert!(shell.read(cx).sidebar_open());
        assert!(bounds(window, "conversation_pane").size.width >= px(720.));
        // CHAT-R1-NEW-6: the composer keeps its whole 720 beside the sidebar.
        assert_eq!(
            window.within("home").find("composer").bounds().size.width,
            px(720.)
        );
    });
}

#[ui::test]
fn an_open_chat_keeps_the_whole_composer_at_1024(cx: &mut TestAppContext) {
    use conversation_host::{ScriptedHost, ScriptedReply};
    use std::rc::Rc;

    let host = ScriptedHost::new();
    host.script(ScriptedReply::text("Four"));
    let backend = isonomic_chat::Backend {
        host: Rc::new(host),
        store: Rc::new(isonomic_chat::store::MemoryStore::default()),
        install_model: None,
    };
    let (window, shell) = open_with(cx, 1024., Some(backend));
    with_window(cx, window, |window, cx| {
        shell.update(cx, |shell, cx| shell.set_draft("Two plus two?", window, cx));
        window.render_frame(cx);
        window.press("enter", cx);
    });
    cx.run_until_parked();
    with_window(cx, window, |window, cx| {
        assert!(matches!(shell.read(cx).route(), Route::Session(_)));
        assert!(shell.read(cx).sidebar_open());
        let pane = bounds(window, "conversation_pane");
        let composer = bounds(window, "composer");
        assert_eq!(composer.size.width, px(720.));
        assert_eq!(composer.left() - pane.left(), px(8.));
        assert_eq!(pane.right() - composer.right(), px(8.));
    });
}

#[ui::test]
fn the_breakpoints_fall_where_the_sidebar_column_and_pane_stop_fitting(cx: &mut TestAppContext) {
    for (width, sidebar) in [(1007., false), (1008., true)] {
        let (_, shell) = open(cx, width);
        cx.update(|cx| assert_eq!(shell.read(cx).sidebar_open(), sidebar, "at {width}"));
    }
    for (width, fits) in [(1315., false), (1316., true)] {
        let (window, shell) = open(cx, width);
        with_window(cx, window, |window, cx| {
            assert_eq!(shell.read(cx).second_pane_fits(), fits, "at {width}");
            let off = window.find("second-pane-toggle").disabled() == Some(true);
            assert_eq!(off, !fits, "at {width}");
        });
    }
}

#[ui::test]
fn a_window_too_narrow_for_the_sidebar_still_reaches_projects(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, 900.);
    with_window(cx, window, |window, cx| {
        assert!(!shell.read(cx).sidebar_open());
        window.click("sidebar-toggle", cx);
    });
    cx.run_until_parked();
    with_window(cx, window, |window, cx| {
        assert!(shell.read(cx).sidebar_open());
        window.click("chat-projects", cx);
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
        // One control closes the pane: its own header's.
        assert!(window.try_find("second-pane-toggle").is_none());
        assert_eq!(
            label("second-pane-close").as_deref(),
            Some("Close second pane")
        );
    });
}

#[ui::test]
fn the_headers_toggle_closes_and_opens_the_sidebar(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, 1440.);
    for open in [false, true] {
        with_window(cx, window, |window, cx| {
            window.click("sidebar-toggle", cx);
        });
        cx.run_until_parked();
        with_window(cx, window, |window, cx| {
            assert_eq!(shell.read(cx).sidebar_open(), open);
            assert_eq!(window.try_find("chat-search").is_some(), open);
        });
    }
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

#[ui::test]
fn home_opens_projects_below_the_composer_without_a_sidebar(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, 900.);
    with_window(cx, window, |window, cx| {
        assert!(window.try_find("chat-projects").is_none());
        let footer = bounds(window, "composer-footer");
        let project = bounds(window, "home-project");
        assert!(footer.contains(&project.center()));
        window.click("home-project", cx);
    });
    cx.update(|cx| assert_eq!(shell.read(cx).route(), &Route::Projects));
}

// The sidebar owns its descendants' paths but has no standalone test snapshot.
#[ui::test]
fn scaled_sidebar(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, 1440.);
    for rem in [16., 24., 16.] {
        cx.update(|cx| ui::component::Theme::update(cx, |theme| theme.font_size = px(rem)));
        cx.run_until_parked();
        with_window(cx, window, |window, cx| {
            assert_eq!(window.rem_size(), px(rem));
            assert!(shell.read(cx).sidebar_open());
            assert_eq!(shell.read(cx).route(), &Route::Home);
            assert!(!shell.read(cx).is_searching());
            let panel = window.find("chat_panel").bounds();
            let mut chat = window.within("chat_panel");
            let mut sidebar = chat.within("chat_sidebar");
            let session = sidebar.within("content").find("chat-row-s1").bounds();
            assert_eq!(session.left(), panel.left() + px(6.));
            assert_eq!(session.size.width, px(259.));
            let header = sidebar.within("header");
            let mut top = panel.top() + px(rem * 0.75);
            for id in ["chat-search", "chat-new", "chat-projects", "chat-artifacts"] {
                let row = header.find(id);
                assert!(row.visible(), "{id} must be visible at {rem}");
                let rect = row.bounds();
                assert_eq!(rect.left(), session.left(), "{id} left at {rem}");
                assert_eq!(rect.right(), session.right(), "{id} right at {rem}");
                assert_eq!(rect.top(), top, "{id} top at {rem}");
                assert_eq!(rect.size.height, px(30.), "{id} height at {rem}");
                top = rect.bottom();
            }
            assert_eq!(header.find("chat-new").selected(), Some(true));
        });

        // Each click starts from the previous verified route. A click on an
        // already selected row would not prove the trailing area responded.
        for (id, route, searching) in [
            ("chat-projects", Route::Projects, false),
            ("chat-new", Route::Home, false),
            ("chat-search", Route::Home, true),
        ] {
            with_window(cx, window, |window, cx| {
                assert!(!shell.read(cx).is_searching());
                window
                    .within("chat_panel")
                    .within("chat_sidebar")
                    .within("header")
                    .click_at(id, ui::point(px(250.), px(15.)), cx);
            });
            cx.run_until_parked();
            cx.update(|cx| {
                assert_eq!(shell.read(cx).route(), &route, "{id} at {rem}");
                assert_eq!(shell.read(cx).is_searching(), searching, "{id} at {rem}");
            });
        }
        with_window(cx, window, |window, cx| window.press("escape", cx));
        cx.run_until_parked();
        cx.update(|cx| assert!(!shell.read(cx).is_searching()));
    }
}
