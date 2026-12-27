// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The words of every chat, for search: read into Chat's database a moment
//! after the lists of chats arrive, and after each reply.

use conversation_host::found::{Found, Pace, Places, Texts, holds, words as folded};
use conversation_host::{HostError, every_session};
use conversation_model::schema::SessionId;
use conversation_ui::ConversationView;
use futures::FutureExt as _;
use futures::future::LocalBoxFuture;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;
use ui::Entity;
use ui::component::WindowExt as _;
use ui::prelude::*;
use ui::{App, AsyncApp, SharedString, Task, WeakEntity, Window};

use super::ChatShell;
use super::links::has_layers;
use super::reads::may_pass;
use crate::{Backend, FindInChat, metrics};

/// How often a chat that cannot be read now is tried again.
const TRIES: u32 = 6;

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

/// The chats whose words are found: every one that is listed, or that the
/// person archived. They are asked for each time, since another window may
/// have changed them; one deleted is archived by the engine alone.
async fn shown(
    backend: &Backend,
    shell: &WeakEntity<ChatShell>,
    cx: &mut AsyncApp,
) -> Result<Places, HostError> {
    let noted: HashSet<String> = backend.store.archived().await?.into_iter().collect();
    let sessions = every_session(&*backend.host).await?;
    let deleted = shell.read_with(cx, |shell, _| shell.deleted.clone());
    let deleted = deleted.unwrap_or_default();
    let roots = sessions.iter().filter(|entry| {
        let id = entry.id.as_str();
        entry.forked_from.is_none()
            && (!entry.archived || noted.contains(id))
            && !deleted.contains(id)
    });
    let roots: Vec<SessionId> = roots.map(|entry| entry.id.clone()).collect();
    let mut places = Places::new(&roots, &sessions);
    let open = shell.read_with(cx, |shell, cx| {
        let shown = shell.threads.iter().map(|(id, view)| {
            let path = view.read(cx).shown_path()?;
            Some((SessionId(id.to_string()), path))
        });
        shown.flatten().collect::<Vec<_>>()
    });
    for (root, path) in open.unwrap_or_default() {
        places.show(&root, path, &sessions);
    }
    Ok(places)
}

impl ChatShell {
    /// Read the words again when another version of a chat is put on show:
    /// those found are the ones it shows.
    pub(super) fn find_the_version_shown(
        &mut self,
        thread: &Entity<ConversationView>,
        cx: &mut Context<Self>,
    ) {
        let mut before = None;
        let shown = cx.observe(thread, move |this, thread, cx| {
            let path = thread.read(cx).shown_path();
            if path.is_some() && std::mem::replace(&mut before, path.clone()) != path {
                this.read_words(cx);
            }
        });
        self._subscriptions.push(shown);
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
        let (backend, texts) = (backend.clone(), words.texts.clone());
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
                let begun = this.update(cx, |this, _| {
                    let words = this.kept.as_mut().map(|kept| &mut kept.words);
                    words.map(|words| words.again = false)
                });
                if !matches!(begun, Ok(Some(()))) {
                    return;
                }
                let read = async {
                    let places = Rc::new(shown(&backend, &this, cx).await?);
                    let _ = this.update(cx, |this, _| {
                        if let Some(kept) = &mut this.kept {
                            kept.words.places = places.clone();
                        }
                    });
                    let left = texts.catch_up(&places, &pace).await?;
                    // One deleted while it was read, here or in another
                    // window, was perhaps kept after it was forgotten.
                    let places = shown(&backend, &this, cx).await?;
                    texts.forget_others(&places).await.map(|_| left)
                };
                let (left, again) = match read.await {
                    // What was read is found; a chat that cannot be read is
                    // tried a few times, then waits for a change.
                    Ok(left) => {
                        let again = tries < TRIES && left.iter().any(may_pass);
                        (left, again)
                    }
                    Err(error) => {
                        let again = may_pass(&error);
                        (vec![error], again)
                    }
                };
                match left.first() {
                    Some(_) if again => {
                        let wait = metrics::read_again(tries);
                        cx.background_executor().timer(wait).await;
                        tries += 1;
                    }
                    Some(error) => log::warn!(
                        target: "isonomic_chat::found",
                        code = error.code.as_str(), chats = left.len();
                        "the words of some chats could not be kept"
                    ),
                    None => tries = 0,
                }
                let more = this.update(cx, |this, _| {
                    let words = &mut this.kept.as_mut()?.words;
                    words.read |= !again;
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
        let (every, looked_for) = (self.sessions.iter().chain(self.archived()), folded(&typed));
        let titled = every.filter(|chat| holds(&chat.title, &looked_for));
        let titled: HashSet<String> = titled.map(|chat| chat.id.to_string()).collect();
        async move {
            let Some((texts, places)) = words else {
                return Vec::new();
            };
            // Titles are found all the same.
            texts
                .find(&typed, &places, &titled)
                .await
                .unwrap_or_default()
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
        // The keyboard would go behind what is open over the chat.
        if self.is_searching() || (has_layers(window) && window.has_active_dialog(cx)) {
            return;
        }
        if let Some(thread) = self.shown_thread().cloned() {
            thread.update(cx, |view, cx| view.open_find(window, cx));
        }
    }
}
