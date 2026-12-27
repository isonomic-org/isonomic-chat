// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The zones Chat's layout gives a conversation: the second pane is its
//! panel while two panes fit, and a sheet over the window takes its place
//! when they do not. What goes in them is the kit's to decide; only the
//! person opens either.

use conversation_model::{Zone, Zones};
use conversation_ui::ConversationView;
use ui::component::drawer::Drawer;
use ui::component::v_flex;
use ui::prelude::*;
use ui::{AnyElement, Entity, TestSupportExt as _, Window, div};

use super::{ChatShell, Route};
use crate::{copy, metrics};

impl ChatShell {
    /// The zones a conversation has in the window as it is now.
    pub fn conversation_zones(&self) -> Zones {
        let beside = if self.second_pane_fits() {
            Zone::Panel
        } else {
            Zone::Sheet
        };
        Zones::CONVERSATION.with(beside)
    }

    /// Tell every conversation the zones it has now.
    pub(super) fn place_zones(&self, cx: &mut Context<Self>) {
        let zones = self.conversation_zones();
        for view in self.threads.values() {
            view.update(cx, |view, cx| view.set_zones(zones, cx));
        }
    }

    /// The conversation on screen, if one is.
    pub(super) fn shown_thread(&self) -> Option<&Entity<ConversationView>> {
        match &self.route {
            Route::Session(id) => self.threads.get(id),
            _ => None,
        }
    }

    /// The person opened or closed a detail in `thread`: one that goes in
    /// the panel opens the second pane.
    pub(super) fn detail_changed(
        &mut self,
        thread: &Entity<ConversationView>,
        cx: &mut Context<Self>,
    ) {
        if let Some(shelf) = self.shelf().cloned() {
            shelf.update(cx, |shelf, cx| shelf.forget(cx));
        }
        let panel = thread
            .read(cx)
            .detail(cx)
            .is_some_and(|(zone, _)| zone == Zone::Panel);
        if panel {
            self.set_second_pane_open(true, cx);
        }
        cx.notify();
    }

    /// The detail the conversation on screen has open in the panel, and
    /// whether it brings its own header: an artifact's panel does, a call's
    /// or a file's detail does not.
    pub(super) fn panel_detail(&self, cx: &mut Context<Self>) -> Option<(AnyElement, bool)> {
        let (element, headed) = match self.artifact_panel() {
            Some(panel) => (panel, true),
            None => {
                let view = self.shown_thread()?.read(cx);
                let (zone, element) = view.detail(cx)?;
                (
                    (zone == Zone::Panel).then_some(element)?,
                    view.detail_headed(),
                )
            }
        };
        Some((
            v_flex()
                .id("second_pane_detail")
                .test_support()
                .size_full()
                // A kit panel brings its own header and margins: no card in a card.
                .when(!headed, |detail| detail.p_4())
                .overflow_y_scroll()
                .child(element)
                .into_any_element(),
            headed,
        ))
    }

    /// The sheet over the window, while the conversation on screen has a
    /// detail open and two panes do not fit.
    pub(super) fn render_sheet(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let beside = self.second_pane_fits();
        let (shell, thread) = (cx.entity().downgrade(), self.shown_thread().cloned());
        let (element, headed) = match self.artifact_panel() {
            Some(panel) => ((!beside).then_some(panel)?, true),
            None => {
                let view = thread.as_ref()?.read(cx);
                let (zone, element) = view.detail(cx)?;
                (
                    (zone == Zone::Sheet).then_some(element)?,
                    view.detail_headed(),
                )
            }
        };
        let sheet = Drawer::new(window, cx)
            .when(!headed, |sheet| sheet.title(copy::DETAIL_TITLE))
            .size(metrics::sheet_width().min(window.viewport_size().width))
            .on_close(move |_, _, cx| match &thread {
                Some(thread) => thread.update(cx, |view, cx| {
                    view.close_detail(cx);
                }),
                None => {
                    let _ = shell.update(cx, |shell, cx| shell.close_artifact(cx));
                }
            })
            .child(
                div()
                    .id("detail_sheet")
                    .test_support()
                    .size_full()
                    .child(element),
            );
        Some(sheet.into_any_element())
    }
}
