// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A call's input as it streams in, folded into its turn. Only a delta
//! that names its call and tool is read: one from an older revision
//! names neither, and waits for the recorded call.

use crate::schema::LiveDelta;
use crate::turn::Turn;
use crate::writing::Writing;

/// Fold a `tool_input` delta into its turn. Returns whether what the turn
/// shows changed.
pub(super) fn fold(turn: &mut Turn, delta: &LiveDelta) -> bool {
    let (Some(call), Some(tool)) = (&delta.call, &delta.tool) else {
        return false;
    };
    if turn.tools.iter().any(|recorded| &recorded.call == call) {
        return false;
    }
    let calls = turn.writing.entry(delta.step.clone()).or_default();
    let writing = calls
        .entry(delta.block)
        .or_insert_with(|| Writing::new(call.clone(), tool.clone(), delta.block));
    // Another call at the same place (a retried reply) starts over.
    if &writing.call != call || &writing.tool != tool {
        *writing = Writing::new(call.clone(), tool.clone(), delta.block);
    }
    let changed = writing.push(&delta.text);
    if changed {
        log::debug!(
            target: "conversation_model::writing",
            call = call.as_str(),
            tool = tool.as_str(),
            bytes = writing.raw.len();
            "a call's input reads further"
        );
    }
    changed
}
