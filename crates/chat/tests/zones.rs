// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The zones Chat gives a conversation: a detail the person opens from a
//! reply goes in the second pane while two panes fit, and in a sheet when
//! they do not. Nothing opens either by itself.

extern crate ui as gpui;

use conversation_host::{ScriptedHost, ScriptedReply, ScriptedTool};
use conversation_model::{Zone, Zones};
use isonomic_chat::{ChatShell, ConversationHost};
use std::rc::Rc;
use ui::test::TestWindowExt as _;
use ui::{
    AppContext as _, Bounds, Entity, Focusable as _, TestAppContext, Window, WindowBounds,
    WindowHandle, WindowOptions, base::Root, px, size,
};

fn open(
    cx: &mut TestAppContext,
    width: f32,
    host: ScriptedHost,
) -> (WindowHandle<Root>, Entity<ChatShell>) {
    cx.update(|cx| {
        ui::init(cx);
        isonomic_chat::init(cx);
    });
    let host: Rc<dyn ConversationHost> = Rc::new(host);
    let backend = isonomic_chat::Backend {
        host,
        store: Rc::new(isonomic_chat::store::MemoryStore::default()),
        install_model: None,
    };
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
                let shell = cx.new(|cx| ChatShell::new(Some(backend), window, cx));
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
        window.render_frame(cx);
        f(window, cx)
    })
    .expect("the window is open")
}

/// A chat sent from home whose reply read a file; the read's call.
fn chat_that_read_a_file(
    cx: &mut TestAppContext,
    width: f32,
) -> (
    WindowHandle<Root>,
    Entity<ChatShell>,
    conversation_model::schema::CallId,
) {
    let host = ScriptedHost::new();
    let read = ScriptedTool::new(
        "read_file",
        conversation_model::schema::Value::object([(
            "path",
            conversation_model::schema::Value::String("notes/plan.md".into()),
        )]),
        "# Plan\nBook the room.",
    );
    host.script(ScriptedReply::text("It says to book the room.").with_tool(read));
    let (window, shell) = open(cx, width, host.clone());
    with_window(cx, window, |window, cx| {
        shell.update(cx, |shell, cx| {
            shell.set_draft("What does the plan say?", window, cx)
        });
        window.render_frame(cx);
        window.press("enter", cx);
    });
    cx.run_until_parked();
    host.finish();
    cx.run_until_parked();
    let id = cx.update(|cx| shell.read(cx).sessions()[0].id.clone());
    let call = cx.update(|cx| {
        let thread = shell.read(cx).thread(&id).cloned().expect("a conversation");
        let view = thread.read(cx);
        view.thread().turns()[0].tools[0].call.clone()
    });
    (window, shell, call)
}

#[ui::test]
fn a_detail_the_person_opens_goes_in_the_second_pane(cx: &mut TestAppContext) {
    let (window, shell, call) = chat_that_read_a_file(cx, 1440.);
    with_window(cx, window, |window, cx| {
        assert_eq!(
            shell.read(cx).conversation_zones(),
            Zones::CONVERSATION.with(Zone::Panel)
        );
        // Nothing opened it: the second pane stays closed.
        assert!(!shell.read(cx).second_pane_open());
        assert!(window.try_find("second_pane_detail").is_none());
        window.click(conversation_ui::detail_button_id(&call), cx);
    });
    cx.run_until_parked();
    with_window(cx, window, |window, cx| {
        assert!(shell.read(cx).second_pane_open());
        assert!(window.try_find("second_pane_detail").is_some());
        assert!(window.try_find("detail_sheet").is_none());
        // A call's detail has no header of its own: the pane names it.
        let header = window.within("second_pane_header").find("title");
        assert_eq!(header.label(), Some(isonomic_chat::copy::DETAIL_TITLE));
    });
}

#[ui::test]
fn too_narrow_for_two_panes_the_detail_goes_in_a_sheet(cx: &mut TestAppContext) {
    let (window, shell, call) = chat_that_read_a_file(cx, 1100.);
    with_window(cx, window, |window, cx| {
        assert_eq!(
            shell.read(cx).conversation_zones(),
            Zones::CONVERSATION.with(Zone::Sheet)
        );
        assert!(window.try_find("detail_sheet").is_none());
        window.click(conversation_ui::detail_button_id(&call), cx);
    });
    cx.run_until_parked();
    with_window(cx, window, |window, cx| {
        assert!(!shell.read(cx).second_pane_open());
        assert!(window.try_find("detail_sheet").is_some());
    });
}
