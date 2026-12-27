// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The column of a conversation in a pane too narrow for its widest.

extern crate ui as gpui;

use conversation_host::{ConversationHost, ScriptedHost};
use conversation_ui::{ConversationCopy, ConversationView, column_inset};
use std::rc::Rc;
use ui::test::TestWindowExt as _;
use ui::{
    AppContext as _, Bounds, TestAppContext, WindowBounds, WindowOptions, base::Root, px, size,
};

/// CHAT-R1-NEW-6: the composer keeps only the column's inset each side, as
/// home does, so a 736 pane holds the whole 720 column.
#[ui::test]
fn the_composer_keeps_only_the_inset_each_side(cx: &mut TestAppContext) {
    cx.update(ui::init);
    let host = ScriptedHost::new();
    let window = cx.update(|cx| {
        let shared: Rc<dyn ConversationHost> = Rc::new(host.clone());
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Default::default(),
                size: size(px(736.), px(900.)),
            })),
            ..Default::default()
        };
        ui::open_window(options, cx, move |window, cx| {
            cx.new(|cx| {
                ConversationView::new(shared, "test", ConversationCopy::default(), window, cx)
            })
        })
        .expect("open the test window")
        .0
        .downcast::<Root>()
        .expect("a root view")
    });
    cx.run_until_parked();
    let (composer, whole) = cx
        .update_window(window.into(), |_, window, cx| {
            window.render_frame(cx);
            (window.find("composer").bounds(), window.viewport_size())
        })
        .expect("the window is open");
    let left = composer.origin.x;
    let right = whole.width - (composer.origin.x + composer.size.width);
    assert_eq!(left, right, "{composer:?} in {whole:?}");
    assert_eq!(left, column_inset(), "{composer:?} in {whole:?}");
}
