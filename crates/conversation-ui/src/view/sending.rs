// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Sending a message, trying it again, stopping the reply and going on
//! with it.

use super::waiting::{Waited, Went};
use super::{ConversationEvent, ConversationView};
use conversation_host::{FileStore, HostError, HostFuture, NewSession, WaitingMessage};
use conversation_model::Prompt;
use conversation_model::schema::{Attachment, BlobId};
use std::cell::Cell;
use std::rc::Rc;
use ui::prelude::*;
use ui::{App, AsyncApp, Entity, WeakEntity};

/// The host's code for a send refused while "Only this device" is on.
const REMOTE_DISABLED: &str = "remote_disabled";

/// Refusals made before a message is taken. After any other error the host
/// may have it, and its files are left alone.
const NOT_TAKEN: &[&str] = &[
    REMOTE_DISABLED,
    "bad_request",
    "busy",
    "capability_denied",
    "insufficient_memory",
    "invalid_input",
    "missing_user_action",
    "model_unavailable",
    "session_failed",
    "too_large",
    "unencodable",
    "unknown_blob",
    "unknown_model",
    "unsupported",
];

/// What the first message of a conversation also carries: asked for when it
/// goes, and again when it did not go.
pub type Opening = Rc<dyn Fn() -> HostFuture<Option<Attachment>>>;

async fn asked(opening: &Option<Opening>) -> Result<Option<Attachment>, HostError> {
    match opening {
        Some(opening) => opening().await,
        None => Ok(None),
    }
}

fn same(one: &Option<Opening>, other: &Option<Opening>) -> bool {
    match (one, other) {
        (Some(one), Some(other)) => Rc::ptr_eq(one, other),
        (None, None) => true,
        _ => false,
    }
}

pub(super) const NO_CONTINUE: &str =
    "This model can’t continue a partial reply. Send a follow-up message instead.";

impl ConversationView {
    /// Let the first message of this new conversation carry one more file.
    /// The message fails as one the host refused when it can't be had.
    /// One set while the message is on its way is the one it carries.
    pub fn set_opening(&mut self, opening: Option<Opening>) {
        self.opening = opening;
    }

    /// The first message, while the host has none of this conversation.
    pub fn first_unsent(&self) -> Option<Prompt> {
        let thread = self.thread.borrow();
        let first = thread.turns().first().filter(|_| !self.has_begun());
        first.map(|turn| turn.sent())
    }

    /// Whether the host has a message of this conversation, also one it
    /// took without saying so in time, or one written anew since.
    fn has_begun(&self) -> bool {
        let thread = self.thread.borrow();
        !self.slots.is_empty() || thread.turns().iter().any(|turn| !turn.ids.is_empty())
    }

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
        let mut unsent = std::mem::take(&mut self.unsent);
        unsent.extend(self.waiting_nowhere());
        let returned = self.returned.take().map(|prompt| prompt.files);
        unsent.extend(returned.into_iter().flatten().map(|file| file.blob));
        files.update(cx, |files, cx| files.let_go(unsent, cx));
    }

    /// Take the files of `prompt` that this view alone holds: they are the
    /// host's too from here on, or the composer's.
    pub(super) fn hand_over(&mut self, prompt: &Prompt) -> Vec<BlobId> {
        let theirs = |blob: &mut BlobId| prompt.files.iter().any(|file| file.blob == *blob);
        self.unsent.extract_if(.., theirs).collect()
    }

    /// The files of a try that was surely refused are this view's again,
    /// unless another try carried them since.
    fn take_back(&mut self, handed: Vec<BlobId>) {
        let alone = handed.into_iter().filter(|b| !self.shared.contains(b));
        self.unsent.extend(alone);
    }

    /// What the first message was to carry is asked for again.
    fn let_opening_go(&self, blob: Option<BlobId>, cx: &mut Context<Self>) {
        if let (Some(files), Some(blob)) = (&self.files, blob) {
            files.update(cx, |files, cx| files.let_go([blob], cx));
        }
    }

    /// Files dropped anywhere on the conversation go with the message being
    /// written, as on its composer, while it can take them.
    pub(super) fn drop_files(&mut self, paths: &ui::ExternalPaths, cx: &mut Context<Self>) {
        let Some(files) = self.files.clone() else {
            return;
        };
        // As the composer does: none while it is shut or only read.
        if self.read_only || self.input_state() == conversation_model::InputState::Closed {
            return;
        }
        let paths = paths.paths().to_vec();
        files.update(cx, |files, cx| files.add(paths, cx));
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
        self.stay();
        self.send_prompt(prompt, cx);
    }

    /// Send words: shown at once, then confirmed by the host.
    pub fn send(&mut self, text: String, cx: &mut Context<Self>) {
        self.send_prompt(text.into(), cx);
    }

    /// Send a new message, with its files: kept for it, in the store given
    /// to [`Self::set_files`], and deleted with the view if it never goes.
    pub fn send_prompt(&mut self, prompt: Prompt, cx: &mut Context<Self>) {
        let blobs = prompt.files.iter().map(|file| file.blob.clone());
        self.unsent.extend(blobs);
        self.send_again(prompt, cx);
    }

    /// Send a message whose files an earlier one may carry.
    pub(super) fn send_again(&mut self, prompt: Prompt, cx: &mut Context<Self>) {
        self.send_and(prompt, None, cx);
    }

    /// Send one that waited, and forget that it did once it went. Its files
    /// stay with the kept message until then.
    pub(super) fn send_kept(&mut self, message: WaitingMessage, cx: &mut Context<Self>) {
        self.send_and(message.prompt, Some((message.id, message.state)), cx);
    }

    /// A message did not go. One that waited waits again, and is no turn.
    fn not_sent(
        &mut self,
        loads: u64,
        handed: Option<Vec<BlobId>>,
        waited: bool,
        error: HostError,
        cx: &mut Context<Self>,
    ) {
        self.ask_none_next();
        if waited && self.loads == loads {
            self.thread.borrow_mut().drop_send();
            self.reply_runs(false);
            self.rows_changed(cx);
            self.notice = queued_notice(&error, &self.copy.failed);
        } else if let Some(handed) = handed {
            self.take_back(handed);
        }
        self.refused_during(loads, error, cx);
    }

    fn send_and(&mut self, prompt: Prompt, waited: Option<Waited>, cx: &mut Context<Self>) {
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
        let handed = self.hand_over(&prompt);
        let others = prompt.files.iter().map(|file| &file.blob);
        let others = others.filter(|blob| !handed.contains(blob)).cloned();
        self.shared.extend(others);
        self.thread.borrow_mut().begin_send(prompt.clone());
        self.reply_runs(true);
        self.rows_changed(cx);
        // Each message that goes comes into view, with the reply after it,
        // however far up the person was reading (#213).
        self.scroller
            .update(cx, |scroller, cx| scroller.scroll_to_end(cx));
        let (host, desk) = (self.host.clone(), self.desk.clone());
        let session = self.session();
        let preset = self.preset.clone();
        let model = self.model().map(str::to_owned);
        let components = self.components_text();
        let loads = self.loads;
        if self.has_begun() {
            self.opening = None;
        }
        let opening = self.opening.clone();
        // Dropped when the host is given the message, or never will be.
        let early = Rc::new(Cell::new(false));
        self.stopped_early = Rc::downgrade(&early);
        let store = self.unsent_store();
        let again = waited.is_some();
        let sending = async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let first = match asked(&opening).await {
                Ok(first) => first,
                Err(error) => {
                    let _ = this.update(cx, |this, cx| {
                        this.not_sent(loads, Some(handed), again, error, cx)
                    });
                    return Went::No;
                }
            };
            let mut opened = first.as_ref().map(|file| file.blob.clone());
            let session = match session {
                Some(session) => session,
                None => {
                    let request = NewSession {
                        preset,
                        title: None,
                        model: model.clone(),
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
                                    this.began_on = model;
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
                                let _ = this.update(cx, |this, cx| {
                                    this.let_opening_go(opened, cx);
                                    this.return_unsent(prompt, cx)
                                });
                                return Went::Yes;
                            }
                            session
                        }
                        Err(error) => {
                            let _ = this.update(cx, |this, cx| {
                                this.let_opening_go(opened, cx);
                                this.not_sent(loads, Some(handed), again, error, cx);
                            });
                            return Went::No;
                        }
                    }
                }
            };
            // The app may have set another while this one was asked for.
            let (mut opening, mut first) = (opening, first);
            loop {
                let changed = this.update(cx, |this, cx| {
                    if this.loads != loads || same(&this.opening, &opening) {
                        return None;
                    }
                    this.let_opening_go(opened.take(), cx);
                    Some(this.opening.clone())
                });
                let Ok(Some(now)) = changed else {
                    break;
                };
                opening = now;
                first = match asked(&opening).await {
                    Ok(first) => first,
                    Err(error) => {
                        let _ = this.update(cx, |this, cx| {
                            this.not_sent(loads, Some(handed), again, error, cx)
                        });
                        return Went::No;
                    }
                };
                opened = first.as_ref().map(|file| file.blob.clone());
            }
            let mut prompt = prompt;
            prompt.files.splice(0..0, first);
            let send = host.send(&session, prompt.blocks());
            let stopped = early.get();
            drop(early);
            let sent = desk.first(&session, send).await;
            let went = match sent {
                Ok(()) => {
                    let _ = this.update(cx, |this, _| this.opening = None);
                    Went::Yes
                }
                Err(error) => {
                    let refused = NOT_TAKEN.contains(&error.code.as_str());
                    let _ = this.update(cx, |this, cx| {
                        if refused {
                            this.let_opening_go(opened, cx);
                        }
                        this.not_sent(loads, refused.then_some(handed), again, error, cx);
                    });
                    if refused { Went::No } else { Went::Perhaps }
                }
            };
            // Stopped before the host had it: there is a reply to stop now.
            if stopped
                && !matches!(went, Went::No)
                && let Err(error) = host.cancel(&session).await
            {
                let _ = this.update(cx, |this, cx| this.refused_during(loads, error, cx));
            }
            went
        };
        self.spawn_request(cx, async move |this, cx| {
            let went = sending(this.clone(), cx).await;
            Self::went(this, store, waited, went, cx).await;
        });
    }

    /// Send the last prompt again after a failure.
    pub fn retry(&mut self, cx: &mut Context<Self>) {
        // A read-only view sends nothing, so the failed turn stays as it is.
        if self.read_only {
            return;
        }
        // A turn the host opened is tried again as a new version of it, so
        // the failed one stays and the question is not sent twice.
        let forks = self.thread.borrow().retry_forks();
        if forks {
            let last = self.thread.borrow().turns().len() - 1;
            self.regenerate(last, cx);
            return;
        }
        let prompt = self.thread.borrow_mut().take_retry();
        if let Some(prompt) = prompt {
            self.rows_changed(cx);
            self.send_again(prompt, cx);
        }
    }

    /// Whether the connection to the host is being restored.
    pub fn is_reconnecting(&self) -> bool {
        self.reconnecting
    }

    /// Stop the reply being written. The partial reply is kept. A message
    /// the host has not been given yet is stopped as soon as it has it.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        if self.read_only {
            return;
        }
        if let Some(early) = self.stopped_early.upgrade() {
            early.set(true);
            return;
        }
        let Some(session) = self.session() else {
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
                    if error.code == "session_failed" {
                        this.refused(error, cx);
                        return;
                    }
                    let message = if error
                        .message
                        .ends_with("The model cannot continue a reply.")
                    {
                        NO_CONTINUE.to_owned()
                    } else {
                        error.message
                    };
                    this.thread.borrow_mut().fail_continue(message.clone());
                    this.rows_changed(cx);
                    cx.emit(ConversationEvent::HostError(message.into()));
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
        if error.code == REMOTE_DISABLED {
            self.remote_refusals += 1;
            cx.notify();
        }
        let message = match error.code.as_str() {
            "capability_denied" if self.session().is_none() => self.copy.model_denied.to_string(),
            "session_failed" => self.copy.closed.to_string(),
            "unknown_model" => self.copy.model_unknown.to_string(),
            "model_unavailable" => {
                if let Some(model) = self
                    .began_on()
                    .or_else(|| self.model().filter(|_| self.session().is_none()))
                {
                    cx.emit(ConversationEvent::ModelUnavailable(model.to_owned().into()));
                }
                self.copy.model_unavailable.to_string()
            }
            _ => crate::turn::failure(&error.message, &self.copy.failed).to_string(),
        };
        if error.code == "session_failed" {
            self.thread.borrow_mut().fail_session(&message);
            self.ask_none_next();
            self.reply_runs(false);
            self.rows_changed(cx);
        } else if pending {
            self.thread.borrow_mut().fail_send(message.clone());
            self.rows_changed(cx);
        }
        cx.emit(ConversationEvent::HostError(message.into()));
    }
}

fn queued_notice(error: &HostError, fallback: &ui::SharedString) -> Option<ui::SharedString> {
    // Let the closed status and its new-chat action remain visible.
    (error.code != "session_failed").then(|| crate::turn::failure(&error.message, fallback))
}

#[test]
fn a_closed_queue_does_not_override_the_session_status() {
    let error = HostError::new("session_failed", "private details");
    assert!(queued_notice(&error, &"Failed".into()).is_none());
}
