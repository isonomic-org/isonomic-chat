// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How the view shows each reply's reasoning.

use super::ConversationView;
use crate::ReasoningDisplay;
use ui::prelude::*;

impl ConversationView {
    /// Show each written reply's reasoning this way from now on.
    pub fn set_reasoning(&mut self, display: ReasoningDisplay, cx: &mut Context<Self>) {
        if self.reasoning != display {
            self.reasoning = display;
            self.rows_changed(cx);
        }
    }

    /// How each written reply's reasoning shows.
    pub fn reasoning(&self) -> ReasoningDisplay {
        self.reasoning
    }
}
