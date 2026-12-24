// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The keyboard is never left on nothing: what had the focus may go, and
//! Tab still reaches what is there. Chat takes it only from itself.

extern crate ui as gpui;

use conversation_host::ScriptedHost;
use isonomic_chat::store::MemoryStore;
use isonomic_chat::{Backend, ChatShell};
use std::rc::Rc;
use ui::component::input::{Input, InputState};
use ui::prelude::*;
use ui::test::TestWindowExt as _;
use ui::{
    Bounds, Context, ElementId, Entity, Focusable as _, IntoElement, Render, SharedString,
    TestAppContext, Window, WindowBounds, WindowHandle, WindowOptions, base::Root, div, px, size,
};

/// A window with Chat and another app in it, one shown at a time.
struct Apps {
    shell: Entity<ChatShell>,
    other: Entity<InputState>,
    chat_shown: bool,
    field_shown: bool,
}

impl Render for Apps {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let field = self.field_shown.then(|| Input::new(&self.other));
        div().size_full().map(|this| match self.chat_shown {
            true => this.child(self.shell.clone()),
            false => this.children(field),
        })
    }
}

struct Opened {
    window: WindowHandle<Root>,
    apps: Entity<Apps>,
    host: ScriptedHost,
}

impl Opened {
    fn new(cx: &mut TestAppContext) -> Self {
        cx.update(|cx| {
            ui::init(cx);
            isonomic_chat::init(cx);
        });
        let host = ScriptedHost::new();
        let backend = Backend {
            host: Rc::new(host.clone()),
            store: Rc::new(MemoryStore::default()),
            install_model: None,
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Default::default(),
                size: size(px(1_280.), px(900.)),
            })),
            ..Default::default()
        };
        let (window, apps) = cx.update(|cx| {
            let (window, apps) = ui::open_window(options, cx, |window, cx| {
                cx.new(|cx| Apps {
                    shell: cx.new(|cx| ChatShell::new(Some(backend), window, cx)),
                    other: cx.new(|cx| InputState::new(window, cx)),
                    chat_shown: true,
                    field_shown: true,
                })
            })
            .expect("open the test window");
            (window.downcast::<Root>().expect("a root view"), apps)
        });
        let opened = Self { window, apps, host };
        opened.act(cx, |_, window, _| window.activate_window());
        opened
    }

    fn act(
        &self,
        cx: &mut TestAppContext,
        act: impl FnOnce(&mut Apps, &mut Window, &mut Context<Apps>),
    ) {
        let apps = self.apps.clone();
        cx.update_window(self.window.into(), |_, window, cx| {
            apps.update(cx, |apps, cx| {
                act(apps, window, cx);
                cx.notify();
            })
        })
        .expect("the window is open");
        self.settle(cx);
    }

    fn shell(
        &self,
        cx: &mut TestAppContext,
        act: impl FnOnce(&mut ChatShell, &mut Window, &mut Context<ChatShell>),
    ) {
        self.act(cx, |apps, window, cx| {
            apps.shell.update(cx, |shell, cx| act(shell, window, cx))
        });
    }

    fn settle(&self, cx: &mut TestAppContext) {
        for _ in 0..4 {
            cx.run_until_parked();
            self.host.finish();
            cx.update_window(self.window.into(), |_, window, cx| window.render_frame(cx))
                .expect("the window is open");
        }
    }

    fn press(&self, cx: &mut TestAppContext, key: &str) {
        cx.simulate_keystrokes(self.window.into(), key);
        self.settle(cx);
    }

    fn click(&self, cx: &mut TestAppContext, id: impl Into<ElementId>) {
        let id = id.into();
        cx.update_window(self.window.into(), |_, window, cx| window.click(id, cx))
            .expect("the window is open");
        self.settle(cx);
    }

    /// Whether what has the focus is on screen, in Chat.
    fn in_chat(&self, cx: &mut TestAppContext) -> bool {
        let shell = self.apps.read_with(cx, |apps, _| apps.shell.clone());
        cx.update_window(self.window.into(), |_, window, cx| {
            let chat = shell.focus_handle(cx);
            chat.contains_focused(window, cx)
        })
        .expect("the window is open")
    }

    /// Press Tab until the button with this id has the focus.
    fn tab_to(&self, cx: &mut TestAppContext, id: &str) {
        let id = ElementId::from(SharedString::from(id.to_owned()));
        for _ in 0..80 {
            self.press(cx, "tab");
            let there = cx
                .update_window(self.window.into(), |_, window, _| {
                    let found = window.try_find(id.clone());
                    found.and_then(|found| found.focused()) == Some(true)
                })
                .expect("the window is open");
            if there {
                return;
            }
        }
        panic!("Tab never reached {id:?}");
    }

    fn project(&self, cx: &mut TestAppContext) -> String {
        self.shell(cx, |shell, _, cx| shell.make_project("One", "", cx));
        let mut id = String::new();
        self.shell(cx, |shell, _, _| id.clone_from(&shell.projects()[0].id));
        id
    }
}

#[ui::test]
fn chat_keeps_the_focus_when_the_screen_it_was_on_goes(cx: &mut TestAppContext) {
    let opened = Opened::new(cx);
    opened.project(cx);
    assert!(opened.in_chat(cx), "the page's composer");
    opened.shell(cx, |shell, _, cx| shell.open_projects(cx));
    assert!(opened.in_chat(cx));
}

#[ui::test]
fn chat_does_not_take_the_focus_another_app_lost(cx: &mut TestAppContext) {
    let opened = Opened::new(cx);
    opened.project(cx);
    opened.act(cx, |apps, window, cx| {
        apps.chat_shown = false;
        apps.other.update(cx, |field, cx| field.focus(window, cx));
    });
    opened.act(cx, |apps, _, _| apps.field_shown = false);
    let shell = opened.apps.read_with(cx, |apps, _| apps.shell.clone());
    cx.update_window(opened.window.into(), |_, window, cx| {
        assert_ne!(window.focused(cx), Some(shell.focus_handle(cx)));
    })
    .expect("the window is open");
}

/// The menu's button had the focus, and goes with what is deleted.
#[ui::test]
fn deleting_from_the_keyboard_leaves_the_focus_in_chat(cx: &mut TestAppContext) {
    let opened = Opened::new(cx);
    for page in [true, false] {
        let id = opened.project(cx);
        if !page {
            opened.shell(cx, |shell, _, cx| shell.open_projects(cx));
        }
        opened.tab_to(cx, &format!("project-menu-{id}"));
        opened.press(cx, "enter");
        opened.click(cx, "project-delete");
        opened.click(cx, "ok");
        opened.shell(cx, |shell, _, _| assert!(shell.projects().is_empty()));
        assert!(opened.in_chat(cx), "on its page: {page}");
        opened.press(cx, "tab");
        assert!(opened.in_chat(cx), "on its page: {page}");
    }
}

#[ui::test]
fn deleting_a_chat_from_the_keyboard_leaves_the_focus_in_chat(cx: &mut TestAppContext) {
    let opened = Opened::new(cx);
    for open in [true, false] {
        opened.shell(cx, |shell, window, cx| {
            shell.new_chat(window, cx);
            shell.set_draft("Hello", window, cx);
        });
        opened.press(cx, "enter");
        let mut id = SharedString::default();
        opened.shell(cx, |shell, _, _| id = shell.sessions()[0].id.clone());
        if !open {
            opened.shell(cx, |shell, _, cx| shell.open_projects(cx));
        }
        opened.tab_to(cx, &format!("chat-row-menu-{id}"));
        opened.shell(cx, |shell, window, cx| {
            shell.confirm_delete(&id, window, cx)
        });
        opened.click(cx, "ok");
        opened.shell(cx, |shell, _, _| assert!(shell.sessions().is_empty()));
        assert!(opened.in_chat(cx), "it was open: {open}");
        opened.press(cx, "tab");
        assert!(opened.in_chat(cx), "it was open: {open}");
    }
}
