// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The keyboard stays in Chat. A chat that leaves the screen takes what
//! had focus with it, and without focus none of Chat's keys work, so what
//! is on screen now takes the keyboard.

use super::{ChatShell, Route};
use ui::{Context, FocusHandle, Subscription, Window};

pub(super) fn keep(
    focus: &FocusHandle,
    window: &mut Window,
    cx: &mut Context<ChatShell>,
) -> [Subscription; 2] {
    // What had the keyboard was not drawn again, also in a window behind
    // another: nothing says so once that window is in front.
    let lost = cx.on_focus_lost(window, |shell, window, cx| {
        let left = window.focus_lost_restore_target(cx);
        if left.is_some_and(|left| shell.focus_handle.contains(&left, window)) {
            shell.take_keyboard(window, cx);
        }
    });
    let out = cx.on_focus_out(focus, window, |shell, left, window, cx| {
        // The window still names a control that is gone; one that left for
        // another names the other. Behind another window, nothing is lost.
        let now = window.focused(cx);
        let gone = now.is_none() || now == left.blurred.upgrade();
        if gone && window.is_window_active() {
            shell.take_keyboard(window, cx);
        }
    });
    [lost, out]
}

impl ChatShell {
    pub(super) fn take_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let thread = match &self.route {
            Route::Session(id) => self.threads.get(id).cloned(),
            _ => None,
        };
        match (&self.route, thread) {
            (_, Some(thread)) => thread.update(cx, |view, cx| view.focus_composer(window, cx)),
            (Route::Home, None) => self
                .composer
                .update(cx, |composer, cx| composer.focus(window, cx)),
            _ => window.focus(&self.focus_handle, cx),
        }
    }
}
