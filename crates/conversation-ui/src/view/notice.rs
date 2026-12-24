// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A message that could not go out: when another load began while its new
//! session was being made, the words go back to the composer and a notice
//! says so in the status bar, until it is dismissed or the next send. A
//! read-only view has no composer to hold them, so its notice shows them.

use super::ConversationView;
use ui::prelude::*;
use ui::{App, Focusable as _, SharedString, Window};

impl ConversationView {
    /// Give `text` back to the person, unsent, and say why.
    pub(super) fn return_unsent(&mut self, text: String, cx: &mut Context<Self>) {
        self.returned = Some(match self.returned.take() {
            Some(earlier) => format!("{earlier}\n{text}"),
            None => text,
        });
        self.notice = Some(self.returned_notice());
        cx.notify();
    }

    /// What the notice says of words given back: where they went, or, in a
    /// read-only view, with no composer to hold them, the words themselves.
    pub(super) fn returned_notice(&self) -> SharedString {
        match &self.returned {
            Some(text) if self.read_only => {
                crate::inference::fill(&self.copy.send_returned_read_only, "text", text)
            }
            _ => self.copy.send_returned.clone(),
        }
    }

    /// Put words given back into the composer, ahead of anything typed
    /// since. Run while drawing, where the window is at hand. A read-only
    /// view hides its composer, so the words stay in the notice, and go to
    /// the composer once the view can be typed in again.
    pub(super) fn restore_returned(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only {
            return;
        }
        let Some(text) = self.returned.take() else {
            return;
        };
        self.composer.update(cx, |composer, cx| {
            let typed = composer.text(cx);
            let joined = if typed.trim().is_empty() {
                text
            } else {
                format!("{text}\n{typed}")
            };
            composer.set_text(joined, window, cx);
        });
    }

    /// The notice the status bar shows, if any.
    pub fn notice(&self) -> Option<&SharedString> {
        self.notice.as_ref()
    }

    /// What the composer holds now.
    pub fn composer_text(&self, cx: &App) -> SharedString {
        self.composer.read(cx).text(cx)
    }

    /// Whether the composer has the keyboard.
    pub fn composer_is_focused(&self, window: &Window, cx: &App) -> bool {
        let handle = self.composer.read(cx).focus_handle(cx);
        handle.contains_focused(window, cx)
    }
}
