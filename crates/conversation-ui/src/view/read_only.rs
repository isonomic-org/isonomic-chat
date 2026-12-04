// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A conversation shown to be read, not taken part in: no composer, no
//! question card, approval cards without their buttons, and nothing sent
//! to the host but reads. Versions can still be browsed.

use super::ConversationView;
use crate::status::StatusButton;
use ui::prelude::*;

impl ConversationView {
    /// Show the conversation read-only, or let the person take part again.
    pub fn set_read_only(&mut self, read_only: bool, cx: &mut Context<Self>) {
        self.read_only = read_only;
        if read_only {
            self.editing = None;
            self.ask_card = None;
        }
        // Words given back and not yet in the composer move between it and
        // the notice.
        if self.returned.is_some() && self.notice.is_some() {
            self.notice = Some(self.returned_notice());
        }
        self.rows_changed(cx);
    }

    /// Whether the conversation is shown read-only.
    pub fn is_read_only(&self) -> bool {
        self.read_only
    }

    /// Whether a status bar button may show: read-only keeps only those
    /// that change nothing on the host.
    pub(super) fn offers(&self, button: StatusButton) -> bool {
        !self.read_only || matches!(button, StatusButton::Dismiss | StatusButton::Reload)
    }
}
