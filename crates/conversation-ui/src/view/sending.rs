// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Sending a message, trying it again, stopping the reply and going on
//! with it.

use super::{ConversationEvent, ConversationView};
use conversation_host::{FileStore, HostError, NewSession};
use conversation_model::Prompt;
use std::rc::Rc;
use ui::prelude::*;
use ui::{App, Entity};

impl ConversationView {
    /// Let messages carry files, kept in `store`.
    pub fn set_files(&mut self, store: Rc<dyn FileStore>, cx: &mut Context<Self>) {
        let words = self.copy.files.clone();
        if self.files.is_none() {
            cx.on_release(Self::let_unsent_go).detach();
        }
        self.files = Some(crate::Attachments::new(store, words, &self.composer, cx));
    }

    /// The view goes, and with it the messages it alone held: their files
    /// are kept by nobody. The composer lets its own go.
    fn let_unsent_go(&mut self, cx: &mut App) {
        let Some(files) = self.files.clone() else {
            return;
        };
        let held = self.queued.take().into_iter().chain(self.returned.take());
        let mut unsent: Vec<_> = held.flat_map(|prompt| prompt.files).collect();
        if self.surely_unsent {
            let thread = self.thread.borrow();
            let refused = thread.turns().last().filter(|turn| turn.was_never_opened());
            unsent.extend(refused.into_iter().flat_map(|turn| turn.files.clone()));
        }
        let blobs: Vec<_> = unsent.into_iter().map(|file| file.blob).collect();
        files.update(cx, |files, cx| files.let_go(blobs, cx));
    }

    /// The files of the message being written, once the app keeps files.
    pub fn files(&self) -> Option<&Entity<crate::Attachments>> {
        self.files.as_ref()
    }

    /// The person pressed send: the words and the files that are ready.
    pub(super) fn submit(&mut self, text: String, cx: &mut Context<Self>) {
        // What cannot go now stays where it is.
        if self.read_only || (!self.input_state().can_send() && self.open_ask().is_none()) {
            return;
        }
        let prompt = match &self.files {
            Some(files) => files.update(cx, |files, cx| files.take(text, cx)),
            None => text.into(),
        };
        self.send_prompt(prompt, cx);
    }

    /// Send words: shown at once, then confirmed by the host.
    pub fn send(&mut self, text: String, cx: &mut Context<Self>) {
        self.send_prompt(text.into(), cx);
    }

    /// Send a message, with its files.
    pub fn send_prompt(&mut self, prompt: Prompt, cx: &mut Context<Self>) {
        if prompt.is_empty() || self.read_only {
            return;
        }
        self.notice = None;
        if !self.input_state().can_send() {
            if self.open_ask().is_some() {
                self.move_on(prompt, cx);
            }
            return;
        }
        self.thread.borrow_mut().begin_send(prompt.clone());
        self.rows_changed(cx);
        let (host, desk) = (self.host.clone(), self.desk.clone());
        let session = self.session();
        let preset = self.preset.clone();
        let model = self.model().map(str::to_owned);
        let components = self.components_text();
        let loads = self.loads;
        self.spawn_request(cx, async move |this, cx| {
            let session = match session {
                Some(session) => session,
                None => {
                    let request = NewSession {
                        preset,
                        title: None,
                        model,
                        components,
                    };
                    match host.create(request).await {
                        Ok(session) => {
                            let started = session.clone();
                            let current = this
                                .update(cx, |this, cx| {
                                    // A view loaded on another session
                                    // since keeps showing that one.
                                    if this.loads != loads {
                                        return false;
                                    }
                                    this.follow(started.clone(), cx);
                                    cx.emit(ConversationEvent::SessionStarted(started));
                                    true
                                })
                                .unwrap_or(false);
                            // The view shows another session now: the
                            // message goes back to the person, unsent, and
                            // the empty session is archived, out of sight.
                            if !current {
                                let _ = host.archive(&session, true).await;
                                let _ = this.update(cx, |this, cx| this.return_unsent(prompt, cx));
                                return;
                            }
                            session
                        }
                        Err(error) => {
                            let _ =
                                this.update(cx, |this, cx| this.refused_during(loads, error, cx));
                            return;
                        }
                    }
                }
            };
            let send = host.send(&session, prompt.blocks());
            if let Err(error) = desk.first(&session, send).await {
                let _ = this.update(cx, |this, cx| this.refused_during(loads, error, cx));
            }
        });
    }

    /// Send the last prompt again after a failure.
    pub fn retry(&mut self, cx: &mut Context<Self>) {
        // A read-only view sends nothing, so the failed turn stays as it is.
        if self.read_only {
            return;
        }
        let prompt = self.thread.borrow_mut().take_retry();
        if let Some(prompt) = prompt {
            self.rows_changed(cx);
            self.send_prompt(prompt, cx);
        }
    }

    /// Whether the connection to the host is being restored.
    pub fn is_reconnecting(&self) -> bool {
        self.reconnecting
    }

    /// Stop the reply being written. The partial reply is kept.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.session().filter(|_| !self.read_only) else {
            return;
        };
        let request = self.desk.behind(&session, self.host.cancel(&session));
        self.request(request, cx);
    }

    /// Continue the last reply from where it stopped.
    pub fn resume(&mut self, cx: &mut Context<Self>) {
        if !self.input_state().can_continue() || self.read_only {
            return;
        }
        let Some(session) = self.session() else {
            return;
        };
        let request = self.desk.first(&session, self.host.resume(&session));
        let loads = self.loads;
        self.spawn_request(cx, async move |this, cx| {
            if let Err(error) = request.await {
                let _ = this.update(cx, |this, cx| {
                    // Another load's turns are not this continue's.
                    if this.loads != loads {
                        return;
                    }
                    // A refused continue is shown on the turn, never dropped.
                    this.thread
                        .borrow_mut()
                        .fail_continue(error.message.clone());
                    this.rows_changed(cx);
                    cx.emit(ConversationEvent::HostError(error.message.into()));
                });
            }
        });
    }

    fn request(&mut self, request: conversation_host::HostFuture<()>, cx: &mut Context<Self>) {
        let loads = self.loads;
        self.spawn_request(cx, async move |this, cx| {
            if let Err(error) = request.await {
                let _ = this.update(cx, |this, cx| this.refused_during(loads, error, cx));
            }
        });
    }

    pub(super) fn refused(&mut self, error: HostError, cx: &mut Context<Self>) {
        let pending = self
            .thread
            .borrow()
            .turns()
            .last()
            .is_some_and(|turn| turn.state == conversation_model::TurnState::Sending);
        let message = match error.code.as_str() {
            "capability_denied" if self.session().is_none() => self.copy.model_denied.to_string(),
            "unknown_model" => self.copy.model_unknown.to_string(),
            "model_unavailable" => {
                if let Some(model) = self.model() {
                    cx.emit(ConversationEvent::ModelUnavailable(model.to_owned().into()));
                }
                self.copy.model_unavailable.to_string()
            }
            _ => error.message.clone(),
        };
        if pending {
            // One that got no answer may have been taken.
            let unclear = ["disconnected", "timed_out", "internal"];
            self.surely_unsent =
                self.session().is_none() || !unclear.contains(&error.code.as_str());
            self.thread.borrow_mut().fail_send(message.clone());
            self.rows_changed(cx);
        }
        cx.emit(ConversationEvent::HostError(message.into()));
    }
}
