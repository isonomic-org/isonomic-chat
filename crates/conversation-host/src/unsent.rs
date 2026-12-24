// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Messages the person wrote that the host does not have: the one in each
//! composer, and those that wait for a reply to end. The app keeps them, so
//! that a quit or a crash loses none.

use crate::{HostError, HostFuture};
use conversation_model::Prompt;
use conversation_model::schema::BlobId;
use futures::FutureExt as _;
use std::cell::RefCell;
use std::collections::BTreeMap;

/// A message whose sending began this long ago, in seconds, and was never
/// heard to end may have gone, or not.
pub const UNSURE_AFTER: u64 = 60;

/// How far a waiting message has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitingState {
    /// Waits for the reply before it to end.
    Waiting,
    /// Being sent by some window.
    Going,
    /// Its sending began and was never heard to end: only the person sends
    /// it again.
    Unsure,
}

/// A message that waits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaitingMessage {
    /// Its id: 16 random bytes, as hex.
    pub id: String,
    /// The message.
    pub prompt: Prompt,
    /// How far it has come.
    pub state: WaitingState,
}

/// Where an app keeps what was not sent. A `place` names a composer: a
/// conversation's is its first session's id, any other is the app's word.
pub trait UnsentStore {
    /// What was being written at a place. Its files have no texts: they are
    /// read again from the kept bytes.
    fn draft(&self, place: &str) -> HostFuture<Option<Prompt>>;
    /// Keep what is being written; an empty one is forgotten.
    fn keep_draft(&self, place: &str, draft: &Prompt) -> HostFuture<()>;
    /// The messages that wait at a place, in order.
    fn waiting(&self, place: &str) -> HostFuture<Vec<WaitingMessage>>;
    /// Keep one more, last.
    fn wait(&self, place: &str, id: &str, prompt: &Prompt) -> HostFuture<()>;
    /// Begin to send one. `false` if it is gone or another window has begun:
    /// of all that ask, one is told `true`.
    fn take(&self, id: &str) -> HostFuture<bool>;
    /// One that was taken waits again: it surely did not go.
    fn give_back(&self, id: &str) -> HostFuture<()>;
    /// One that was taken may have gone, or not.
    fn doubt(&self, id: &str) -> HostFuture<()>;
    /// One that was taken has been sent.
    fn sent(&self, id: &str) -> HostFuture<()>;
    /// Take one out unsent. `false` if it is gone or being sent.
    fn withdraw(&self, id: &str) -> HostFuture<bool>;
    /// Forget everything of a place that is going away. Answers with the
    /// files only this named.
    fn forget(&self, place: &str) -> HostFuture<Vec<BlobId>>;
}

/// `draft` as it is kept: its files without their texts.
pub fn without_texts(draft: &Prompt) -> Prompt {
    let mut kept = draft.clone();
    for file in &mut kept.files {
        file.text = None;
    }
    kept
}

/// An [`UnsentStore`] that forgets with the process.
#[derive(Default)]
pub struct MemoryUnsent {
    drafts: RefCell<BTreeMap<String, Prompt>>,
    waiting: RefCell<Vec<(String, WaitingMessage)>>,
    refusing: RefCell<Option<HostError>>,
}

impl MemoryUnsent {
    /// Make every call fail with `error`, or none.
    pub fn fail(&self, error: Option<HostError>) {
        *self.refusing.borrow_mut() = error;
    }

    /// As if a minute passed since the messages being sent were taken, and
    /// the app went away meanwhile.
    pub fn lose_sight(&self) {
        for (_, message) in self.waiting.borrow_mut().iter_mut() {
            if message.state == WaitingState::Going {
                message.state = WaitingState::Unsure;
            }
        }
    }

    fn answer<T: 'static>(&self, answer: impl FnOnce() -> T) -> HostFuture<T> {
        let answer = match self.refusing.borrow().clone() {
            Some(error) => Err(error),
            None => Ok(answer()),
        };
        futures::future::ready(answer).boxed_local()
    }

    fn set(&self, id: &str, from: impl Fn(WaitingState) -> bool, to: WaitingState) -> bool {
        let mut waiting = self.waiting.borrow_mut();
        let found = waiting.iter_mut().map(|(_, message)| message);
        let mut found = found.filter(|message| message.id == id && from(message.state));
        found.next().map(|message| message.state = to).is_some()
    }
}

impl UnsentStore for MemoryUnsent {
    fn draft(&self, place: &str) -> HostFuture<Option<Prompt>> {
        self.answer(|| self.drafts.borrow().get(place).cloned())
    }

    fn keep_draft(&self, place: &str, draft: &Prompt) -> HostFuture<()> {
        self.answer(|| {
            let mut drafts = self.drafts.borrow_mut();
            match draft.is_empty() {
                true => drafts.remove(place),
                false => drafts.insert(place.to_owned(), without_texts(draft)),
            };
        })
    }

    fn waiting(&self, place: &str) -> HostFuture<Vec<WaitingMessage>> {
        self.answer(|| {
            let waiting = self.waiting.borrow();
            let here = waiting.iter().filter(|(at, _)| at == place);
            here.map(|(_, message)| message.clone()).collect()
        })
    }

    fn wait(&self, place: &str, id: &str, prompt: &Prompt) -> HostFuture<()> {
        self.answer(|| {
            let message = WaitingMessage {
                id: id.to_owned(),
                prompt: prompt.clone(),
                state: WaitingState::Waiting,
            };
            let mut waiting = self.waiting.borrow_mut();
            waiting.push((place.to_owned(), message));
        })
    }

    fn take(&self, id: &str) -> HostFuture<bool> {
        self.answer(|| self.set(id, |s| s != WaitingState::Going, WaitingState::Going))
    }

    fn give_back(&self, id: &str) -> HostFuture<()> {
        self.answer(|| {
            self.set(id, |_| true, WaitingState::Waiting);
        })
    }

    fn doubt(&self, id: &str) -> HostFuture<()> {
        self.answer(|| {
            self.set(id, |_| true, WaitingState::Unsure);
        })
    }

    fn sent(&self, id: &str) -> HostFuture<()> {
        self.answer(|| self.waiting.borrow_mut().retain(|(_, m)| m.id != id))
    }

    fn withdraw(&self, id: &str) -> HostFuture<bool> {
        self.answer(|| {
            let mut waiting = self.waiting.borrow_mut();
            let before = waiting.len();
            waiting.retain(|(_, m)| m.id != id || m.state == WaitingState::Going);
            waiting.len() < before
        })
    }

    fn forget(&self, place: &str) -> HostFuture<Vec<BlobId>> {
        self.answer(|| {
            let draft = self.drafts.borrow_mut().remove(place);
            let mut waiting = self.waiting.borrow_mut();
            // One being sent is the host's by now, or about to be.
            let gone = waiting.extract_if(.., |(at, _)| at == place);
            let gone = gone.filter(|(_, m)| m.state == WaitingState::Waiting);
            let prompts = draft.into_iter().chain(gone.map(|(_, m)| m.prompt));
            let files = prompts.flat_map(|prompt| prompt.files);
            files.map(|file| file.blob).collect()
        })
    }
}
