// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Events the host passed over. The turn they fell in is marked incomplete
//! instead of looking finished; a lost `turn.start` or `turn.end` is made up
//! for by the events after it, so the composer never stays busy for good.

use super::Thread;
use crate::schema::{Block, Cause, Event, Seq, SessionEvent, StepId};
use crate::turn::TurnState;

impl Thread {
    /// The events before `next` were passed over. The turn open at that
    /// point (if any) is marked incomplete, and following again starts after
    /// the gap rather than meet it again.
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
    /// passed over, so the turn starts here, marked incomplete.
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
        self.start_turn(Some(id.clone()), &Cause::User, event.seq);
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
            turn.live.clear();
            turn.live_reasoning.clear();
            turn.retrying = None;
            turn.continuing = false;
            turn.state = TurnState::Done;
            self.touch_last();
        }
    }

    /// A step ends after a gap with its reply never committed: its
    /// `assistant` event may have been passed over, so the text that
    /// streamed for it stays on show (display only) instead of vanishing.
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
