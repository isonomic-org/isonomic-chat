// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Following a session: its updates folded into the thread as they come,
//! and followed again when the stream ends.

use super::{ConversationEvent, ConversationView};
use conversation_host::HostError;
use conversation_model::schema::SessionId;
use conversation_model::{InputState, Update};
use futures::StreamExt as _;
use ui::prelude::*;

impl ConversationView {
    /// Follow the session's updates from the last `seq` seen. When the
    /// stream ends, follow again from there after a short wait that grows
    /// with each try, so nothing is missed and nothing is shown twice.
    pub(super) fn follow(&mut self, session: SessionId, cx: &mut Context<Self>) {
        // Offer the app's tools first, so a call left open when the app
        // went away can be answered again, and the first send has them.
        self.serve(&session);
        self.place_unsent(session.as_str(), cx);
        self.ask_how_far(&session, cx);
        let from = self.thread.borrow().last_seq();
        let subscribe = self.host.subscribe(&session, from);
        let wait = crate::metrics::reconnect_wait(self.reconnects);
        self._follow = Some(cx.spawn(async move |this, cx| {
            match subscribe.await {
                Ok(updates) => {
                    let _ = this.update(cx, |this, cx| this.connected(cx));
                    // Whatever already waits is folded in together: a long
                    // session opens in a few steps, not one per event.
                    let mut updates = updates.ready_chunks(crate::metrics::UPDATE_BATCH);
                    while let Some(batch) = updates.next().await {
                        if this.update(cx, |this, cx| this.apply(batch, cx)).is_err() {
                            return;
                        }
                    }
                }
                // A dropped connection or a call that went unanswered is
                // tried again, and `internal` a few times: an engine that
                // is stopping says it, and so does one that cannot read the
                // session. Any other refusal is final.
                Err(error) => {
                    let ended = this.update(cx, |this, cx| {
                        let again = this.tries_again(&error);
                        if !again {
                            this.reconnecting = false;
                            (this.reconnects, this.faults) = (0, 0);
                            this.refused(error, cx);
                            cx.notify();
                        }
                        !again
                    });
                    if ended.unwrap_or(true) {
                        return;
                    }
                }
            }
            let again = this.update(cx, |this, cx| this.lost(cx)).unwrap_or(false);
            if !again {
                return;
            }
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |this, cx| this.follow(session, cx));
        }));
    }

    /// Stop following: the app keeps this view out of sight for now. The
    /// desk stops reading the session too, so neither holds one of the
    /// engine's subscriptions for it. Open the session again to show it.
    pub fn rest(&mut self) {
        self._follow = None;
        for session in std::mem::take(&mut self.served) {
            self.desk.rest(&session);
        }
    }

    /// Open `session` on the desk, and note it, so it rests with the view.
    pub(super) fn serve(&mut self, session: &SessionId) {
        self.desk.open(session);
        if !self.served.contains(session) {
            self.served.push(session.clone());
        }
    }

    /// Whether nothing in this view would be lost if it rested: its log is
    /// read, no turn runs, nothing waits for the person or to be sent, the
    /// composer is empty, and the desk has no request on its way.
    pub fn may_rest(&self, cx: &ui::App) -> bool {
        let files = self.files().map(|files| files.read(cx).files().len());
        self.loaded
            && !self.load_failed()
            && self
                .served
                .iter()
                .all(|session| self.desk.may_rest(session))
            && self.waiting().is_empty()
            && self.queued.is_none()
            && !self.input_state().is_busy()
            && self.open_ask().is_none()
            && self
                .thread()
                .turns()
                .last()
                .and_then(|turn| turn.pending_approval())
                .is_none()
            && self.composer_text(cx).is_empty()
            && files.unwrap_or(0) == 0
    }

    /// Whether to follow again after this refusal.
    fn tries_again(&mut self, error: &HostError) -> bool {
        match error.code.as_str() {
            "disconnected" | "timed_out" => {
                self.faults = 0;
                true
            }
            "internal" => {
                self.faults += 1;
                self.faults <= crate::metrics::FAULTS_IN_A_ROW
            }
            _ => false,
        }
    }

    fn connected(&mut self, cx: &mut Context<Self>) {
        self.faults = 0;
        if self.reconnecting {
            self.reconnecting = false;
            self.reconnects = 0;
            cx.notify();
        }
    }

    /// The stream ended. Follow again unless the session is closed (failed,
    /// or purged: `Update::Ended` closes it).
    fn lost(&mut self, cx: &mut Context<Self>) -> bool {
        if self.thread.borrow().input_state() == InputState::Closed {
            return false;
        }
        self.reconnecting = true;
        self.reconnects = self.reconnects.saturating_add(1);
        cx.notify();
        true
    }

    /// Fold updates in and re-render only what moved: the row that was
    /// last before them, and every row after it.
    fn apply(&mut self, updates: Vec<Update>, cx: &mut Context<Self>) {
        let first = self.thread.borrow().turns().len().saturating_sub(1);
        let last = |this: &Self| this.thread.borrow().turns().last().map(|t| t.state.clone());
        let was_open = last(self).is_some_and(|state| state.is_open());
        {
            let mut thread = self.thread.borrow_mut();
            for update in &updates {
                thread.apply(update);
            }
        }
        if self.queued.is_some() {
            self.flush_queued(cx);
        }
        self.mind_the_reply(cx);
        let title = self.thread.borrow().title().map(str::to_owned);
        if title.is_some() && title != self.title {
            self.title = title.clone();
            cx.emit(ConversationEvent::TitleChanged(
                title.unwrap_or_default().into(),
            ));
        }
        if let Some(state) = last(self).filter(|state| was_open && !state.is_open()) {
            let title = self.title.clone().map(ui::SharedString::from);
            cx.emit(ConversationEvent::TurnEnded(state, title));
        }
        self.rows_changed_from(first, cx);
    }
}
