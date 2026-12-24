// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The keyboard is never lost: Stop, a question's card and an approval's
//! buttons go once they are used, and with nothing focused Tab does
//! nothing, so the composer takes the keyboard back.

use super::ConversationView;
use ui::{Context, FocusHandle, Subscription, Window};

pub(super) fn keep(
    focus: &FocusHandle,
    window: &mut Window,
    cx: &mut Context<ConversationView>,
) -> Subscription {
    cx.on_focus_out(focus, window, |view, left, window, cx| {
        // The window still names a control that is gone; one that left for
        // another names the other. Behind another window, nothing is lost.
        let now = window.focused(cx);
        let gone = now.is_none() || now == left.blurred.upgrade();
        if gone && window.is_window_active() && !view.read_only {
            view.focus_composer(window, cx);
        }
    })
}
