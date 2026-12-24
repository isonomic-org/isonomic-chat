// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The one mark at the end of a chat's row: a reply is being written, the
//! chat waits for the person, or a reply came that they have not seen. The
//! window's rail shows how many chats wait.

use conversation_host::SessionEntry;
use conversation_model::schema::SessionId;
use conversation_ui::ConversationView;
use std::collections::HashSet;
use std::rc::Rc;
use ui::component::spinner::Spinner;
use ui::component::{ActiveTheme as _, Sizable as _};
use ui::prelude::*;
use ui::{AnyElement, App, Entity, SharedString, Window, div};

use super::reads::may_pass;
use super::{ChatShell, Route, Waiting};
use crate::copy::{self, archive as words};
use crate::metrics;

/// What a chat's row shows at its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// It waits for an answer or an approval.
    NeedsYou,
    /// A reply is being written.
    Working,
    /// A reply came while another screen was open.
    Unread,
}

/// Told how many chats wait for the person, each time that changes.
pub type OnWaiting = Rc<dyn Fn(usize)>;

/// What the marks are made from.
#[derive(Default)]
pub(super) struct Marks {
    unread: HashSet<SharedString>,
    /// Chats found with a turn open, not followed yet.
    to_wake: Vec<SharedString>,
    /// Whether they were looked for.
    woken: bool,
    /// Chats to look at again with the next list.
    back: Vec<SharedString>,
    waiting: usize,
    on_waiting: Option<OnWaiting>,
}

/// What a conversation waits for the person to do.
pub(super) fn waits_for(view: &ConversationView) -> Option<Waiting> {
    if view.open_ask().is_some() {
        return Some(Waiting::Answer);
    }
    let thread = view.thread();
    let last = thread.turns().last();
    last.and_then(|turn| turn.pending_approval())
        .map(|_| Waiting::Approval)
}

impl ChatShell {
    /// What a chat's row shows, if anything.
    pub fn mark(&self, id: &SharedString, cx: &App) -> Option<Mark> {
        let view = self.threads.get(id).map(|view| view.read(cx));
        if view.is_some_and(|view| waits_for(view).is_some()) {
            return Some(Mark::NeedsYou);
        }
        if self.is_running(id, cx) {
            return Some(Mark::Working);
        }
        self.marks.unread.contains(id).then_some(Mark::Unread)
    }

    /// Tell `told` how many chats wait for the person, now and whenever
    /// that changes.
    pub fn on_waiting(&mut self, told: OnWaiting, cx: &mut Context<Self>) {
        told(self.marks.waiting);
        self.marks.on_waiting = Some(told);
        self.marks_changed(cx);
    }

    /// How many chats wait for the person.
    pub fn waiting(&self) -> usize {
        self.marks.waiting
    }

    /// Follow what a conversation's row shows.
    pub(super) fn mark_from(
        &mut self,
        id: Rc<std::cell::RefCell<SharedString>>,
        thread: &Entity<ConversationView>,
        cx: &mut Context<Self>,
    ) {
        let mut before = None;
        let seen = cx.observe(thread, move |this, _, cx| {
            let id = id.borrow().clone();
            // Deleted, it says nothing any more.
            if !this.threads.contains_key(&id) {
                return;
            }
            let now = this.mark(&id, cx);
            let was = std::mem::replace(&mut before, now);
            if now == was {
                return;
            }
            let ended = matches!(was, Some(Mark::Working | Mark::NeedsYou)) && now.is_none();
            if ended {
                this.read_words(cx);
            }
            if ended && this.route != Route::Session(id.clone()) {
                before = Some(Mark::Unread);
                this.marks.unread.insert(id);
            }
            this.marks_changed(cx);
            cx.notify();
        });
        self._subscriptions.push(seen);
    }

    /// A chat was opened: its reply is seen.
    pub(super) fn mark_seen(&mut self, id: &SharedString) {
        self.marks.unread.remove(id);
    }

    /// Count the chats that wait, and tell the window if it is news.
    pub(super) fn marks_changed(&mut self, cx: &mut Context<Self>) {
        let waits = |id: &SharedString| self.mark(id, cx) == Some(Mark::NeedsYou);
        let waiting = (self.sessions.iter())
            .filter(|chat| waits(&chat.id))
            .count();
        if std::mem::replace(&mut self.marks.waiting, waiting) != waiting
            && let Some(told) = &self.marks.on_waiting
        {
            told(waiting);
        }
    }

    /// Look again whether a chat that came back has a turn open.
    pub(super) fn look_at(&mut self, id: SharedString) {
        self.marks.back.push(id);
    }

    /// Among the sessions listed, find the chats whose last turn is still
    /// open, such as one that waited when Chat was closed: the newest ones
    /// from the first list, and those that came back since.
    pub(super) fn find_open_turns(&mut self, entries: &[SessionEntry], cx: &mut Context<Self>) {
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let first = !std::mem::replace(&mut self.marks.woken, true);
        let back = std::mem::take(&mut self.marks.back);
        if !first && back.is_empty() {
            return;
        }
        let mut recent: Vec<&SessionEntry> = entries.iter().collect();
        recent.sort_by_key(|entry| std::cmp::Reverse(entry.updated_at));
        // A chat goes on in its newest version, but is listed as itself.
        let mut asked: Vec<(SessionId, SharedString)> = Vec::new();
        for entry in recent {
            if asked.len() >= metrics::WOKEN && back.is_empty() {
                break;
            }
            let from = conversation_host::origins(entries, &entry.id);
            let root = SharedString::from(from.last().unwrap_or(&entry.id).0.clone());
            let wanted = (first && asked.len() < metrics::WOKEN) || back.contains(&root);
            if wanted && !asked.iter().any(|(_, chat)| *chat == root) {
                asked.push((entry.id.clone(), root));
            }
        }
        cx.spawn(async move |this, cx| {
            for tries in 0..metrics::LOOKS {
                let heads = asked.iter().map(|(id, _)| backend.host.head(id));
                let heads = futures::future::join_all(heads).await;
                let mut unanswered = Vec::new();
                let shown = this.update(cx, |this, cx| {
                    for (head, asked) in heads.into_iter().zip(asked) {
                        match head {
                            Ok(head) if head.turn_open => this.marks.to_wake.push(asked.1),
                            Err(error) if may_pass(&error) => unanswered.push(asked),
                            _ => {}
                        }
                    }
                    cx.notify();
                });
                if unanswered.is_empty() || shown.is_err() {
                    return;
                }
                asked = unanswered;
                let wait = metrics::read_again(tries);
                cx.background_executor().timer(wait).await;
            }
        })
        .detach();
    }

    /// Follow the chats found so, now that there is a window to do it in.
    pub(super) fn wake(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for id in std::mem::take(&mut self.marks.to_wake) {
            if self.sessions.iter().any(|chat| chat.id == id) {
                self.ensure_thread(&id, window, cx);
            }
        }
    }
}

/// The name of a chat's row, with its mark in words.
pub(super) fn name(mark: Option<Mark>, title: &SharedString) -> SharedString {
    match mark {
        Some(Mark::NeedsYou) => words::needs_you(title).into(),
        Some(Mark::Working) => copy::running(title).into(),
        Some(Mark::Unread) => words::unread(title).into(),
        None => title.clone(),
    }
}

/// The mark, in the box every row's mark sits in.
pub(super) fn render(mark: Mark, cx: &App) -> AnyElement {
    let dot = |id: &'static str, colour| {
        div()
            .id(id)
            .size(metrics::status_dot())
            .rounded_full()
            .bg(colour)
            .into_any_element()
    };
    div()
        .size(metrics::status_box())
        .flex()
        .items_center()
        .justify_center()
        .child(match mark {
            Mark::NeedsYou => dot("needs-you", cx.theme().warning),
            Mark::Unread => dot("unread", cx.theme().foreground),
            Mark::Working => div()
                .id("running")
                .child(Spinner::new().xsmall().color(cx.theme().muted_foreground))
                .into_any_element(),
        })
        .into_any_element()
}
