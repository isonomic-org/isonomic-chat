// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Quiet words in the conversation, such as a note under a reply, as a
//! screen reader meets them: a role, and the words as their name.

use ui::prelude::*;
use ui::{Role, SharedString, TestSupportExt as _};

pub(crate) trait Spoken: StatefulInteractiveElement + Sized + 'static {
    /// Say `words` for this element, as a note.
    fn note(self, words: impl Into<SharedString>) -> impl IntoElement {
        self.spoken(Role::Note, words)
    }

    /// Say `words` for this element, in `role`.
    fn spoken(self, role: Role, words: impl Into<SharedString>) -> impl IntoElement;
}

impl Spoken for ui::Stateful<ui::Div> {
    fn spoken(self, role: Role, words: impl Into<SharedString>) -> impl IntoElement {
        self.role(role).aria_label(words).test_support()
    }
}
