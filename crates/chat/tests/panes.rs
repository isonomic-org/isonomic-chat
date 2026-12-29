// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Headless tests of the shell's frame: the sidebar and the conversation
//! with its header in the first panel, and the second pane.

extern crate ui as gpui;

use isonomic_chat::{ChatShell, Route, ToggleSecondPane};
use ui::test::TestWindowExt as _;
use ui::{
    AppContext as _, Bounds, Entity, Focusable as _, TestAppContext, Window, WindowBounds,
    WindowHandle, WindowOptions, base::Root, px, size,
};

/// The shell on the static example chats, in a window this wide.
fn open(cx: &mut TestAppContext, width: f32) -> (WindowHandle<Root>, Entity<ChatShell>) {
    open_with(cx, width, |_, _| {})
}

/// The same, with `setup` run on the shell before its first frame.
fn open_with(
    cx: &mut TestAppContext,
    width: f32,
    setup: impl FnOnce(&mut ChatShell, &mut ui::Context<ChatShell>),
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
                let shell = cx.new(|cx| ChatShell::new(None, window, cx));
                shell.update(cx, setup);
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

#[ui::test]
fn the_frame_is_one_panel_with_its_header_until_the_second_pane_opens(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, 1440.);
    with_window(cx, window, |window, cx| {
        for id in [
            "chat_header",
            // The sidebar, by its search row.
            "chat-search",
            "conversation_pane",
        ] {
            assert!(window.try_find(id).is_some(), "{id} is drawn");
        }
        let new_chat = window.find("chat-new").bounds();
        let projects = window.find("chat-projects").bounds();
        assert_eq!(new_chat.size.height, px(30.));
        assert_eq!(projects.top(), new_chat.bottom());
        // The window draws its rail and top bar; Chat draws neither.
        assert!(window.try_find("chat_rail").is_none());
        assert!(window.try_find("chat_title_bar").is_none());
        assert!(!shell.read(cx).second_pane_open());
        assert!(window.try_find("second_pane").is_none());
    });
}

#[ui::test]
fn the_headers_toggle_opens_the_second_pane_and_its_close_button_closes_it(
    cx: &mut TestAppContext,
) {
    let (window, shell) = open(cx, 1440.);
    with_window(cx, window, |window, cx| {
        window.click("second-pane-toggle", cx);
    });
    cx.run_until_parked();
    with_window(cx, window, |window, cx| {
        assert!(shell.read(cx).second_pane_open());
        assert!(window.try_find("second_pane").is_some());
        // The conversation keeps its pane beside it.
        assert!(window.try_find("conversation_pane").is_some());
        window.click("second-pane-close", cx);
    });
    cx.run_until_parked();
    with_window(cx, window, |window, cx| {
        assert!(!shell.read(cx).second_pane_open());
        assert!(window.try_find("second_pane").is_none());
        window.dispatch_action(Box::new(ToggleSecondPane), cx);
    });
    cx.run_until_parked();
    cx.update(|cx| assert!(shell.read(cx).second_pane_open()));
}

#[ui::test]
fn the_second_pane_closes_when_two_panes_stop_fitting(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, 1440.);
    with_window(cx, window, |_, cx| {
        shell.update(cx, |shell, cx| shell.set_second_pane_open(true, cx));
    });
    cx.simulate_window_resize(window.into(), size(px(1100.), px(900.)));
    with_window(cx, window, |_, cx| {
        assert!(!shell.read(cx).second_pane_open());
        // The sidebar still fits.
        assert!(shell.read(cx).sidebar_open());
    });
    cx.simulate_window_resize(window.into(), size(px(1440.), px(900.)));
    with_window(cx, window, |window, cx| {
        // It stays closed until asked for, and opens on request.
        assert!(!shell.read(cx).second_pane_open());
        window.click("second-pane-toggle", cx);
    });
    cx.run_until_parked();
    cx.update(|cx| assert!(shell.read(cx).second_pane_open()));
}

#[ui::test]
fn the_toggle_opens_no_second_pane_in_a_window_too_narrow_for_two(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, 1100.);
    with_window(cx, window, |window, cx| {
        assert!(!shell.read(cx).second_pane_fits());
        let toggle = window.find("second-pane-toggle");
        assert_eq!(toggle.disabled(), Some(true), "the toggle is off");
        // Neither the click, the key's action nor a direct ask opens it.
        window.click("second-pane-toggle", cx);
        window.dispatch_action(Box::new(ToggleSecondPane), cx);
    });
    cx.run_until_parked();
    with_window(cx, window, |window, cx| {
        assert!(!shell.read(cx).second_pane_open());
        shell.update(cx, |shell, cx| shell.set_second_pane_open(true, cx));
        assert!(!shell.read(cx).second_pane_open());
        window.render_frame(cx);
        assert!(window.try_find("second_pane").is_none());
    });
    // Wide enough again: the toggle works.
    cx.simulate_window_resize(window.into(), size(px(1440.), px(900.)));
    with_window(cx, window, |window, cx| {
        assert!(shell.read(cx).second_pane_fits());
        assert_ne!(window.find("second-pane-toggle").disabled(), Some(true));
        window.click("second-pane-toggle", cx);
    });
    cx.run_until_parked();
    cx.update(|cx| assert!(shell.read(cx).second_pane_open()));
}

#[ui::test]
fn a_second_pane_asked_for_before_the_first_frame_opens_only_where_it_fits(
    cx: &mut TestAppContext,
) {
    for (width, fits) in [(1100., false), (1440., true)] {
        let (window, shell) = open_with(cx, width, |shell, cx| {
            // No frame yet, so no width: the ask is kept for the frame.
            assert!(shell.second_pane_fits());
            shell.set_second_pane_open(true, cx);
            assert!(shell.second_pane_open());
        });
        with_window(cx, window, |window, cx| {
            assert_eq!(shell.read(cx).second_pane_open(), fits, "at {width}");
            assert_eq!(window.try_find("second_pane").is_some(), fits);
        });
    }
}

#[ui::test]
fn a_closed_sidebar_opens_from_the_header_and_settings_is_at_its_foot(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, 1440.);
    with_window(cx, window, |_, cx| {
        shell.update(cx, |shell, cx| shell.set_sidebar_open(false, cx));
    });
    with_window(cx, window, |window, cx| {
        assert!(window.try_find("chat-search").is_none());
        window.click("sidebar-toggle", cx);
    });
    cx.run_until_parked();
    with_window(cx, window, |window, cx| {
        assert!(shell.read(cx).sidebar_open());
        window.click("chat-settings", cx);
    });
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(shell.read(cx).route(), &Route::Settings));
}

#[ui::test]
fn the_sidebar_searches_and_opens_projects(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, 1440.);
    with_window(cx, window, |window, cx| {
        window.click("chat-search", cx);
    });
    cx.run_until_parked();
    with_window(cx, window, |window, cx| {
        assert!(shell.read(cx).is_searching());
        window.press("escape", cx);
    });
    cx.run_until_parked();
    with_window(cx, window, |window, cx| {
        assert!(!shell.read(cx).is_searching());
        window.click("chat-projects", cx);
    });
    cx.run_until_parked();
    with_window(cx, window, |window, cx| {
        assert_eq!(shell.read(cx).route(), &Route::Projects);
        // The screen's name heads the conversation's pane.
        assert_eq!(window.find("title").label(), Some("Projects"));
    });
}

#[ui::test]
fn an_open_chat_has_its_title_and_menu_in_the_header(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, 1440.);
    with_window(cx, window, |window, cx| {
        assert!(window.try_find("chat-title").is_none(), "home has no title");
        assert!(window.try_find("chat-title-menu").is_none());
        shell.update(cx, |shell, cx| shell.open_session("s2".into(), window, cx));
    });
    with_window(cx, window, |window, cx| {
        assert!(window.try_find("chat-title").is_some());
        assert!(window.try_find("chat-title-menu").is_some());
        shell.update(cx, |shell, cx| shell.begin_rename(window, cx));
    });
    with_window(cx, window, |window, _| {
        assert!(window.try_find("chat-title-rename").is_some());
        assert!(window.try_find("chat-title-menu").is_none());
    });
}

/// Opens the title's menu on chat `s2` and clicks the item with this id.
fn pick(cx: &mut TestAppContext, window: WindowHandle<Root>, item: &'static str) {
    with_window(cx, window, |window, cx| {
        window.click("chat-title-menu", cx);
    });
    cx.run_until_parked();
    with_window(cx, window, |window, cx| {
        for id in [
            "chat-title-menu-pin",
            "chat-title-menu-rename",
            "chat-title-menu-delete",
        ] {
            assert!(window.try_find(id).is_some(), "{id} is in the menu");
        }
        window.click(item, cx);
    });
    cx.run_until_parked();
}

#[ui::test]
fn the_titles_menu_pins_renames_and_asks_before_deleting(cx: &mut TestAppContext) {
    let (window, shell) = open(cx, 1440.);
    let id = ui::SharedString::from("s2");
    let pinned = |cx: &mut TestAppContext| {
        shell.read_with(cx, |shell, _| {
            let chat = shell.sessions().iter().find(|chat| chat.id == "s2");
            chat.expect("the chat is listed").pinned
        })
    };
    with_window(cx, window, |window, cx| {
        shell.update(cx, |shell, cx| shell.open_session(id.clone(), window, cx));
    });

    // Pin or Unpin turns the pin over, each time.
    let before = pinned(cx);
    pick(cx, window, "chat-title-menu-pin");
    assert_eq!(pinned(cx), !before);
    pick(cx, window, "chat-title-menu-pin");
    assert_eq!(pinned(cx), before);

    // Rename puts the field where the title was; Escape leaves the title.
    pick(cx, window, "chat-title-menu-rename");
    with_window(cx, window, |window, cx| {
        assert!(shell.read(cx).is_renaming());
        assert!(window.try_find("chat-title-rename").is_some());
        assert!(window.try_find("chat-title-menu").is_none());
        window.press("escape", cx);
    });
    cx.run_until_parked();
    with_window(cx, window, |window, cx| {
        assert!(!shell.read(cx).is_renaming());
        assert!(window.try_find("chat-title").is_some());
    });

    // Delete asks first: the chat is still there, the dialog names it.
    pick(cx, window, "chat-title-menu-delete");
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.confirming_delete(), Some(&id));
        assert!(shell.sessions().iter().any(|chat| chat.id == id));
        assert_eq!(shell.route(), &Route::Session(id.clone()));
    });
}
