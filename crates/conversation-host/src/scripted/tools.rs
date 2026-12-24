// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tool calls a scripted reply makes before it answers, written as the
//! engine writes them: `tool.call`, then `tool.result` at once, or first an
//! `approval.request` that waits for [`decide`](crate::ConversationHost::decide)
//! or stop.

use super::Inner;
use crate::HostError;
use conversation_model::schema::{
    ApprovalDecision, ApprovalId, ApprovalRequest, ApprovalRule, Basis, Block, CallId, Confirm,
    Decider, DeciderScope, Decision, DisplayOutcome, Effect, ErrorInfo, Event, SessionId, ToolCall,
    ToolKind, ToolOutcome, ToolResult, Value,
};

/// One tool call a scripted reply makes before its answer, in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScriptedTool {
    /// The tool's name.
    pub tool: String,
    /// Its input.
    pub input: Value,
    /// Its declared effects.
    pub effects: Vec<Effect>,
    /// What it returns.
    pub output: String,
    /// Fail with `output` as the readable error.
    pub fails: bool,
    /// Ask the person first, with this summary.
    pub approval: Option<String>,
    /// Put this question to the person, and return their answer.
    pub question: Option<super::ask::ScriptedQuestion>,
    /// A tool-kit approval: what it touches, what it shows, whether it can
    /// be undone and the longest it may be remembered.
    pub kit: Option<ScriptedKit>,
    /// A document the call writes, as a new artifact or a new version;
    /// only when it runs without asking.
    pub artifact: Option<super::artifacts::ScriptedArtifact>,
    /// It is one of the app's own tools: it waits for the app's result.
    pub client: bool,
    /// It shows a component: a display call, whose result says how the
    /// host took it.
    pub display: Option<DisplayOutcome>,
    /// How the person is asked to confirm it, when it asks.
    pub confirm: Option<Confirm>,
    /// More calls to the same tool that one approval covers with it, in
    /// order, when it asks.
    pub batch: Vec<ScriptedTool>,
    /// Its input as the model writes it, piece by piece, streamed before
    /// the call is recorded.
    pub stream: Vec<String>,
}

/// What a tool-kit approval carries besides its summary.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScriptedKit {
    /// The linked folder or site, as the person sees it.
    pub scope: String,
    /// Labelled values to show whole.
    pub preview: Vec<(String, String)>,
    /// Whether it can be undone.
    pub reversible: bool,
    /// The longest the answer may be remembered.
    pub remember: Option<Remember>,
}

impl ScriptedTool {
    /// A call that runs without asking and returns `output`.
    pub fn new(tool: impl Into<String>, input: Value, output: impl Into<String>) -> Self {
        Self {
            tool: tool.into(),
            input,
            output: output.into(),
            ..Self::default()
        }
    }

    /// The call acts outward, so the host asks the person first, with
    /// `summary` as what will happen.
    pub fn asking(mut self, summary: impl Into<String>) -> Self {
        self.effects = vec![Effect::ActsOutward];
        self.approval = Some(summary.into());
        self
    }

    /// The call is a tool kit's: it asks with a scope, a preview, whether
    /// it can be undone and how long the answer may be remembered.
    pub fn kit(mut self, kit: ScriptedKit) -> Self {
        self.kit = Some(kit);
        self
    }

    /// The call writes `artifact` before it returns. Only a call that runs
    /// without asking writes one.
    pub fn writes(mut self, artifact: super::artifacts::ScriptedArtifact) -> Self {
        self.artifact = Some(artifact);
        self
    }

    /// The call fails, with `output` as the reason.
    pub fn failing(mut self) -> Self {
        self.fails = true;
        self
    }
}

/// A call that waits for the person.
pub(super) struct Waiting {
    /// The approval it waits on, or none for a question.
    pub(super) approval: Option<ApprovalId>,
    /// The question it waits on.
    pub(super) question: Option<conversation_model::schema::QuestionId>,
    pub(super) call: CallId,
    pub(super) tool: ScriptedTool,
}

use conversation_model::schema::access::{PreviewItem, Scope};
use conversation_model::schema::{Remember, ScopeKind};

const DENIED: &str = "The person denied this action.";
const STOPPED: &str = "The turn was stopped before this was approved.";

impl Inner {
    /// Make the open reply's next tool call. Returns whether there was one
    /// to make, or one still waits.
    pub(super) fn write_tool(&mut self, id: &SessionId) -> bool {
        let Some(open) = self.sessions.get_mut(id).and_then(|s| s.open.as_mut()) else {
            return false;
        };
        if open.waiting.is_some() {
            return true;
        }
        if self.stream_input(id) {
            return true;
        }
        let Some(open) = self.sessions.get_mut(id).and_then(|s| s.open.as_mut()) else {
            return false;
        };
        let Some(tool) = open.tools.pop_front() else {
            return false;
        };
        let (turn, step) = (open.turn.clone(), open.step.clone());
        let call = match self.streaming.remove(id) {
            Some(call) => call,
            None => self.mint_call(),
        };
        let event = Event::ToolCall(ToolCall {
            call: call.clone(),
            tool: tool.tool.clone(),
            kind: if tool.client {
                ToolKind::Client
            } else if tool.display.is_some() {
                ToolKind::Display
            } else {
                ToolKind::Engine
            },
            input: tool.input.clone(),
            input_raw: None,
            effects: tool.effects.clone(),
            batch: None,
            child: None,
        });
        self.emit(id, Some(&turn), Some(&step), event);
        if tool.question.is_some() {
            self.ask(id, call, tool);
            return true;
        }
        if tool.client {
            self.wait_for_app(id, call, tool);
            return true;
        }
        let Some(summary) = tool.approval.clone() else {
            if let Some(artifact) = &tool.artifact {
                self.write_artifact(id, &turn, &step, &call, artifact);
            }
            let result = result(&call, &tool, None);
            self.emit(id, Some(&turn), Some(&step), result);
            return true;
        };
        self.next_call += 1;
        let approval = ApprovalId::new(format!("apv_{:04}", self.next_call));
        let calls = self.write_batch(id, &call, &tool, &approval);
        let request = Event::ApprovalRequest(ApprovalRequest {
            approval: approval.clone(),
            call: Some(call.clone()),
            summary,
            rule: ApprovalRule::ActsOutward,
            effects: tool.effects.clone(),
            expires_at: None,
            scope: tool.kit.as_ref().map(|kit| Scope {
                kind: ScopeKind::Folder,
                id: kit.scope.clone(),
                label: kit.scope.clone(),
            }),
            preview: tool
                .kit
                .iter()
                .flat_map(|kit| kit.preview.iter())
                .map(|(label, value)| PreviewItem {
                    label: label.clone(),
                    value: value.clone(),
                })
                .collect(),
            reversible: tool.kit.as_ref().map(|kit| kit.reversible),
            remember: tool.kit.as_ref().and_then(|kit| kit.remember.clone()),
            confirm: tool.confirm.clone(),
            calls,
        });
        self.emit(id, Some(&turn), Some(&step), request);
        if let Some(open) = self.sessions.get_mut(id).and_then(|s| s.open.as_mut()) {
            open.waiting = Some(Waiting {
                approval: Some(approval),
                question: None,
                call,
                tool,
            });
        }
        true
    }

    /// Whether a session's open reply waits for the person.
    pub(super) fn waits(&self, id: &SessionId) -> bool {
        self.sessions
            .get(id)
            .and_then(|s| s.open.as_ref())
            .is_some_and(|open| open.waiting.is_some())
    }

    /// The person answered: allow runs the call, anything else denies it.
    pub(super) fn decide(
        &mut self,
        id: &SessionId,
        approval: &ApprovalId,
        decision: Decision,
    ) -> Result<(), HostError> {
        self.decide_with(id, approval, decision, None)
    }

    /// The person answered, and said how long an allow may stand.
    pub(super) fn decide_with(
        &mut self,
        id: &SessionId,
        approval: &ApprovalId,
        decision: Decision,
        remember: Option<Remember>,
    ) -> Result<(), HostError> {
        if let Some(error) = self.refuse_answer.take() {
            return Err(error);
        }
        let open = self.session(id)?.open.as_mut();
        let Some(open) = open.filter(|o| {
            o.waiting
                .as_ref()
                .is_some_and(|w| w.approval.as_ref() == Some(approval))
        }) else {
            return Err(HostError::new("not_found", "No such approval waits."));
        };
        let Some(waiting) = open.waiting.take() else {
            return Ok(());
        };
        let (turn, step) = (open.turn.clone(), open.step.clone());
        let allow = decision == Decision::Allow;
        let Some(approval) = waiting.approval.clone() else {
            return Ok(());
        };
        let decided = Event::ApprovalDecision(ApprovalDecision {
            approval: approval.clone(),
            decision: if allow {
                Decision::Allow
            } else {
                Decision::Deny
            },
            basis: Basis::User,
            by: Decider {
                scope: DeciderScope::App,
                app: None,
            },
            answer: None,
            reason: None,
            remember: remember.filter(|_| allow),
        });
        self.emit(id, Some(&turn), Some(&step), decided);
        let outcome = (!allow).then_some((ToolOutcome::Denied, DENIED));
        let result = result(&waiting.call, &waiting.tool, outcome.clone());
        self.emit(id, Some(&turn), Some(&step), result);
        self.end_batch(id, &turn, &step, &approval, outcome);
        Ok(())
    }

    /// Stop while a call waits: the host denies it as cancelled, and
    /// every call of its batch with it.
    pub(super) fn cancel_waiting(&mut self, id: &SessionId, open: &mut super::Open) {
        // A call still being written is never recorded.
        self.streaming.remove(id);
        let Some(waiting) = open.waiting.take() else {
            return;
        };
        let (turn, step) = (Some(&open.turn), Some(&open.step));
        let mut batch = Vec::new();
        if let Some(approval) = waiting.approval.clone() {
            batch = self.batches.remove(&approval).unwrap_or_default();
            let decided = Event::ApprovalDecision(ApprovalDecision {
                approval,
                decision: Decision::Deny,
                basis: Basis::Cancelled,
                by: Decider {
                    scope: DeciderScope::Host,
                    app: None,
                },
                answer: None,
                reason: None,
                remember: None,
            });
            self.emit(id, turn, step, decided);
        }
        let outcome = Some((ToolOutcome::Cancelled, STOPPED));
        self.emit(
            id,
            turn,
            step,
            result(&waiting.call, &waiting.tool, outcome.clone()),
        );
        for (call, tool) in batch {
            self.emit(id, turn, step, result(&call, &tool, outcome.clone()));
        }
    }
}

/// A call's result: what the tool returns, its failure, or `ended` (a
/// denial or a stop) with the reason the model is told.
pub(super) fn result(
    call: &CallId,
    tool: &ScriptedTool,
    ended: Option<(ToolOutcome, &str)>,
) -> Event {
    let (outcome, text, error) = match ended {
        Some((outcome, reason)) => (outcome, reason.to_owned(), None),
        None if tool.fails => (
            ToolOutcome::Error,
            tool.output.clone(),
            Some(ErrorInfo::new("tool.error", tool.output.clone())),
        ),
        None => (ToolOutcome::Ok, tool.output.clone(), None),
    };
    // Only a display call that ran says how its component was taken.
    let display = tool.display.clone().filter(|_| outcome == ToolOutcome::Ok);
    Event::ToolResult(ToolResult {
        call: call.clone(),
        outcome,
        content: vec![Block::text(text)],
        error,
        truncated: None,
        duration_ms: Some(120),
        display,
        meta: None,
    })
}
