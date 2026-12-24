// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The words of every chat, for search: read into Chat's database a moment
//! after the lists of chats arrive, and after each reply.

use conversation_host::every_session;
use conversation_host::found::{Found, Pace, Places, Texts};
use conversation_model::schema::SessionId;
use futures::FutureExt as _;
use futures::future::LocalBoxFuture;
use std::rc::Rc;
use std::time::Duration;
use ui::prelude::*;
use ui::{App, SharedString, Task, Window};

use super::ChatShell;
use super::reads::may_pass;
use crate::{FindInChat, metrics};

/// The words, and the reading of them.
pub(super) struct Words {
    texts: Texts,
    /// The chats as they were when they were last read.
    places: Rc<Places>,
    reading: bool,
    /// Something changed while they were read.
    again: bool,
    /// Whether all were read once.
    read: bool,
    _read: Option<Task<()>>,
}

impl Words {
    pub(super) fn new(texts: Texts) -> Self {
        Self {
            texts,
            places: Rc::default(),
            reading: false,
            again: false,
            read: false,
            _read: None,
        }
    }
}

impl ChatShell {
    /// The first session of every chat on show, the archived ones too;
    /// none while either list is not known for sure, since what is not
    /// listed is forgotten.
    fn found_in(&self) -> Option<Vec<SessionId>> {
        let known = self.loaded && self.load_error.is_none() && self.archive_known();
        let chats = self.sessions.iter().chain(self.archived());
        known.then(|| chats.map(|c| SessionId::new(c.id.to_string())).collect())
    }

    /// Read what was said since the last time, soon.
    pub(super) fn read_words(&mut self, cx: &mut Context<Self>) {
        let (Some(backend), Some(kept)) = (&self.backend, &mut self.kept) else {
            return;
        };
        let words = &mut kept.words;
        words.again = true;
        if std::mem::replace(&mut words.reading, true) {
            return;
        }
        let (host, texts) = (backend.host.clone(), words.texts.clone());
        let wait = |time: Duration, cx: &App| {
            let executor = cx.background_executor().clone();
            Rc::new(move || executor.timer(time).boxed_local())
                as Rc<dyn Fn() -> LocalBoxFuture<'static, ()>>
        };
        let pace = Pace {
            rest: wait(metrics::words_rest(), cx),
            limit: wait(metrics::words_limit(), cx),
        };
        words._read = Some(cx.spawn(async move |this, cx| {
            let mut tries = 0;
            cx.background_executor().timer(metrics::words_wait()).await;
            loop {
                let roots = this.update(cx, |this, _| {
                    let roots = this.found_in();
                    if let Some(kept) = &mut this.kept {
                        kept.words.again = false;
                        // The list that is missing asks again once it is there.
                        kept.words.reading = roots.is_some();
                    }
                    roots
                });
                let Ok(Some(roots)) = roots else {
                    return;
                };
                let read = async {
                    let sessions = every_session(&*host).await?;
                    let places = Rc::new(Places::new(&roots, &sessions));
                    let _ = this.update(cx, |this, _| {
                        if let Some(kept) = &mut this.kept {
                            kept.words.places = places.clone();
                        }
                    });
                    texts.catch_up(&places, &pace).await
                };
                let read = read.await;
                let read_all = read.is_ok();
                let again = match read {
                    Err(error) if may_pass(&error) => {
                        let wait = metrics::read_again(tries);
                        cx.background_executor().timer(wait).await;
                        tries += 1;
                        true
                    }
                    // What was read is found; the rest waits for a change.
                    Err(error) => {
                        log::warn!(
                            target: "isonomic_chat::found",
                            code = error.code.as_str();
                            "the words of the chats could not be kept"
                        );
                        false
                    }
                    Ok(()) => false,
                };
                let more = this.update(cx, |this, _| {
                    let words = &mut this.kept.as_mut()?.words;
                    words.read |= read_all;
                    words.reading = again || words.again;
                    words.reading.then_some(())
                });
                if !matches!(more, Ok(Some(()))) {
                    return;
                }
            }
        }));
    }

    /// Whether what was said is still read for the first time.
    pub(super) fn is_reading_words(&self) -> bool {
        let words = self.kept.as_ref().map(|kept| &kept.words);
        words.is_some_and(|words| words.reading && !words.read)
    }

    /// The chats where every word of `typed` was said.
    pub(super) fn find_words(
        &self,
        typed: String,
    ) -> impl Future<Output = Vec<Found>> + use<> + 'static {
        let words = self.kept.as_ref().map(|kept| &kept.words);
        let words = words.map(|words| (words.texts.clone(), words.places.clone()));
        async move {
            let Some((texts, places)) = words else {
                return Vec::new();
            };
            // Titles are found all the same.
            texts.find(&typed, &places).await.unwrap_or_default()
        }
    }

    /// Open a chat at one of its turns.
    pub fn open_session_at(
        &mut self,
        id: SharedString,
        turn: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_session(id.clone(), window, cx);
        if let Some(thread) = self.threads.get(&id).cloned() {
            thread.update(cx, |view, cx| {
                view.go_to_turn(turn, cx);
                view.focus_composer(window, cx);
            });
        }
    }

    /// Find in the chat on screen.
    pub(super) fn on_find(&mut self, _: &FindInChat, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(thread) = self.shown_thread().cloned() {
            thread.update(cx, |view, cx| view.open_find(window, cx));
        }
    }
}
