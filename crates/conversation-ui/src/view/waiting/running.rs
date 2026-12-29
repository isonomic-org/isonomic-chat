// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! When the reply that messages wait for has ended: one seen running here,
//! never one read as history.

use crate::metrics;
use crate::view::ConversationView;
use conversation_model::TurnState;
use conversation_model::schema::SessionId;
use ui::prelude::*;

impl ConversationView {
    /// The session is followed from here on: ask where its history ends.
    pub(in crate::view) fn ask_how_far(&mut self, session: &SessionId, cx: &mut Context<Self>) {
        let Some(kept) = &mut self.unsent_kept else {
            return;
        };
        kept.head = None;
        let (host, session) = (self.host.clone(), session.clone());
        kept._head = Some(cx.spawn(async move |this, cx| {
            for faults in 1..=metrics::FAULTS_IN_A_ROW {
                if let Ok(head) = host.head(&session).await {
                    let _ = this.update(cx, |this, cx| {
                        if let Some(kept) = &mut this.unsent_kept {
                            kept.head = Some(head.seq);
                        }
                        this.mind_the_reply(cx);
                    });
                    return;
                }
                let wait = metrics::reconnect_wait(faults);
                cx.background_executor().timer(wait).await;
            }
        }));
    }

    /// A reply was asked for here, or what was shown is gone.
    pub(in crate::view) fn reply_runs(&mut self, runs: bool) {
        if let Some(kept) = &mut self.unsent_kept {
            kept.running = runs;
        }
    }

    /// What the person asked to send next was to follow a reply that never
    /// began.
    pub(in crate::view) fn ask_none_next(&mut self) {
        if let Some(kept) = &mut self.unsent_kept {
            kept.next = None;
        }
    }

    /// Updates came: see whether a reply that ran has ended. A long log
    /// comes in pieces, and the replies in it ended long ago.
    pub(in crate::view) fn mind_the_reply(&mut self, cx: &mut Context<Self>) {
        let last = self.thread.borrow().last_seq();
        let busy = self.input_state().is_busy();
        let kept = self.unsent_kept.as_mut();
        let Some(kept) = kept.filter(|k| k.head.is_some_and(|head| last >= head)) else {
            return;
        };
        if std::mem::replace(&mut kept.running, busy) && !busy {
            self.reply_ended(cx);
        }
    }

    /// The reply that ran has ended.
    pub(in crate::view) fn reply_ended(&mut self, cx: &mut Context<Self>) {
        if self.thread.borrow().input_state() == conversation_model::InputState::Closed {
            return;
        }
        let ended = {
            let thread = self.thread.borrow();
            thread.turns().last().map(|turn| turn.state.clone())
        };
        let well = matches!(ended, Some(TurnState::Done | TurnState::Refused(_)));
        let asked = self.unsent_kept.as_ref().is_some_and(|k| k.next.is_some());
        if well || asked {
            self.send_next_waiting(cx);
        }
    }
}
