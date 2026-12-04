// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A message that could not go out: when another load began while its new
//! session was being made, the words go back to the composer and a notice
//! says so in the status bar, until it is dismissed or the next send.

use super::ConversationView;
use ui::prelude::*;
use ui::{App, SharedString, Window};

impl ConversationView {
    /// Give `text` back to the person, unsent, and say why.
    pub(super) fn return_unsent(&mut self, text: String, cx: &mut Context<Self>) {
        self.returned = Some(match self.returned.take() {
            Some(earlier) => format!("{earlier}\n{text}"),
            None => text,
        });
        self.notice = Some(self.copy.send_returned.clone());
        cx.notify();
    }

    /// Put words given back into the composer, ahead of anything typed
    /// since. Run while drawing, where the window is at hand.
    pub(super) fn restore_returned(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
}
