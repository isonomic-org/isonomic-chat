// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chats out of sight rest. A conversation that is open follows its
//! session, and so does the desk that runs Chat's tools: each holds one of
//! the subscriptions the engine allows an app, and its memory. Past
//! [`KEPT_CHATS`] the chat shown longest ago lets go of both, once nothing
//! in it would be lost; opening it again reads it from the log.

use ui::prelude::*;
use ui::{App, SharedString};

use super::{ChatShell, Route};
use crate::metrics::KEPT_CHATS;

impl ChatShell {
    /// Note the chat shown now, and rest the oldest ones past the limit.
    pub(super) fn rest_others(&mut self, cx: &mut Context<Self>) {
        let shown = match &self.route {
            Route::Session(id) => Some(id.clone()),
            _ => None,
        };
        if let Some(id) = &shown {
            self.shown.retain(|seen| seen != id);
            self.shown.push(id.clone());
        }
        let mut over = self.threads.len().saturating_sub(KEPT_CHATS);
        if over == 0 {
            return;
        }
        // Those never shown first, as a chat that was woken; then the one
        // shown longest ago.
        let never = self.threads.keys().filter(|id| !self.shown.contains(id));
        let mut oldest: Vec<SharedString> = never.cloned().collect();
        oldest.sort();
        oldest.extend(self.shown.iter().cloned());
        for id in oldest {
            if over == 0 {
                break;
            }
            if !self.threads.contains_key(&id) {
                // Gone already: nothing to keep its place for.
                self.shown.retain(|seen| seen != &id);
                continue;
            }
            if shown.as_ref() == Some(&id) || !self.may_rest(&id, cx) {
                continue;
            }
            if let Some(view) = self.threads.remove(&id) {
                view.update(cx, |view, _| view.rest());
                over -= 1;
            }
            self.shown.retain(|seen| seen != &id);
        }
    }

    /// A chat the host has named keeps its place among those shown.
    pub(super) fn renamed_shown(&mut self, local: &SharedString, named: &SharedString) {
        for shown in &mut self.shown {
            if shown == local {
                *shown = named.clone();
            }
        }
    }

    /// Whether `id` can rest: the host named it, no delete waits on it,
    /// and its conversation would lose nothing.
    fn may_rest(&self, id: &SharedString, cx: &App) -> bool {
        if self.unnamed.contains(id) || self.leaving.contains_key(id) {
            return false;
        }
        let view = self.threads.get(id);
        view.is_some_and(|view| view.read(cx).may_rest(cx))
    }
}
