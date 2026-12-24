// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Messages written while a reply runs: each waits over the composer and
//! goes when the reply before it has ended here, as it was written. After a
//! stop, a failure or a limit, and in a conversation opened again after its
//! reply ended, they wait for the person. The app keeps them, and what is
//! being written.

mod running;

use super::ConversationView;
use crate::{DraftKeeper, metrics};
use conversation_host::kept::new_id;
use conversation_host::{UnsentStore, WaitingMessage, WaitingState};
use conversation_model::schema::{BlobId, Seq};
use std::rc::Rc;
use ui::extra::prompt_composer::{PromptComposerEvent, QueuedMessage};
use ui::prelude::*;
use ui::{AsyncApp, Entity, SharedString, Task, WeakEntity, Window};

/// What a conversation has that was not sent.
pub(super) struct Unsent {
    store: Rc<dyn UnsentStore>,
    drafts: Entity<DraftKeeper>,
    /// Where the app keeps it: the first session of the conversation.
    place: Option<String>,
    waiting: Vec<WaitingMessage>,
    /// Those being written to the store: an answer from before lacks them.
    writing: Vec<String>,
    /// The one the person asked to send now, once the reply was stopped.
    next: Option<String>,
    /// Whether one is being taken, so that no two go at once.
    taking: bool,
    /// Ones given back to the person that the store may still have: they
    /// are the person's now, and must not go too.
    given: Vec<String>,
    /// How far the log went when it was last followed, once known: what
    /// comes before that is history.
    head: Option<Seq>,
    /// Whether a reply was seen running, not read as history.
    running: bool,
    _head: Option<Task<()>>,
    /// Looks again at those that are being sent elsewhere.
    _look: Option<Task<()>>,
}

/// One that waited, and how far it had come before it was taken.
pub(super) type Waited = (String, WaitingState);

/// What came of sending one that waited.
#[derive(Clone, Copy)]
pub(super) enum Went {
    /// It is the conversation's now.
    Yes,
    /// It was refused, or never left.
    No,
    /// Nobody said: it may be there.
    Perhaps,
}

impl ConversationView {
    /// Let messages wait while a reply runs, and keep them and the draft in
    /// `store`. Call it after [`Self::set_files`].
    pub fn set_unsent(
        &mut self,
        store: Rc<dyn UnsentStore>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let (composer, files) = (self.composer.clone(), self.files.clone());
        let drafts = DraftKeeper::new(store.clone(), composer.clone(), files, window, cx);
        composer.update(cx, |composer, cx| composer.set_queue_while_busy(true, cx));
        self.unsent_kept = Some(Unsent {
            store,
            drafts,
            place: None,
            waiting: Vec::new(),
            writing: Vec::new(),
            next: None,
            taking: false,
            given: Vec::new(),
            head: None,
            running: false,
            _head: None,
            _look: None,
        });
        // One opened from the start is at its first session until its log
        // has been read.
        if let Some(session) = self.session() {
            self.place_unsent(session.as_str(), cx);
            self.ask_how_far(&session, cx);
        }
    }

    /// The conversation has a session: what was not sent is kept under its
    /// first one, whatever versions come after.
    pub(super) fn place_unsent(&mut self, session: &str, cx: &mut Context<Self>) {
        let Some(kept) = self.unsent_kept.as_mut().filter(|k| k.place.is_none()) else {
            return;
        };
        kept.place = Some(session.to_owned());
        kept.drafts
            .update(cx, |drafts, cx| drafts.set_place(session, cx));
        // Those that waited for it to have one.
        for message in std::mem::take(&mut kept.waiting) {
            self.keep_waiting(message, cx);
        }
        self.look_at_waiting(cx);
    }

    /// The conversation is going away for good: keep nothing more of it.
    pub fn stop_keeping(&mut self, cx: &mut Context<Self>) {
        let nowhere = self.waiting_nowhere();
        if let Some(files) = &self.files {
            files.update(cx, |files, cx| files.let_go(nowhere, cx));
        }
        if let Some(kept) = self.unsent_kept.take() {
            kept.drafts.update(cx, |drafts, cx| drafts.stop(cx));
        }
    }

    /// The words on the composer were changed by the view.
    pub(super) fn draft_changed(&self, cx: &mut Context<Self>) {
        if let Some(kept) = &self.unsent_kept {
            kept.drafts.update(cx, |drafts, cx| drafts.touch(cx));
        }
    }

    /// The messages that wait, in order.
    pub fn waiting(&self) -> &[WaitingMessage] {
        self.unsent_kept.as_ref().map_or(&[], |kept| &kept.waiting)
    }

    /// The composer's events about the messages that wait.
    pub(super) fn on_waiting(
        &mut self,
        event: &PromptComposerEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            PromptComposerEvent::Queue { text, .. } => self.let_wait(text.to_string(), cx),
            PromptComposerEvent::SendQueuedNow(id) => self.send_waiting_now(id.to_string(), cx),
            PromptComposerEvent::RemoveQueued(id) => self.withdraw(id, false, cx),
            PromptComposerEvent::EditQueued(id) => {
                self.withdraw(id, true, cx);
                self.focus_composer(window, cx);
            }
            _ => {}
        }
    }

    fn let_wait(&mut self, text: String, cx: &mut Context<Self>) {
        let prompt = match &self.files {
            Some(files) => files.update(cx, |files, cx| files.take(text, cx)),
            None => text.into(),
        };
        if self.unsent_kept.is_none() || prompt.is_empty() {
            return;
        }
        let message = WaitingMessage {
            id: new_id(),
            prompt,
            state: WaitingState::Waiting,
        };
        self.keep_waiting(message, cx);
    }

    /// Show one more, and keep it once there is a place to.
    fn keep_waiting(&mut self, message: WaitingMessage, cx: &mut Context<Self>) {
        let Some(kept) = &mut self.unsent_kept else {
            return;
        };
        kept.waiting.push(message.clone());
        let (place, store) = (kept.place.clone(), kept.store.clone());
        if place.is_some() {
            kept.writing.push(message.id.clone());
        }
        self.show_waiting(cx);
        let Some(place) = place else {
            return;
        };
        let written = store.wait(&place, &message.id, &message.prompt);
        self.spawn_request(cx, async move |this, cx| {
            let written = written.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(kept) = &mut this.unsent_kept {
                    kept.writing.retain(|id| *id != message.id);
                }
                if written.is_err() {
                    // It may have been kept all the same.
                    if let Some(kept) = &mut this.unsent_kept {
                        kept.given.push(message.id.clone());
                    }
                    this.drop_waiting(&message.id, cx);
                    this.return_unsent(message.prompt, cx);
                    this.notice = Some(this.copy.not_waiting.clone());
                    this.look_at_waiting(cx);
                }
            });
        });
    }

    /// Take one off the list.
    fn drop_waiting(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(kept) = &mut self.unsent_kept {
            kept.waiting.retain(|message| message.id != id);
            self.show_waiting(cx);
        }
    }

    /// Read what waits from the store, and again later while another window
    /// is sending one.
    pub(super) fn look_at_waiting(&mut self, cx: &mut Context<Self>) {
        let Some(kept) = &mut self.unsent_kept else {
            return;
        };
        let (Some(place), store) = (kept.place.clone(), kept.store.clone()) else {
            return;
        };
        kept._look = Some(cx.spawn(async move |this, cx| {
            let mut faults = 0;
            loop {
                let read = store.waiting(&place).await;
                let wait = match read {
                    Ok(waiting) => {
                        faults = 0;
                        let elsewhere = waiting.iter().any(|m| m.state == WaitingState::Going);
                        if this.update(cx, |this, cx| this.have(waiting, cx)).is_err() {
                            return;
                        }
                        if !elsewhere {
                            return;
                        }
                        metrics::unsure_wait()
                    }
                    Err(_) if faults < metrics::FAULTS_IN_A_ROW => {
                        faults += 1;
                        metrics::reconnect_wait(faults)
                    }
                    Err(_) => return,
                };
                cx.background_executor().timer(wait).await;
            }
        }));
    }

    fn have(&mut self, mut waiting: Vec<WaitingMessage>, cx: &mut Context<Self>) {
        if let Some(kept) = &mut self.unsent_kept {
            for given in waiting.extract_if(.., |m| kept.given.contains(&m.id)) {
                let gone = kept.store.withdraw(&given.id);
                cx.spawn(async move |_, _| drop(gone.await)).detach();
            }
            let known = |id: &str| waiting.iter().any(|message| message.id == id);
            let mut newer = std::mem::take(&mut kept.waiting);
            newer.retain(|m| kept.writing.contains(&m.id) && !known(&m.id));
            kept.waiting = waiting;
            kept.waiting.extend(newer);
            self.show_waiting(cx);
        }
    }

    fn show_waiting(&self, cx: &mut Context<Self>) {
        let shown = self.waiting().iter();
        let shown = shown.filter(|message| message.state != WaitingState::Going);
        let shown = shown.map(|message| {
            let names = message.prompt.files.iter().map(|file| file.name.as_str());
            let words = Some(message.prompt.text.as_str()).filter(|text| !text.is_empty());
            let line = words.into_iter().chain(names).collect::<Vec<_>>();
            let line = line.join(" \u{b7} ").replace('\n', " ");
            let line = match message.state {
                WaitingState::Unsure => crate::inference::fill(&self.copy.not_sent, "text", &line),
                _ => line.into(),
            };
            QueuedMessage::new(message.id.clone(), line)
        });
        let shown = shown.collect();
        let composer = &self.composer;
        composer.update(cx, |composer, cx| composer.set_queue(shown, cx));
        cx.notify();
    }

    /// The person takes one out: to edit it, or for good with its files.
    fn withdraw(&mut self, id: &SharedString, edit: bool, cx: &mut Context<Self>) {
        let Some(kept) = &self.unsent_kept else {
            return;
        };
        let (store, id) = (kept.store.clone(), id.to_string());
        let (placed, drafts) = (kept.place.is_some(), kept.drafts.clone());
        let found = kept.waiting.iter().find(|message| message.id == id);
        let Some(WaitingMessage { prompt, state, .. }) = found.cloned() else {
            return;
        };
        // Its words are in the draft before the message is gone.
        let ahead =
            (edit && placed).then(|| drafts.update(cx, |drafts, cx| drafts.keep_with(&prompt, cx)));
        self.spawn_request(cx, async move |this, cx| {
            if let Some(ahead) = ahead.flatten() {
                let _ = ahead.await;
            }
            let out = !placed || store.withdraw(&id).await.unwrap_or(false);
            let _ = this.update(cx, |this, cx| {
                let there = this.waiting().iter().any(|message| message.id == id);
                if !out || !there {
                    // Sent or taken out elsewhere, or the store is away.
                    drafts.update(cx, |drafts, cx| drafts.touch(cx));
                    return this.look_at_waiting(cx);
                }
                this.drop_waiting(&id, cx);
                let blobs = prompt.files.iter().map(|file| file.blob.clone());
                if state != WaitingState::Waiting {
                    // The host may have its files.
                    if let Some(files) = &this.files {
                        files.update(cx, |files, _| files.hold(blobs));
                    }
                    if !edit {
                        return cx.notify();
                    }
                }
                if edit {
                    this.returned = Some(match this.returned.take() {
                        Some(earlier) => earlier.and(prompt),
                        None => prompt,
                    });
                } else if let Some(files) = &this.files {
                    let gone: Vec<BlobId> = prompt.files.into_iter().map(|f| f.blob).collect();
                    files.update(cx, |files, cx| files.let_go(gone, cx));
                }
                cx.notify();
            });
        });
    }

    /// Send this one before the others: at once, or as soon as the reply
    /// that runs has stopped.
    fn send_waiting_now(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(kept) = &mut self.unsent_kept else {
            return;
        };
        kept.next = Some(id);
        if self.input_state().is_busy() {
            self.stop(cx);
        } else {
            self.send_next_waiting(cx);
        }
    }

    /// Send the one the person asked for, or the first that waits. One whose
    /// sending was cut off goes only when the person says so.
    fn send_next_waiting(&mut self, cx: &mut Context<Self>) {
        let can = self.input_state().can_send() && !self.read_only;
        let Some(kept) = &mut self.unsent_kept else {
            return;
        };
        let asked = kept.next.take().filter(|_| can);
        if !can || kept.taking {
            return;
        }
        let Some(place) = kept.place.clone() else {
            // Its conversation could not begin: this one begins it.
            let at = kept
                .waiting
                .iter()
                .position(|m| Some(&m.id) == asked.as_ref());
            if let Some(message) = at.map(|at| kept.waiting.remove(at)) {
                self.show_waiting(cx);
                self.send_prompt(message.prompt, cx);
            }
            return;
        };
        if asked.is_none() && kept.waiting.is_empty() {
            return;
        }
        kept.taking = true;
        let (store, given) = (kept.store.clone(), kept.given.clone());
        self.spawn_request(cx, async move |this, cx| {
            let taken = take(&store, &place, asked, &given).await;
            let taken = this.update(cx, |this, cx| {
                if let Some(kept) = &mut this.unsent_kept {
                    kept.taking = false;
                }
                let message = taken?;
                // The person sent another one meanwhile.
                if !this.input_state().can_send() || this.read_only {
                    return Some((message.id, message.state));
                }
                this.drop_waiting(&message.id, cx);
                this.send_kept(message, cx);
                None
            });
            match taken {
                Ok(Some((id, state))) => {
                    let _ = match state {
                        WaitingState::Waiting => store.give_back(&id).await,
                        _ => store.doubt(&id).await,
                    };
                    let _ = this.update(cx, |this, cx| this.look_at_waiting(cx));
                }
                Ok(None) => {
                    let _ = this.update(cx, |this, cx| this.look_at_waiting(cx));
                }
                Err(_) => {}
            }
        });
    }

    /// One that waited was sent, or was not.
    pub(super) async fn went(
        this: WeakEntity<Self>,
        store: Option<Rc<dyn UnsentStore>>,
        waited: Option<Waited>,
        went: Went,
        cx: &mut AsyncApp,
    ) {
        if let (Some(store), Some((id, state))) = (store, waited) {
            let _ = match went {
                Went::Yes => store.sent(&id).await,
                Went::No if state == WaitingState::Waiting => store.give_back(&id).await,
                // It may have gone the time before.
                _ => store.doubt(&id).await,
            };
            let _ = this.update(cx, |this, cx| this.look_at_waiting(cx));
        }
    }

    pub(super) fn unsent_store(&self) -> Option<Rc<dyn UnsentStore>> {
        self.unsent_kept.as_ref().map(|kept| kept.store.clone())
    }

    /// Files of messages that wait where nothing keeps them.
    pub(super) fn waiting_nowhere(&mut self) -> Vec<BlobId> {
        let kept = self.unsent_kept.as_mut().filter(|k| k.place.is_none());
        let waiting = kept.map(|kept| std::mem::take(&mut kept.waiting));
        let files = waiting.into_iter().flatten().flat_map(|m| m.prompt.files);
        files.map(|file| file.blob).collect()
    }
}

/// Take the message to send next, if no other window did. While one is being
/// sent, none goes by itself: it would overtake that one.
async fn take(
    store: &Rc<dyn UnsentStore>,
    place: &str,
    asked: Option<String>,
    given: &[String],
) -> Option<WaitingMessage> {
    let mut waiting = store.waiting(place).await.ok()?;
    waiting.retain(|message| !given.contains(&message.id));
    let going = waiting.iter().any(|m| m.state == WaitingState::Going);
    let next = waiting.into_iter().find(|message| match &asked {
        Some(id) => message.id == *id,
        None => message.state == WaitingState::Waiting && !going,
    })?;
    store.take(&next.id).await.ok()?.then_some(next)
}
