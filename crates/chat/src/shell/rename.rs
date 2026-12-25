// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Renaming the open chat, in place of its title in the header.

use ui::component::input::{InputEvent, InputState};
use ui::prelude::*;
use ui::{Entity, SharedString, Subscription, Window};

use super::{ChatShell, writes};

/// An inline rename of the open chat's title, in the header.
pub(crate) struct Rename {
    pub(crate) id: SharedString,
    pub(crate) field: Entity<InputState>,
    _subscription: Subscription,
}

impl ChatShell {
    /// Starts renaming the open chat in the header.
    pub fn begin_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.current().cloned() else {
            return;
        };
        let field = cx.new(|cx| InputState::new(window, cx).default_value(session.title.clone()));
        field.update(cx, |field, cx| field.focus(window, cx));
        let subscription =
            cx.subscribe_in(&field, window, |this, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => this.commit_rename(window, cx),
                InputEvent::Blur => this.commit_rename(window, cx),
                _ => {}
            });
        self.rename = Some(Rename {
            id: session.id,
            field,
            _subscription: subscription,
        });
        cx.notify();
    }

    /// Close the rename field and keep the title as it was.
    pub fn cancel_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.rename.take().is_some() {
            window.focus(&self.focus_handle, cx);
            cx.notify();
        }
    }

    /// Whether the header shows the rename field.
    pub fn is_renaming(&self) -> bool {
        self.rename.is_some()
    }

    /// Keeps a non-empty new title; an empty one leaves the title as it was.
    fn commit_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(rename) = self.rename.take() else {
            return;
        };
        let title = rename.field.read(cx).value().trim().to_string();
        if let Some(session) = self.sessions.iter_mut().find(|s| s.id == rename.id)
            && !title.is_empty()
            && session.title.as_ref() != title
        {
            session.title = title.clone().into();
            self.sync(&rename.id, writes::Change::Rename(title), cx);
        }
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }
}
