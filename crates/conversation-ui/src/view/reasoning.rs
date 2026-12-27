// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How the view shows each reply's reasoning.

use super::ConversationView;
use crate::ReasoningDisplay;
use ui::prelude::*;

impl ConversationView {
    /// Show each written reply's reasoning this way from now on. Every
    /// reply with reasoning changes height, not only the last, so every
    /// row is measured again.
    pub fn set_reasoning(&mut self, display: ReasoningDisplay, cx: &mut Context<Self>) {
        if self.reasoning != display {
            self.reasoning = display;
            self.rows_changed_from(0, cx);
        }
    }

    /// How each written reply's reasoning shows.
    pub fn reasoning(&self) -> ReasoningDisplay {
        self.reasoning
    }

    /// Put the row at `index` at the top of the list: for tests of rows
    /// that were off screen when something changed.
    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub fn scroll_to_row(&mut self, index: usize, cx: &mut Context<Self>) {
        self.scroller
            .update(cx, |scroller, cx| scroller.scroll_to_item(index, cx));
    }

    /// Whether the composer has the keyboard.
    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub fn composer_has_keyboard(&self, window: &ui::Window, cx: &ui::App) -> bool {
        use ui::Focusable as _;
        self.composer
            .read(cx)
            .focus_handle(cx)
            .contains_focused(window, cx)
    }

    /// Whether the person has scrolled away from the newest row.
    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub fn is_scrolled_up(&self, cx: &ui::App) -> bool {
        self.scroller.read(cx).is_scrolled_up()
    }
}
