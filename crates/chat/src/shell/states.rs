// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a screen shows in place of its list: nothing yet, nothing that
//! matches, or a list that couldn't load. Each is the kit's empty state
//! panel, so every screen tells these apart the same way.

use ui::Window;
use ui::extra::empty_state_panel::{EmptyReason, EmptyStatePanel};
use ui::prelude::*;

use super::ChatShell;
use crate::copy;

/// What a panel's main button does, on the shell.
pub(super) type Start = fn(&mut ChatShell, &mut Window, &mut Context<ChatShell>);

/// Nothing here yet: `title`, then what will be, and the way to start.
pub(super) fn fresh(
    id: &'static str,
    title: &'static str,
    body: &'static str,
    start: Option<(&'static str, Start)>,
    cx: &mut Context<ChatShell>,
) -> EmptyStatePanel {
    let panel = EmptyStatePanel::new(id, EmptyReason::Fresh, title, body);
    match start {
        Some((label, start)) => {
            let shell = cx.entity().downgrade();
            panel.primary(label, move |window, cx| {
                let _ = shell.update(cx, |shell, cx| start(shell, window, cx));
            })
        }
        None => panel,
    }
}

/// A search or a filter hides everything: `title` says what of.
pub(super) fn no_match(id: &'static str, title: &'static str) -> EmptyStatePanel {
    let (_, body) = EmptyReason::NoMatches.default_words();
    EmptyStatePanel::new(id, EmptyReason::NoMatches, title, body)
}

/// The list couldn't load: `title` says which, and Try again calls
/// `again`.
pub(super) fn failed(
    id: &'static str,
    title: &'static str,
    again: fn(&mut ChatShell, &mut Context<ChatShell>),
    cx: &mut Context<ChatShell>,
) -> EmptyStatePanel {
    let (_, body) = EmptyReason::Failed.default_words();
    let shell = cx.entity().downgrade();
    EmptyStatePanel::new(id, EmptyReason::Failed, title, body).primary(
        copy::TRY_AGAIN,
        move |_, cx| {
            let _ = shell.update(cx, again);
        },
    )
}
