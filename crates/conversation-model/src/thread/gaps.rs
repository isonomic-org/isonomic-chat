// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Events the host passed over. The turn they fell in is marked incomplete
//! instead of looking finished; a lost `turn.start` or `turn.end` is made up
//! for by the events after it, so the composer never stays busy for good.

use super::Thread;
use crate::schema::{Block, Cause, Event, Seq, SessionEvent, StepId};
use crate::turn::TurnState;

impl Thread {
    /// A definitive session refusal may arrive before its log entry.
    /// Close without advancing the durable cursor or replaying the prompt.
    pub fn fail_session(&mut self, reason: &str) {
        self.closed = true;
        self.awaiting_client = false;
        self.revision += 1;
        self.fail_running_turn(Some(reason));
    }

    /// A failed session can leave the last turn without a turn.end.
    /// Keep the prompt and any explicit result. Never resend on closure.
    pub(super) fn fail_running_turn(&mut self, reason: Option<&str>) {
        if let Some(turn) = self.turns.last_mut()
            && turn.state.is_open()
        {
            let reason = reason
                .filter(|text| !text.trim().is_empty())
                .unwrap_or("The session failed.");
            turn.finish(TurnState::Failed(reason.to_owned()));
            self.touch_last();
        }
    }

    /// The events before `next` were passed over. The turn open at that
    /// point (if any) is marked incomplete, and following again starts after
    /// the gap rather than meet it again. A prompt just sent is open too, so
    /// a gap reported only once the next event came may mark it, though
    /// nothing of it was lost.
    pub(super) fn apply_gap(&mut self, next: Seq) {
        let last = next.saturating_sub(1);
        if last <= self.last_seq {
            return;
        }
        self.last_seq = last;
        self.revision += 1;
        self.gapped = true;
        if let Some(turn) = self.turns.last_mut()
            && turn.state.is_open()
        {
            turn.incomplete = true;
            self.touch_last();
        }
    }

    /// An event of a turn not seen yet, after a gap: its `turn.start` was
    /// passed over, so the turn starts here, marked incomplete. A prompt
    /// waiting to be confirmed is taken to be its start; else a turn that
    /// can be continued is taken to be continued, unless the event is a
    /// prompt; else it is a new turn with no prompt yet.
    pub(super) fn start_lost_turn(&mut self, event: &SessionEvent) {
        if !self.gapped || matches!(event.event, Event::TurnStart(_)) {
            return;
        }
        let Some(id) = &event.turn else {
            return;
        };
        if self.turn_index(id).is_some() {
            return;
        }
        let last = self.turns.last().map(|turn| &turn.state);
        let cause = match last {
            Some(TurnState::Sending) => Cause::User,
            Some(state) if state.can_continue() && !matches!(event.event, Event::User(_)) => {
                Cause::Continue
            }
            _ => Cause::Wake,
        };
        self.start_turn(Some(id.clone()), &cause, event.seq);
        if let Some(turn) = self.turns.last_mut() {
            turn.incomplete = true;
        }
    }

    /// A new turn starts while an incomplete one is still open: its
    /// `turn.end` was passed over. It ends here, as done.
    pub(super) fn end_lost_turn(&mut self) {
        let Some(turn) = self.turns.last_mut() else {
            return;
        };
        if turn.incomplete && turn.state == TurnState::Running && !turn.ids.is_empty() {
            turn.finish(TurnState::Done);
            self.touch_last();
        }
    }

    /// A step ends, in a turn a gap fell in, with its reply never
    /// committed: its `assistant` event may have been passed over, so the
    /// text that streamed for it stays on show (display only) instead of
    /// vanishing. This holds for every later step of that turn too, since
    /// which step lost its reply is not known.
    pub(super) fn keep_lost_reply(&mut self, index: usize, step: &StepId) {
        if !self.gapped || self.committed.contains(step) {
            return;
        }
        let turn = &mut self.turns[index];
        let Some(blocks) = turn.live.remove(step) else {
            return;
        };
        let text: String = blocks.into_values().collect();
        if !text.is_empty() {
            let joins = turn.continuing;
            super::commit(turn, &[Block::Text { text }], joins);
        }
    }
}
