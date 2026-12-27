// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Delete asks first (design 0.2 `SessionMenu/05_DeleteConfirm`, decided for
//! version 1 in issue #49): Isonomic UI's alert dialog, 440 wide, titled
//! "Delete chat?", naming the chat, with Cancel and a destructive Delete.
//! Escape, Cancel or the close button keep the chat.
//!
//! Delete all chats (story 12, from Settings) asks the same way, saying how
//! many chats go, and has the host archive them all.

use ui::component::WindowExt as _;
use ui::component::button::ButtonVariant;
use ui::prelude::*;
use ui::{SharedString, Window};

use conversation_host::SessionQuery;
use conversation_model::schema::SessionId;

use super::archive::{forget, stop_deleted};
use super::{ChatShell, Route};
use crate::{copy, metrics};

impl ChatShell {
    /// Ask before deleting a chat; it is deleted only on Delete.
    pub fn confirm_delete(
        &mut self,
        id: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.sessions.iter().find(|s| &s.id == id) else {
            return;
        };
        let body: SharedString = copy::delete_body(&session.title).into();
        let shell = cx.entity().downgrade();
        let id = id.clone();
        self.confirming = Some(id.clone());
        let cleared = shell.clone();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let shell = shell.clone();
            let id = id.clone();
            let cleared = cleared.clone();
            alert
                .width(metrics::confirm_width())
                .centered()
                .title(copy::DELETE_TITLE)
                .description(body.clone())
                .show_cancel(true)
                .cancel_text(copy::CANCEL)
                .ok_text(copy::DELETE)
                .ok_variant(ButtonVariant::Danger)
                .close_button(true)
                .on_ok(move |_, window, cx| {
                    let id = id.clone();
                    shell
                        .update(cx, |shell, cx| {
                            // The open one gives way to home's composer.
                            if shell.route != Route::Session(id.clone()) {
                                shell.focus_back(window, cx);
                            }
                            shell.delete_session(&id, window, cx)
                        })
                        .ok();
                    true
                })
                .on_close(move |_, window, cx| {
                    cleared
                        .update(cx, |shell, cx| {
                            shell.confirming = None;
                            shell.keyboard_back(window, cx);
                            cx.notify();
                        })
                        .ok();
                })
        });
        cx.notify();
    }

    /// Ask before deleting every chat; they are deleted only on Delete all.
    /// With no chats there is nothing to ask.
    pub fn confirm_delete_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sessions.is_empty() {
            return;
        }
        let body = self.delete_all_words();
        let body = SharedString::from(body.unwrap_or_else(|| copy::DELETE_ALL_ANY.into()));
        let shell = cx.entity().downgrade();
        self.confirming_all = true;
        let cleared = shell.clone();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let shell = shell.clone();
            let cleared = cleared.clone();
            alert
                .width(metrics::confirm_width())
                .centered()
                .title(copy::DELETE_ALL_TITLE)
                .description(body.clone())
                .show_cancel(true)
                .cancel_text(copy::CANCEL)
                .ok_text(copy::DELETE_ALL)
                .ok_variant(ButtonVariant::Danger)
                .close_button(true)
                .on_ok(move |_, window, cx| {
                    shell
                        .update(cx, |shell, cx| shell.delete_all_sessions(window, cx))
                        .ok();
                    true
                })
                .on_close(move |_, window, cx| {
                    cleared
                        .update(cx, |shell, cx| {
                            shell.confirming_all = false;
                            shell.keyboard_back(window, cx);
                            cx.notify();
                        })
                        .ok();
                })
        });
        cx.notify();
    }

    /// Take the focus once a dialog is gone, when the menu's button it
    /// would go back to went with what was deleted.
    pub(super) fn focus_back(&self, window: &mut Window, cx: &mut Context<Self>) {
        let back = self.focus_handle.clone();
        window.defer(cx, move |window, cx| window.focus(&back, cx));
    }

    /// A dialog closed: the letters typed next go to the composer on
    /// screen, not to the button it was asked from (CH11.5).
    fn keyboard_back(&self, window: &mut Window, cx: &mut Context<Self>) {
        let shell = cx.entity().downgrade();
        window.defer(cx, move |window, cx| {
            let _ = shell.update(cx, |shell, cx| shell.take_keyboard(window, cx));
        });
    }

    /// Whether the dialog is asking about deleting every chat.
    pub fn confirming_delete_all(&self) -> bool {
        self.confirming_all
    }

    /// Drops every chat in the list and, on a backend, archives them all in
    /// the host and clears the pins. A chat the host has not named yet is
    /// archived once it has. If the host refuses any, those it archived
    /// lose their pins, the rest keep theirs, and the list loads again and
    /// shows the ones still there. An open chat goes home.
    pub fn delete_all_sessions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ids: Vec<SharedString> = self.sessions.drain(..).map(|s| s.id).collect();
        self.deleted.extend(ids.iter().cloned());
        let named = ids.into_iter().filter(|id| self.drop_thread(id, cx));
        let named: Vec<SharedString> = named.collect();
        if let Some(backend) = &self.backend {
            let (host, store) = (backend.host.clone(), backend.store.clone());
            let sessions: Vec<SessionId> = named
                .iter()
                .map(|id| SessionId::new(id.to_string()))
                .collect();
            // Each store call is made only when its turn comes: a refused
            // archive must not have cleared a pin already.
            let files = self.files.clone();
            let (before, done) = self.next_write();
            self.save(
                async move {
                    let _done = done;
                    let _ = before.await;
                    if let Err(error) = forget(&store, files.as_ref(), &named).await {
                        return Err((error.message, named));
                    }
                    let Err(refused) = host.archive_many(&sessions).await else {
                        stop_deleted(&host, &sessions).await;
                        return store
                            .clear_pins()
                            .await
                            .map_err(|e| (e.message, Vec::new()));
                    };
                    // Without a list, nothing is known to be gone: all stay.
                    if let Ok(left) = host.list(SessionQuery::default()).await {
                        let gone = named
                            .iter()
                            .filter(|id| !left.iter().any(|entry| entry.id.0 == id.as_ref()));
                        let mut stopped = Vec::new();
                        for id in gone {
                            let _ = store.set_pinned(id, false).await;
                            stopped.push(SessionId::new(id.to_string()));
                        }
                        // Those it did archive stop writing too.
                        stop_deleted(&host, &stopped).await;
                    }
                    Err((refused.message, named))
                },
                cx,
            );
        }
        if matches!(self.route, Route::Session(_)) {
            self.new_chat(window, cx);
        }
        self.marks_changed(cx);
        cx.notify();
    }

    /// The chat whose delete is being asked about, if any.
    pub fn confirming_delete(&self) -> Option<&SharedString> {
        self.confirming.as_ref()
    }
}
