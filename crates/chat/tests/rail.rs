// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Headless tests of the rail's top: the window's shell header in its
//! fixed box, and the room the rail leaves under the bar for the window's
//! controls.

extern crate ui as gpui;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use isonomic_app::testing::TestHost;
use isonomic_app::{Shell, Sidebar};
use isonomic_chat::{Chat, ChatShell};
use ui::component::Sizable as _;
use ui::component::button::{Button, ButtonVariants as _};
use ui::prelude::*;
use ui::test::TestWindowExt as _;
use ui::{
    AnyElement, Bounds, Entity, Pixels, TestAppContext, Window, WindowBounds, WindowHandle,
    WindowOptions, base::Root, px, size,
};

/// The bar's height, the space above the panels and the rail's box, as
/// the shell lays them out.
const BAR: f32 = 44.;
const PANEL_INSET: f32 = 4.;
const BOX: f32 = 36.;
const RAIL: f32 = 52.;

/// A window with more than one app: its header is an app switcher, a
/// button, and it asks for `inset` above the header.
struct Switcher {
    inset: Pixels,
    opened: Arc<AtomicUsize>,
}

impl Shell for Switcher {
    fn header(&self, _: &str, sidebar: Sidebar, _: &mut Window, _: &mut ui::App) -> AnyElement {
        assert_eq!(
            sidebar,
            Sidebar::Collapsed,
            "the rail asks for the narrow form"
        );
        let opened = self.opened.clone();
        Button::new("app-switcher")
            .ghost()
            .small()
            .label("Apps")
            .on_click(move |_, _, _| {
                opened.fetch_add(1, Ordering::SeqCst);
            })
            .into_any_element()
    }

    fn inset(&self, _: Sidebar) -> Pixels {
        self.inset
    }
}

/// The shell on the example chats; with `inset`, hosted by a window whose
/// header is the switcher.
fn open(
    cx: &mut TestAppContext,
    host: &TestHost,
    inset: Option<f32>,
) -> (WindowHandle<Root>, Entity<ChatShell>, Arc<AtomicUsize>) {
    cx.update(|cx| {
        ui::init(cx);
        isonomic_chat::init(cx);
    });
    let opened = Arc::new(AtomicUsize::new(0));
    let app = inset.map(|inset| {
        host.context::<Chat>().0.with_shell(Arc::new(Switcher {
            inset: px(inset),
            opened: opened.clone(),
        }))
    });
    let (window, shell) = cx.update(|cx| {
        let (window, shell) = ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Default::default(),
                    size: size(px(1440.), px(900.)),
                })),
                ..Default::default()
            },
            cx,
            |window, cx| {
                let shell = cx.new(|cx| ChatShell::new(None, window, cx));
                if let Some(app) = app {
                    shell.update(cx, |shell, cx| shell.host_shell_header(app, cx));
                }
                shell
            },
        )
        .expect("open the test window");
        (window.downcast::<Root>().expect("a root view"), shell)
    });
    (window, shell, opened)
}

/// The box at the rail's top, after a frame.
fn rail_box(cx: &mut TestAppContext, window: WindowHandle<Root>) -> Bounds<Pixels> {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.find("rail-app").bounds()
    })
    .expect("the window is open")
}

fn assert_box(bounds: Bounds<Pixels>, top: f32) {
    assert_eq!(bounds.size, size(px(BOX), px(BOX)), "the box is fixed");
    assert_eq!(bounds.origin.y, px(top));
    // Centred on the rail.
    assert_eq!(bounds.origin.x, px((RAIL - BOX) / 2.));
}

#[ui::test]
fn the_rails_box_sits_right_under_the_bar_without_a_window(cx: &mut TestAppContext) {
    let host = TestHost::new();
    let (window, _, _) = open(cx, &host, None);
    assert_box(rail_box(cx, window), BAR + PANEL_INSET);
}

#[ui::test]
fn the_bar_already_covers_a_windows_controls_no_taller_than_it(cx: &mut TestAppContext) {
    let host = TestHost::new();
    for inset in [0., 28., BAR] {
        let (window, _, _) = open(cx, &host, Some(inset));
        assert_box(rail_box(cx, window), BAR + PANEL_INSET);
    }
}

#[ui::test]
fn a_taller_ask_moves_the_rails_box_down_by_the_difference(cx: &mut TestAppContext) {
    let host = TestHost::new();
    let (window, _, _) = open(cx, &host, Some(60.));
    assert_box(rail_box(cx, window), 60. + PANEL_INSET);
}

#[ui::test]
fn the_app_switcher_sits_in_the_rails_box_and_takes_clicks(cx: &mut TestAppContext) {
    let host = TestHost::new();
    let (window, shell, opened) = open(cx, &host, Some(BAR));
    let around = rail_box(cx, window);
    cx.update_window(window.into(), |_, window, cx| {
        let switcher = window.find("app-switcher").bounds();
        // Centred in the box, whatever its own width.
        assert_eq!(switcher.center(), around.center());
        assert!(switcher.top() >= around.top() && switcher.bottom() <= around.bottom());
        window.click("app-switcher", cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    assert_eq!(opened.load(Ordering::SeqCst), 1);

    // The box and the switcher stay when the sidebar closes.
    shell.update(cx, |shell, cx| shell.set_sidebar_open(false, cx));
    assert_box(rail_box(cx, window), BAR + PANEL_INSET);
    cx.update_window(window.into(), |_, window, cx| {
        window.click("app-switcher", cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    assert_eq!(opened.load(Ordering::SeqCst), 2);
}
