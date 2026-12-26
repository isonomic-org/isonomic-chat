// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the shell reads when it starts: the chats with their pins, and the
//! models. After a restart Chat can be up before the engine, and the engine
//! before its database, so a read that could not be answered yet is made
//! again, with a growing wait, until it is.

use conversation_host::{HostError, SessionEntry, SessionQuery};
use conversation_model::{Branch, TurnState, newest_first};
use ui::SharedString;
use ui::prelude::*;

use super::ChatShell;
use crate::demo::SessionSummary;
use crate::{Backend, copy, metrics};

/// Whether a read that failed so may be answered later with nothing else
/// changed: the engine is away or slow, or something behind it (its
/// database, say) is not up. Any other refusal is final.
pub(super) fn may_pass(error: &HostError) -> bool {
    matches!(
        error.code.as_str(),
        "disconnected" | "timed_out" | "internal"
    )
}

impl ChatShell {
    /// Load the chats and the pins, newest activity first, pinned on top;
    /// again while either cannot be read yet, or was read during a write,
    /// since that could undo what the person did meanwhile. The chats never
    /// wait for the pins, and are not listed again for them.
    ///
    /// A load replaces the one before it (its task is dropped), and a chat
    /// deleted while it was on its way stays deleted.
    pub(super) fn load(&mut self, backend: Backend, cx: &mut Context<Self>) {
        self.reloading = true;
        let task = cx.spawn(async move |this, cx| {
            let mut tries = 0;
            let mut unlisted = true;
            loop {
                let pins_missing = if unlisted {
                    // Every session: a chat's versions count in the list, so
                    // a limit could push chats out.
                    let asked = this.update(cx, |this, _| this.writes());
                    let Ok(asked) = asked else {
                        return;
                    };
                    let listed = backend.host.list(SessionQuery::default()).await;
                    let pins = backend.store.pins().await;
                    let mut missing = pins.as_ref().is_err_and(may_pass);
                    let shown = this.update(cx, |this, cx| {
                        let current = asked.is_some() && this.writes() == asked;
                        // From before something the person did: it would undo
                        // it on screen, so it is asked for again.
                        unlisted = match &listed {
                            Ok(_) => !current,
                            Err(error) => may_pass(error),
                        };
                        missing &= !unlisted;
                        if unlisted && listed.is_ok() && this.loaded {
                            return;
                        }
                        if let (true, Ok(listed)) = (current, &listed) {
                            this.not_archived(listed);
                        }
                        this.listed(listed, pins, cx);
                    });
                    if shown.is_err() {
                        return;
                    }
                    missing
                } else {
                    // An answer from before a pin set here was kept is out
                    // of date: it is dropped, and the pins are read again.
                    let Ok((changes, writing)) =
                        this.update(cx, |this, _| (this.pin_changes, this.is_saving()))
                    else {
                        return;
                    };
                    let pins = backend.store.pins().await;
                    let missing = pins.as_ref().is_err_and(may_pass);
                    let current = this.update(cx, |this, cx| {
                        let current = !writing && this.pin_changes == changes;
                        if let (true, Ok(pins)) = (current, &pins) {
                            this.pinned(pins, cx);
                        }
                        current
                    });
                    missing || !current.unwrap_or(true)
                };
                if !unlisted && !pins_missing {
                    return;
                }
                cx.background_executor()
                    .timer(metrics::read_again(tries))
                    .await;
                tries += 1;
                if unlisted {
                    let _ = this.update(cx, |this, _| this.reloading = true);
                }
            }
        });
        self._load = Some(task);
    }

    /// Mark the chats already shown as the pins say, pinned on top in pin
    /// order; the rest keep their places.
    fn pinned(&mut self, pins: &[String], cx: &mut Context<Self>) {
        let place = |s: &SessionSummary| pins.iter().position(|p| *p == s.id.as_ref());
        for session in &mut self.sessions {
            session.pinned = place(session).is_some();
        }
        self.sessions
            .sort_by_key(|s| place(s).unwrap_or(usize::MAX));
        cx.notify();
    }

    /// Show the chats and the pins as the host and the store answered.
    fn listed(
        &mut self,
        listed: Result<Vec<SessionEntry>, HostError>,
        pins: Result<Vec<String>, HostError>,
        cx: &mut Context<Self>,
    ) {
        // A store that cannot be read keeps the pins already shown, in
        // their order, rather than unpinning every chat.
        let pins = pins.unwrap_or_else(|_| {
            let pinned = self.sessions.iter().filter(|s| s.pinned);
            pinned.map(|s| s.id.to_string()).collect()
        });
        match listed {
            Ok(mut entries) => {
                self.keep_first_words(&mut entries, cx);
                if let Some(kept) = &mut self.kept {
                    kept.catch_up(&entries);
                }
                self.find_open_turns(&entries, cx);
                self.show(entries, &pins);
                self.load_error = None;
                if let Some(due) = self.screens.general.delete_all_due.take() {
                    let _ = due.send(());
                }
            }
            Err(error) => {
                if !may_pass(&error) {
                    self.screens.general.delete_all_due = None;
                    self.link_refused(super::links::Listing::Chats);
                }
                self.load_error = Some(error.message.into());
            }
        }
        self.loaded = true;
        self.reloading = false;
        self.loads += 1;
        self.read_words(cx);
        self.marks_changed(cx);
        cx.notify();
    }

    /// A chat whose reply stopped or failed before the host named it keeps
    /// the first words it is shown with, stored now, so neither a reload
    /// nor a restart calls it "New chat" (CH01.2).
    fn keep_first_words(&mut self, entries: &mut [SessionEntry], cx: &mut Context<Self>) {
        for entry in entries.iter_mut().filter(|entry| entry.title.is_none()) {
            let id = SharedString::from(entry.id.0.clone());
            let Some(chat) = self.sessions.iter().find(|chat| chat.id == id) else {
                continue;
            };
            let ended = self.threads.get(&id).is_some_and(|thread| {
                let view = thread.read(cx);
                let last = view.thread().turns().last().map(|turn| turn.state.clone());
                !view.input_state().is_busy() && last.is_some_and(|state| state != TurnState::Done)
            });
            if !ended || chat.title.as_ref() == copy::NEW_CHAT {
                continue;
            }
            let title = chat.title.to_string();
            entry.title = Some(title.clone());
            self.sync(&id, super::writes::Change::Rename(title), cx);
        }
    }

    fn show(&mut self, entries: Vec<SessionEntry>, pins: &[String]) {
        // A fork is a version inside its chat, not a chat; a chat is as new
        // as its newest version.
        let order = newest_first(&branches(&entries));
        let mut entries: Vec<_> = entries
            .into_iter()
            .filter(|entry| entry.forked_from.is_none())
            .collect();
        entries.sort_by_key(|entry| {
            order
                .iter()
                .position(|(id, _)| *id == entry.id)
                .unwrap_or(usize::MAX)
        });
        let mut sessions: Vec<SessionSummary> = entries
            .into_iter()
            .map(|entry| {
                let id = SharedString::from(entry.id.0.clone());
                let pinned = pins.contains(&entry.id.0);
                let title = entry.title.unwrap_or_else(|| copy::NEW_CHAT.into());
                // The newest change in any of its versions.
                let active = order
                    .iter()
                    .find(|(root, _)| *root == entry.id)
                    .map_or(entry.updated_at, |(_, at)| *at);
                SessionSummary::new(id, title, pinned)
                    .active_at(active)
                    .on_model(entry.model)
            })
            .collect();
        // Deleted or archived here after the list was asked for.
        sessions.retain(|s| !self.deleted.contains(&s.id) && !self.is_away(&s.id));
        // Pins keep their pin order; the rest stay newest first.
        sessions.sort_by_key(|s| {
            pins.iter()
                .position(|p| *p == s.id.as_ref())
                .unwrap_or(usize::MAX)
        });
        // Chats started before the list arrived stay, on top.
        let listed: Vec<SharedString> = sessions.iter().map(|s| s.id.clone()).collect();
        let mut started: Vec<SessionSummary> = self
            .sessions
            .drain(..)
            .filter(|s| !listed.contains(&s.id))
            .collect();
        let pinned = sessions.iter().take_while(|s| s.pinned).count();
        let rest = sessions.split_off(pinned);
        sessions.append(&mut started);
        sessions.extend(rest);
        self.sessions = sessions;
    }

    /// Load the models, to know whether any chat model can answer; again
    /// while they cannot be read yet.
    pub(super) fn load_models(&mut self, backend: &Backend, cx: &mut Context<Self>) {
        let host = backend.host.clone();
        let mut request = host.models();
        self.models_failed = false;
        self.models_loading = true;
        let task = cx.spawn(async move |this, cx| {
            for tries in 0.. {
                let listed = request.await;
                let again = listed.as_ref().is_err_and(may_pass);
                let shown = this.update(cx, |this, cx| {
                    // Still on its way while it is asked again.
                    if !again {
                        this.models_listed(cx);
                    }
                    this.models_failed = listed.is_err();
                    this.catalog = Some(listed.unwrap_or_default());
                    this.watch_models(cx);
                    cx.notify();
                });
                if !again || shown.is_err() {
                    return;
                }
                cx.background_executor()
                    .timer(metrics::read_again(tries))
                    .await;
                request = host.models();
            }
        });
        self._models = Some(task);
    }
}

/// The host's list as the version planner reads it.
fn branches(entries: &[SessionEntry]) -> Vec<Branch> {
    entries
        .iter()
        .map(|entry| Branch {
            id: entry.id.clone(),
            forked_from: entry.forked_from.clone(),
            created_at: entry.created_at,
            updated_at: entry.updated_at,
        })
        .collect()
}
