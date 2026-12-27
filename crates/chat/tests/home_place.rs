// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where home's greeting and composer sit in the pane (CHAT-13).

extern crate ui as gpui;

use isonomic_chat::ChatShell;
use ui::test::TestWindowExt as _;
use ui::{AppContext as _, Bounds, Pixels, TestAppContext, WindowBounds, WindowOptions, px, size};

/// Home's bounds, and its greeting's, message box's and footer's, in a
/// window `tall` high.
fn place(cx: &mut TestAppContext, tall: f32) -> [Bounds<Pixels>; 4] {
    cx.update(|cx| {
        ui::init(cx);
        isonomic_chat::init(cx);
    });
    let (window, _) = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Default::default(),
                size: size(px(1400.), px(tall)),
            })),
            ..Default::default()
        };
        ui::open_window(options, cx, |window, cx| {
            cx.new(|cx| ChatShell::new(None, window, cx))
        })
        .expect("open the test window")
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let home = window.find("home").bounds();
        let greeting = window.find("greeting").bounds();
        let composer = window.within("home").find("input-state").bounds();
        let footer = window.find("composer-footer").bounds();
        [home, greeting, composer, footer]
    })
    .expect("the window is open")
}

/// CH-01: of the height home's column leaves, 229 parts sit above it and
/// 379 below, at any window height; the composer begins 28 under the
/// greeting.
#[ui::test]
fn home_sits_where_the_design_puts_it_at_any_height(cx: &mut TestAppContext) {
    for tall in [700., 932., 1200.] {
        let [home, greeting, composer, footer] = place(cx, tall);
        let above = greeting.origin.y - home.origin.y;
        let below = home.bottom() - footer.bottom();
        let share = above / (above + below);
        assert!((share - 229. / 608.).abs() < 0.01, "{share} at {tall}");
        let gap = composer.origin.y - greeting.bottom();
        assert!(gap >= px(28.), "{greeting:?} {composer:?}");
    }
}
