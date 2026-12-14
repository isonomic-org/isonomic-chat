// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shown components, stricter gates and streamed input on the scripted
//! host, as the engine writes them: a display call whose result says the
//! component was shown; an approval the person confirms by typing, or one
//! that covers several calls at once; and a call's input streamed as
//! `tool_input` deltas, naming the call and its tool, before the call is
//! recorded.

use super::tools::{ScriptedTool, result};
use super::{Inner, ScriptedHost};
use conversation_model::Update;
use conversation_model::schema::{
    ApprovalId, CallId, Confirm, DeltaKind, DisplayOutcome, Event, LiveDelta, Seq, SessionId,
    StepId, ToolCall, ToolKind, ToolOutcome, TurnId, Value,
};

impl ScriptedTool {
    /// A display call of `tool` with this input, which the host shows.
    pub fn display(tool: impl Into<String>, input: Value) -> Self {
        Self {
            tool: tool.into(),
            input,
            output: "Shown.".into(),
            display: Some(DisplayOutcome::Shown),
            ..Self::default()
        }
    }

    /// The call cannot be undone: the person confirms it by typing. Only
    /// a call that asks is confirmed.
    pub fn typed(self) -> Self {
        self.confirming(Confirm::Typed)
    }

    /// The person is asked to confirm the call this way, which may be one
    /// from a newer revision. Only a call that asks is confirmed.
    pub fn confirming(mut self, confirm: Confirm) -> Self {
        self.confirm = Some(confirm);
        self
    }

    /// One approval covers this call and `others`, made right after it in
    /// the same step: all are recorded, then asked about once. Allowed,
    /// each runs in order; denied or stopped, each ends as the first does.
    /// Only a call that asks covers others.
    pub fn batched(mut self, others: Vec<ScriptedTool>) -> Self {
        self.batch = others;
        self
    }

    /// Stream the call's input in pieces of about `size` characters
    /// before it is recorded, one piece a word.
    pub fn streamed(mut self, size: usize) -> Self {
        let text = serde_text(&self.input);
        let chars: Vec<char> = text.chars().collect();
        self.stream = chars
            .chunks(size.max(1))
            .map(|piece| piece.iter().collect())
            .collect();
        self
    }

    /// Stream the call's input as exactly these pieces of text before it
    /// is recorded, one piece a word.
    pub fn streamed_as(mut self, pieces: &[&str]) -> Self {
        self.stream = pieces.iter().map(|piece| (*piece).to_owned()).collect();
        self
    }
}

/// A value as the model writes it: compact JSON.
fn serde_text(value: &Value) -> String {
    conversation_model::pretty(value)
        .lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("")
}

impl ScriptedHost {
    /// The call whose input a session's open reply is streaming now, by
    /// the id it will be recorded with.
    pub fn streaming(&self, session: &SessionId) -> Option<CallId> {
        self.inner.borrow().streaming.get(session).cloned()
    }
}

impl Inner {
    /// A new call id.
    pub(super) fn mint_call(&mut self) -> CallId {
        self.next_call += 1;
        CallId::new(format!("call_{:04}", self.next_call))
    }

    /// Stream the next piece of the open reply's next call's input, if it
    /// has any left. Returns whether a piece went out.
    pub(super) fn stream_input(&mut self, id: &SessionId) -> bool {
        let Some(open) = self.sessions.get_mut(id).and_then(|s| s.open.as_mut()) else {
            return false;
        };
        let Some(tool) = open
            .tools
            .front_mut()
            .filter(|tool| !tool.stream.is_empty())
        else {
            return false;
        };
        let piece = tool.stream.remove(0);
        let name = tool.tool.clone();
        let (turn, step) = (open.turn.clone(), open.step.clone());
        let call = match self.streaming.get(id) {
            Some(call) => call.clone(),
            None => {
                let call = self.mint_call();
                self.streaming.insert(id.clone(), call.clone());
                call
            }
        };
        let Some(session) = self.sessions.get_mut(id) else {
            return false;
        };
        // The call's place in its step: the calls recorded in it so far.
        let block = session
            .log
            .iter()
            .filter(|e| e.step.as_ref() == Some(&step) && matches!(e.event, Event::ToolCall(_)))
            .count() as u32;
        let update = Update::from(LiveDelta {
            session: id.clone(),
            turn,
            step,
            after_seq: session.log.len() as Seq,
            block,
            kind: DeltaKind::ToolInput,
            text: piece,
            call: Some(call),
            tool: Some(name),
        });
        session
            .subscribers
            .retain(|sender| sender.unbounded_send(update.clone()).is_ok());
        true
    }

    /// Record the other calls `approval` covers, right after its first,
    /// and keep them until it is decided. Returns every call it covers, the first first; none for a
    /// call that covers no others.
    pub(super) fn write_batch(
        &mut self,
        id: &SessionId,
        first: &CallId,
        tool: &ScriptedTool,
        approval: &ApprovalId,
    ) -> Vec<CallId> {
        if tool.batch.is_empty() {
            return Vec::new();
        }
        let Some(open) = self.sessions.get(id).and_then(|s| s.open.as_ref()) else {
            return Vec::new();
        };
        let (turn, step) = (open.turn.clone(), open.step.clone());
        let mut calls = vec![first.clone()];
        let mut others = Vec::new();
        for other in &tool.batch {
            let call = self.mint_call();
            let event = Event::ToolCall(ToolCall {
                call: call.clone(),
                tool: other.tool.clone(),
                kind: ToolKind::Engine,
                input: other.input.clone(),
                input_raw: None,
                effects: other.effects.clone(),
                batch: None,
                child: None,
            });
            self.emit(id, Some(&turn), Some(&step), event);
            calls.push(call.clone());
            others.push((call, other.clone()));
        }
        self.batches.insert(approval.clone(), others);
        calls
    }

    /// The person decided a batch: each other call ends as its first did,
    /// in order.
    pub(super) fn end_batch(
        &mut self,
        id: &SessionId,
        turn: &TurnId,
        step: &StepId,
        approval: &ApprovalId,
        ended: Option<(ToolOutcome, &str)>,
    ) {
        for (call, tool) in self.batches.remove(approval).unwrap_or_default() {
            let event = result(&call, &tool, ended.clone());
            self.emit(id, Some(turn), Some(step), event);
        }
    }
}
