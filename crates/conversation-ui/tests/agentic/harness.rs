// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A conversation view over the scripted host in a test window, shared by
//! the tests of gates, shown components and calls still being written.

#![allow(dead_code)]

use conversation_host::{
    ActionTarget, ConversationHost, ScriptedHost, UserActionToken, UserActions,
};
use conversation_model::schema::{SessionId, Value};
use conversation_model::{ComponentAction, Turn};
use conversation_ui::{ConversationCopy, ConversationView};
use futures::{FutureExt as _, future};
use std::cell::RefCell;
use std::rc::Rc;
use ui::test::{ElementSnapshot, TestWindowExt as _};
use ui::{
    App, AppContext as _, Bounds, ElementId, Entity, TestAppContext, Window, WindowBounds,
    WindowHandle, WindowOptions, base::Root, px, size,
};

pub struct Harness {
    pub window: WindowHandle<Root>,
    pub view: Entity<ConversationView>,
    pub host: ScriptedHost,
}

/// A view over a new scripted host, in a tall window.
pub fn open(cx: &mut TestAppContext) -> Harness {
    cx.update(ui::init);
    let host = ScriptedHost::new();
    let (window, view) = cx.update(|cx| {
        let shared: Rc<dyn ConversationHost> = Rc::new(host.clone());
        let (window, view) = ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Default::default(),
                    size: size(px(900.), px(1400.)),
                })),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| {
                    ConversationView::new(shared, "test", ConversationCopy::default(), window, cx)
                })
            },
        )
        .expect("open the test window");
        (window.downcast::<Root>().expect("a root view"), view)
    });
    Harness { window, view, host }
}

pub fn json(text: &str) -> Value {
    serde_json::from_str(text).expect("json")
}

/// A token minter that numbers its tokens and keeps every target asked for.
pub fn minter() -> (UserActions, Rc<RefCell<Vec<ActionTarget>>>) {
    let minted = Rc::new(RefCell::new(Vec::new()));
    let seen = minted.clone();
    let mint: UserActions = Rc::new(move |_: &SessionId, target: &ActionTarget| {
        seen.borrow_mut().push(target.clone());
        let n = seen.borrow().len();
        future::ready(Ok(UserActionToken::new(format!("token-{n}")))).boxed_local()
    });
    (mint, minted)
}

impl Harness {
    /// Let every request land, write every open reply to its end (or to
    /// where it waits for the person), and draw.
    pub fn settle(&self, cx: &mut TestAppContext) {
        cx.run_until_parked();
        self.host.finish();
        cx.run_until_parked();
        self.frame(cx, |_, _| ());
        cx.run_until_parked();
    }

    /// Draw twice, then run `f` on the window.
    pub fn frame<R>(
        &self,
        cx: &mut TestAppContext,
        f: impl FnOnce(&mut Window, &mut App) -> R,
    ) -> R {
        cx.update_window(self.window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            f(window, cx)
        })
        .expect("the window is open")
    }

    /// Send a message and play the reply through.
    pub fn send(&self, cx: &mut TestAppContext, prompt: &str) {
        self.send_only(cx, prompt);
        self.settle(cx);
    }

    /// Send a message and leave its reply unwritten.
    pub fn send_only(&self, cx: &mut TestAppContext, prompt: &str) {
        cx.update(|cx| {
            self.view
                .update(cx, |view, cx| view.send(prompt.into(), cx))
        });
        cx.run_until_parked();
    }

    pub fn update(
        &self,
        cx: &mut TestAppContext,
        f: impl FnOnce(&mut ConversationView, &mut ui::Context<ConversationView>),
    ) {
        cx.update(|cx| self.view.update(cx, f));
        self.settle(cx);
    }

    pub fn last(&self, cx: &mut TestAppContext) -> Turn {
        cx.update(|cx| self.view.read(cx).thread().turns().last().cloned())
            .expect("a turn")
    }

    pub fn turns(&self, cx: &mut TestAppContext) -> Vec<Turn> {
        cx.update(|cx| self.view.read(cx).thread().turns().to_vec())
    }

    /// The action taken on a shown component, by its call.
    pub fn action_on(
        &self,
        cx: &mut TestAppContext,
        call: &conversation_model::schema::CallId,
    ) -> Option<ComponentAction> {
        cx.update(|cx| self.view.read(cx).thread().action_on(call).cloned())
    }

    pub fn find(
        &self,
        cx: &mut TestAppContext,
        id: impl Into<ElementId>,
    ) -> Option<ElementSnapshot> {
        let id = id.into();
        cx.run_until_parked();
        self.frame(cx, move |window, _| window.try_find(id))
    }

    pub fn shows(&self, cx: &mut TestAppContext, id: impl Into<ElementId>) -> bool {
        self.find(cx, id).is_some()
    }

    /// Click an element, then let what it sent land.
    pub fn click(&self, cx: &mut TestAppContext, id: impl Into<ElementId>) {
        let id = id.into();
        self.frame(cx, move |window, cx| window.click(id, cx));
        self.settle(cx);
    }

    /// The text text components drew inside the element, joined.
    pub fn drawn(&self, cx: &mut TestAppContext, id: impl Into<ElementId>) -> String {
        let id = id.into();
        self.frame(cx, move |window, _| {
            ui::base::test_support::texts(window)
                .into_iter()
                .filter(|text| text.path().contains(&id))
                .map(|text| text.text().to_owned())
                .collect::<Vec<_>>()
                .join(" ")
        })
    }
}

/// A child of an element, by its part's name.
pub fn part(id: ElementId, name: &str) -> ElementId {
    ElementId::NamedChild(id.into(), name.to_owned().into())
}
