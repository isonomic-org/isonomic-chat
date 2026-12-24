// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chat in a window, worked only through what it shows (ids, keys) and
//! what it says of itself ([`Facts`]), as a test of the real app does.

use conversation_host::{ConversationHost, ScriptedHost};
use conversation_model::{Availability, ModelCatalog, ModelOption};
use isonomic_chat::store::MemoryStore;
use isonomic_chat::{Backend, ChatShell, Facts};
use std::rc::Rc;
use ui::test::{TestQueryExt as _, TestWindowExt as _};
use ui::{
    App, AppContext as _, Bounds, ElementId, Entity, Focusable as _, TestAppContext, Window,
    WindowBounds, WindowHandle, WindowOptions, base::Root, px, size,
};

/// Chat, from a start to a quit, on an engine and a store that outlive it.
pub struct Run {
    pub host: ScriptedHost,
    pub window: WindowHandle<Root>,
    pub shell: Entity<ChatShell>,
}

impl Run {
    pub fn start(cx: &mut TestAppContext, host: &ScriptedHost, store: &Rc<MemoryStore>) -> Self {
        let backend = Backend {
            host: Rc::new(host.clone()) as Rc<dyn ConversationHost>,
            store: store.clone(),
            install_model: None,
        };
        Self::start_on(cx, host, backend)
    }

    pub fn start_on(cx: &mut TestAppContext, host: &ScriptedHost, backend: Backend) -> Self {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Default::default(),
                size: size(px(1_440.), px(900.)),
            })),
            ..Default::default()
        };
        let (window, shell) = cx.update(|cx| {
            let (window, shell) = ui::open_window(options, cx, |window, cx| {
                let shell = cx.new(|cx| ChatShell::new(Some(backend), window, cx));
                let focus = shell.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
                shell
            })
            .expect("open the test window");
            (window.downcast::<Root>().expect("a root view"), shell)
        });
        cx.run_until_parked();
        Self {
            host: host.clone(),
            window,
            shell,
        }
    }

    pub fn quit(self, cx: &mut TestAppContext) {
        let window = self.window;
        drop(self);
        cx.update_window(window.into(), |_, window, _| window.remove_window())
            .expect("the window is open");
        cx.run_until_parked();
    }

    /// Do something in the window, drawn before and after.
    pub fn act<R>(
        &self,
        cx: &mut TestAppContext,
        act: impl FnOnce(&mut Window, &mut App) -> R,
    ) -> R {
        let done = cx.update_window(self.window.into(), |_, window, cx| {
            window.render_frame(cx);
            act(window, cx)
        });
        cx.run_until_parked();
        done.expect("the window is open")
    }

    pub fn click(&self, cx: &mut TestAppContext, id: impl Into<ElementId>) {
        let id = id.into();
        self.act(cx, |window, cx| window.click(id, cx));
    }

    /// Put the keyboard in the message box on screen.
    pub fn write(&self, cx: &mut TestAppContext) {
        self.act(cx, |window, cx| {
            // A question's card may have a field of its own.
            match window.try_find("composer").is_some() {
                true => window.within("composer").click("input-state", cx),
                false => window.click("input-state", cx),
            }
        });
    }

    /// Type into the message box on screen, and send it.
    pub fn ask(&self, cx: &mut TestAppContext, words: &str) {
        self.write(cx);
        self.act(cx, |window, cx| {
            window.input(words, cx);
            window.press("enter", cx);
        });
    }

    /// The rows of the sidebar's chats, from the top.
    pub fn rows(&self, cx: &mut TestAppContext) -> Vec<ElementId> {
        self.shows(cx, |id| {
            id.starts_with("chat-row-") && !id.starts_with("chat-row-menu-")
        })
    }

    pub fn answered(&self, cx: &mut TestAppContext) {
        self.host.finish();
        cx.run_until_parked();
    }

    pub fn facts(&self, cx: &mut TestAppContext) -> Facts {
        cx.update(|cx| self.shell.read(cx).facts(cx))
    }

    /// The ids on screen that `is` holds of.
    pub fn shows(&self, cx: &mut TestAppContext, is: impl Fn(&str) -> bool) -> Vec<ElementId> {
        cx.update_window(self.window.into(), |_, window, cx| {
            window.render_frame(cx);
            let all = window.elements().into_iter();
            let ids = all.filter_map(|e| e.path().last().cloned());
            ids.filter(|id| is(&id.to_string())).collect()
        })
        .expect("the window is open")
    }

    /// The words of the open chat, prompt and reply, turn by turn.
    pub fn reads(&self, cx: &mut TestAppContext) -> Vec<(String, String)> {
        cx.update(|cx| {
            let shell = self.shell.read(cx);
            let id = shell.facts(cx).chat.expect("a chat is open");
            let view = shell.thread(&id).expect("its conversation").read(cx);
            let thread = view.thread();
            let turns = thread.turns().iter();
            turns.map(|t| (t.prompt.clone(), t.reply())).collect()
        })
    }
}

fn models() -> ModelCatalog {
    let model = |id: &str| ModelOption {
        id: id.into(),
        name: id.into(),
        remote: false,
        availability: Availability::Installed,
    };
    ModelCatalog::new(vec![model("small"), model("large")], Some("small".into()))
}

/// An engine and a store for [`Run`]s, with two models.
pub fn setup(cx: &mut TestAppContext) -> (ScriptedHost, Rc<MemoryStore>) {
    cx.update(|cx| {
        ui::init(cx);
        isonomic_chat::init(cx);
    });
    let host = ScriptedHost::new();
    host.set_models(models());
    (host, Rc::default())
}
