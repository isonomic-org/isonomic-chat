// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What Chat says of itself to a UI test: the few facts a test would
//! otherwise have to guess from the words on the screen. Nothing a person
//! wrote or was told is in them.

use ui::{App, SharedString};

use super::{ChatShell, Route};

/// Whether Chat can reach what it runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    /// The first list of chats has not come back yet.
    Starting,
    /// The last thing asked was answered.
    Up,
    /// The list could not be read, or the open chat is connecting again.
    Away,
}

/// What a chat waits for the person to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waiting {
    /// Answer a question.
    Answer,
    /// Allow a call or deny it.
    Approval,
}

/// Chat as a UI test sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    /// The open chat's id. None on any other screen.
    pub chat: Option<SharedString>,
    /// Whether the open chat's reply is being written.
    pub streaming: bool,
    /// What the open chat waits for.
    pub waiting: Option<Waiting>,
    /// Whether Chat can reach what it runs on.
    pub link: Link,
    /// The model the open chat was started on, None when the preset's
    /// runs; on any other screen, the one a new chat gets.
    pub model: Option<String>,
}

impl Facts {
    /// The facts by name, in words, for a port that carries text.
    pub fn named(&self) -> [(&'static str, String); 5] {
        let link = match self.link {
            Link::Starting => "starting",
            Link::Up => "up",
            Link::Away => "away",
        };
        let waiting = match self.waiting {
            None => "",
            Some(Waiting::Answer) => "answer",
            Some(Waiting::Approval) => "approval",
        };
        let chat = self.chat.as_ref().map(ToString::to_string);
        [
            ("chat", chat.unwrap_or_default()),
            ("streaming", self.streaming.to_string()),
            ("waiting", waiting.into()),
            ("link", link.into()),
            ("model", self.model.clone().unwrap_or_default()),
        ]
    }
}

impl ChatShell {
    /// What a UI test may ask of Chat as it is now.
    pub fn facts(&self, cx: &App) -> Facts {
        let chat = match &self.route {
            Route::Session(id) => Some(id.clone()),
            _ => None,
        };
        let view = self.shown_thread().map(|view| view.read(cx));
        let waiting = view.and_then(|view| {
            if view.open_ask().is_some() {
                return Some(Waiting::Answer);
            }
            let thread = view.thread();
            let last = thread.turns().last();
            last.and_then(|turn| turn.pending_approval())
                .map(|_| Waiting::Approval)
        });
        let away = self.load_error.is_some() || view.is_some_and(|view| view.is_reconnecting());
        Facts {
            streaming: chat.as_ref().is_some_and(|id| self.is_running(id, cx)),
            waiting,
            link: match (away, self.loaded) {
                (true, _) => Link::Away,
                (false, true) => Link::Up,
                (false, false) => Link::Starting,
            },
            model: match &chat {
                Some(id) => {
                    let open = self.sessions.iter().find(|session| session.id == *id);
                    open.and_then(|session| session.model.clone())
                }
                None => self.model_for_new_chat(),
            },
            chat,
        }
    }
}
