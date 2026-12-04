// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! What a worker reports during a turn, in this crate's own types. The
//! engine maps each [`WorkerEvent`] to a harness event; nothing here depends
//! on the harness, and nothing outside this crate sees protocol types.

use agent_client_protocol::v1::schema as acp;

/// What kind of work a tool call does, as the worker labels it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolKind {
    Read,
    Edit,
    Delete,
    Move,
    Search,
    Execute,
    Think,
    Fetch,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolStatus {
    Pending,
    InProgress,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepStatus {
    Pending,
    InProgress,
    Completed,
}

/// One entry of the worker's plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanStep {
    pub content: String,
    pub status: StepStatus,
}

/// Why a turn ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    EndTurn,
    MaxTokens,
    MaxTurnRequests,
    Refusal,
    Cancelled,
    /// A reason this crate does not know.
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerEvent {
    /// A piece of the worker's answer.
    Text(String),
    /// A piece of the worker's reasoning.
    Thought(String),
    ToolStarted {
        id: String,
        title: String,
        kind: ToolKind,
        status: ToolStatus,
    },
    /// Only the fields that changed are set.
    ToolUpdated {
        id: String,
        title: Option<String>,
        status: Option<ToolStatus>,
    },
    /// The whole plan, replacing any earlier one.
    Plan(Vec<PlanStep>),
    /// The worker asked the host for a file or a terminal; it was refused,
    /// because the worker does that work inside its cell.
    Refused {
        method: String,
    },
    Stopped(StopReason),
}

/// Where a worker's events go. Called in wire order, on the connection's
/// dispatch loop, so it must not block.
pub trait WorkerSink: Send + Sync + 'static {
    fn event(&self, event: WorkerEvent);
}

fn text(block: &acp::ContentBlock) -> Option<String> {
    match block {
        acp::ContentBlock::Text(t) => Some(t.text.clone()),
        _ => None,
    }
}

fn kind(k: acp::ToolKind) -> ToolKind {
    match k {
        acp::ToolKind::Read => ToolKind::Read,
        acp::ToolKind::Edit => ToolKind::Edit,
        acp::ToolKind::Delete => ToolKind::Delete,
        acp::ToolKind::Move => ToolKind::Move,
        acp::ToolKind::Search => ToolKind::Search,
        acp::ToolKind::Execute => ToolKind::Execute,
        acp::ToolKind::Think => ToolKind::Think,
        acp::ToolKind::Fetch => ToolKind::Fetch,
        _ => ToolKind::Other,
    }
}

fn status(s: acp::ToolCallStatus) -> ToolStatus {
    match s {
        acp::ToolCallStatus::Pending => ToolStatus::Pending,
        acp::ToolCallStatus::InProgress => ToolStatus::InProgress,
        acp::ToolCallStatus::Completed => ToolStatus::Completed,
        acp::ToolCallStatus::Failed => ToolStatus::Failed,
        _ => ToolStatus::Pending,
    }
}

fn step(e: &acp::PlanEntry) -> PlanStep {
    PlanStep {
        content: e.content.clone(),
        status: match e.status {
            acp::PlanEntryStatus::InProgress => StepStatus::InProgress,
            acp::PlanEntryStatus::Completed => StepStatus::Completed,
            _ => StepStatus::Pending,
        },
    }
}

/// The event for one session update, if it is one the engine shows.
pub(crate) fn from_update(update: &acp::SessionUpdate) -> Option<WorkerEvent> {
    match update {
        acp::SessionUpdate::AgentMessageChunk(c) => text(&c.content).map(WorkerEvent::Text),
        acp::SessionUpdate::AgentThoughtChunk(c) => text(&c.content).map(WorkerEvent::Thought),
        acp::SessionUpdate::ToolCall(t) => Some(WorkerEvent::ToolStarted {
            id: t.tool_call_id.0.to_string(),
            title: t.title.clone(),
            kind: kind(t.kind),
            status: status(t.status),
        }),
        acp::SessionUpdate::ToolCallUpdate(u) => Some(WorkerEvent::ToolUpdated {
            id: u.tool_call_id.0.to_string(),
            title: u.fields.title.clone(),
            status: u.fields.status.map(status),
        }),
        acp::SessionUpdate::Plan(p) => {
            Some(WorkerEvent::Plan(p.entries.iter().map(step).collect()))
        }
        acp::SessionUpdate::PlanUpdate(p) => match &p.plan {
            acp::PlanUpdateContent::Items(items) => {
                Some(WorkerEvent::Plan(items.entries.iter().map(step).collect()))
            }
            _ => None,
        },
        _ => None,
    }
}

pub(crate) fn stop_reason(r: acp::StopReason) -> StopReason {
    match r {
        acp::StopReason::EndTurn => StopReason::EndTurn,
        acp::StopReason::MaxTokens => StopReason::MaxTokens,
        acp::StopReason::MaxTurnRequests => StopReason::MaxTurnRequests,
        acp::StopReason::Refusal => StopReason::Refusal,
        acp::StopReason::Cancelled => StopReason::Cancelled,
        _ => StopReason::Other,
    }
}
