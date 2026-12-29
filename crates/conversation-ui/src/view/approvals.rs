// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The person's answer to an approval a reply waits on.

use super::ConversationView;
use conversation_model::schema::{ApprovalId, Decision, Remember};
use ui::SharedString;
use ui::prelude::*;

/// An approval whose last answer did not go, and why.
pub(crate) type RefusedDecision = (ApprovalId, SharedString);

impl ConversationView {
    /// Answer an approval the session waits on. Only a clear allow allows.
    /// The card stays, busy, until the host records the answer; if the
    /// answer cannot be sent, the card asks again, says why, and the error
    /// is reported. It is never sent again by itself.
    pub fn decide(&mut self, approval: ApprovalId, decision: Decision, cx: &mut Context<Self>) {
        self.decide_remembering(approval, decision, None, cx);
    }

    /// Answer an approval and say how long an allow may stand: this chat
    /// (`Session`) or always. Only an allow is remembered.
    pub fn decide_remembering(
        &mut self,
        approval: ApprovalId,
        decision: Decision,
        remember: Option<Remember>,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.session().filter(|_| !self.read_only) else {
            return;
        };
        let pending = self.thread.borrow().turns().last().is_some_and(|turn| {
            turn.state.is_open()
                && turn
                    .approvals
                    .iter()
                    .any(|a| a.id == approval && a.is_pending())
        });
        if !pending || self.deciding.contains(&approval) {
            return;
        }
        let decision = match decision {
            Decision::Allow => Decision::Allow,
            _ => Decision::Deny,
        };
        self.decisions_refused.retain(|(id, _)| id != &approval);
        self.deciding.push(approval.clone());
        self.rows_changed(cx);
        let remember = remember.filter(|_| decision == Decision::Allow);
        let request = self
            .host
            .decide_remembering(&session, &approval, decision, remember);
        let request = self.desk.first(&session, request);
        let loads = self.loads;
        self.spawn_request(cx, async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |this, cx| {
                // Success can arrive before the durable decision. Keep the
                // button disabled until that event replaces the prompt.
                if let Err(error) = result {
                    this.deciding.retain(|id| id != &approval);
                    if this.loads == loads {
                        let reason = crate::inference::fill(
                            &this.copy.answer_refused,
                            "reason",
                            &error.message,
                        );
                        this.decisions_refused.push((approval, reason));
                    }
                    this.refused_during(loads, error, cx);
                }
                this.rows_changed(cx);
            });
        });
    }

    /// Approvals whose answer is on its way.
    pub(super) fn deciding(&self) -> &[ApprovalId] {
        &self.deciding
    }

    /// Approvals whose last answer did not go, each with why.
    pub(super) fn decisions_refused(&self) -> &[RefusedDecision] {
        match self.read_only {
            true => &[],
            false => &self.decisions_refused,
        }
    }

    /// Why the last answer to an approval did not go, if it was refused.
    pub fn decision_refused(&self, approval: &ApprovalId) -> Option<&SharedString> {
        self.decisions_refused
            .iter()
            .find_map(|(id, reason)| (id == approval).then_some(reason))
    }
}
