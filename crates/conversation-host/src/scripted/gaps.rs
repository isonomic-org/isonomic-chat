// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Events a read of the log passes over, as a host does with an event it
//! can never deliver (too large to send, or malformed).

use super::{ScriptedHost, Session};
use conversation_model::Update;
use conversation_model::schema::{Seq, SessionId};

impl ScriptedHost {
    /// Pass over the event at `seq` whenever `session`'s log is read from
    /// before it: the read reports a gap in its place and goes on. Events
    /// already sent live are not affected.
    pub fn pass_over(&self, session: &SessionId, seq: Seq) {
        if let Some(state) = self.inner.borrow_mut().sessions.get_mut(session) {
            state.passed_over.insert(seq);
        }
    }
}

/// The updates a read of the log after `from` delivers: every event but
/// those passed over, with a gap in their place (one running past the end
/// of the log, when they are the last).
pub(super) fn replay(state: &Session, from: Seq) -> Vec<Update> {
    let mut updates = Vec::new();
    let (mut after, mut skipped) = (from, false);
    for event in state.log.iter().filter(|e| e.seq > from) {
        if state.passed_over.contains(&event.seq) {
            skipped = true;
            continue;
        }
        if skipped {
            let next = event.seq;
            updates.push(Update::Gap { after, next });
            skipped = false;
        }
        after = event.seq;
        updates.push(Update::from(event.clone()));
    }
    // Passed over at the end of the log: the gap runs to its end.
    if skipped && let Some(last) = state.log.last() {
        let next = last.seq + 1;
        updates.push(Update::Gap { after, next });
    }
    updates
}
