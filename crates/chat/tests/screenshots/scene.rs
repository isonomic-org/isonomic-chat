// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a scene acts on: Chat's shell in a headless window. Shared by the
//! screenshots and the screen stories.

use conversation_host::ScriptedHost;
use isonomic_chat::{ChatShell, Route};
use ui::test::TestWindowExt as _;
use ui::{AnyWindowHandle, Entity, HeadlessAppContext};

/// What a state needs: the window, the shell and, when live, its host.
pub(crate) struct Scene<'a> {
    pub(crate) cx: &'a mut HeadlessAppContext,
    pub(crate) handle: AnyWindowHandle,
    pub(crate) shell: Entity<ChatShell>,
    pub(crate) host: Option<ScriptedHost>,
}

impl Scene<'_> {
    pub(crate) fn shell(
        &mut self,
        f: impl FnOnce(&mut ChatShell, &mut ui::Window, &mut ui::Context<ChatShell>),
    ) {
        let shell = self.shell.clone();
        self.cx
            .update_window(self.handle, |_, window, cx| {
                shell.update(cx, |shell, cx| f(shell, window, cx))
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    /// Type a prompt on home and send it.
    pub(crate) fn send(&mut self, text: &str) {
        let shell = self.shell.clone();
        let text = text.to_owned();
        self.cx
            .update_window(self.handle, |_, window, cx| {
                shell.update(cx, |shell, cx| shell.set_draft(&text, window, cx));
                window.render_frame(cx);
                window.press("enter", cx);
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    /// Type into the open conversation's composer and send it.
    pub(crate) fn reply(&mut self, text: &str) {
        let shell = self.shell.clone();
        let text = text.to_owned();
        self.cx
            .update_window(self.handle, |_, _, cx| {
                let id = match shell.read(cx).route() {
                    Route::Session(id) => id.clone(),
                    _ => return,
                };
                let thread = shell.read(cx).thread(&id).cloned();
                if let Some(thread) = thread {
                    thread.update(cx, |thread, cx| thread.send(text, cx));
                }
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    /// Write the open conversation's reply at `index` again.
    pub(crate) fn again(&mut self, index: usize) {
        let shell = self.shell.clone();
        self.cx
            .update_window(self.handle, |_, _, cx| {
                let Route::Session(id) = shell.read(cx).route().clone() else {
                    return;
                };
                if let Some(thread) = shell.read(cx).thread(&id).cloned() {
                    thread.update(cx, |thread, cx| thread.regenerate(index, cx));
                }
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    /// Open the edit field on the prompt at `index`.
    pub(crate) fn begin_edit(&mut self, index: usize) {
        let shell = self.shell.clone();
        self.cx
            .update_window(self.handle, |_, window, cx| {
                let Route::Session(id) = shell.read(cx).route().clone() else {
                    return;
                };
                if let Some(thread) = shell.read(cx).thread(&id).cloned() {
                    thread.update(cx, |thread, cx| thread.begin_edit(index, window, cx));
                }
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    /// Open what the last call of the open conversation made.
    pub(crate) fn open_detail(&mut self) {
        let shell = self.shell.clone();
        self.shell(|_, _, cx| {
            cx.defer(move |cx| {
                let Route::Session(id) = shell.read(cx).route().clone() else {
                    return;
                };
                let Some(thread) = shell.read(cx).thread(&id).cloned() else {
                    return;
                };
                thread.update(cx, |view, cx| {
                    let call = {
                        let shown = view.thread();
                        let turn = shown.turns().last();
                        turn.and_then(|turn| Some(turn.tools.last()?.call.clone()))
                    };
                    if let Some(call) = call {
                        view.toggle_detail(call, cx);
                    }
                });
            });
        });
    }

    pub(crate) fn host(&self) -> &ScriptedHost {
        self.host.as_ref().expect("a live state")
    }

    /// Let time pass.
    pub(crate) fn pass(&mut self, time: std::time::Duration) {
        self.cx.advance_clock(time);
        self.cx.run_until_parked();
    }

    pub(crate) fn settle(&mut self) {
        self.cx.run_until_parked();
    }

    /// Draw one frame, as the window does between streamed pieces.
    pub(crate) fn frame(&mut self) {
        self.cx
            .update_window(self.handle, |_, window, cx| window.render_frame(cx))
            .unwrap();
    }

    /// Press a key where the keyboard is.
    pub(crate) fn press(&mut self, key: &str) {
        self.cx
            .update_window(self.handle, |_, window, cx| window.press(key, cx))
            .unwrap();
        self.cx.run_until_parked();
    }

    /// Type into whatever has the keyboard.
    pub(crate) fn type_in(&mut self, text: &str) {
        self.cx
            .update_window(self.handle, |_, window, cx| {
                window.render_frame(cx);
                window.input(text, cx);
            })
            .unwrap();
        self.cx.run_until_parked();
    }
}
