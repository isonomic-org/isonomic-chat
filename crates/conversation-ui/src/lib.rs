// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The conversation kit's bindings to Isonomic UI.
//!
//! [`ConversationView`] is one conversation: its turns in a virtualized list,
//! each reply streaming in as Markdown, and Isonomic UI's prompt composer
//! below, whose send turns into stop while a reply is written. A reply that
//! stopped early offers continue; a finished one can be tried again, and
//! the pager under it switches between its versions. The view talks to the platform only
//! through a [`ConversationHost`](conversation_host::ConversationHost).
//!
//! Beside it, two settings and status screens any app can mount:
//! [`InferenceSettings`] (where models are served from) and [`WorkersView`]
//! (the work a coordinator handed out), and [`AssistantPanel`], a
//! conversation beside an app's own work whose model calls the app's
//! [`ClientTool`]s.
//!
//! The app that mounts it supplies the words ([`ConversationCopy`]) and the
//! preset; the kit carries no product terms.

extern crate ui as gpui;

mod asks;
mod assistant;
mod bindings;
mod contained;
mod copy;
mod drafts;
mod files;
mod gates;
mod inference;
mod map;
mod metrics;
mod permission;
mod plain;
mod preview;
mod reasoning;
mod shelf;
mod spoken;
mod status;
mod tools;
mod turn;
mod view;
mod widgets;
mod workers;
mod written;

pub use asks::{AnswerHandler, AskBinding, AskCard, AskContext, AskRegistry, DrawCard};
pub use assistant::{
    ASSISTANT_ID, AssistantCopy, AssistantEvent, AssistantPanel, ClientChannel, ClientOutcome,
    ClientTool, assistant_part_id,
};
pub use bindings::{SurfaceContext, ToolBinding, ToolRegistry, ToolRow, ToolSurface, surface_id};
pub use copy::ConversationCopy;
pub use drafts::DraftKeeper;
pub use files::{Attachments, FileState, FilesCopy};
pub use gates::{
    ApprovalGate, BatchGate, GateBinding, GateContext, GateRegistry, GateShape, PermissionGate,
    TypedGate,
};
pub use inference::render::INFERENCE_ID;
pub use inference::{
    Check, InferenceCopy, InferenceEvent, InferenceSettings, MODELS_FIELD, NAME_FIELD,
};
pub use map::{MapFrame, Places};
pub use metrics::column_inset;
pub use permission::permission_prompt_id;
pub use preview::{PreviewFrame, PreviewHost};
pub use reasoning::ReasoningDisplay;
pub use shelf::{ArtifactShelf, EditState, ShelfCopy, ShelfEvent, file_name, read_csv};
pub use status::{STATUS_ID, StatusButton};
pub use tools::{
    DecideHandler, approval_card_id, approval_refused_id, detail_button_id, tool_row_id,
};
pub use view::{
    ASK_REFUSED_ID, ASK_TOOLS_DRAWN, ASKS_DRAWN, ConversationEvent, ConversationView, FindCopy,
    Opening, ask_tool_specs, gate_frame_id, preview_id, session_tools, show_preview_id,
};
pub use widgets::{
    BindError, Shown, SortHandler, WidgetBinding, WidgetContext, WidgetProps, WidgetRegistry,
    widget_id,
};
pub use workers::{
    Clock, StartField, WORKERS_ID, WorkerStatus, WorkersCopy, WorkersEvent, WorkersView,
    worker_part_id,
};
pub use written::{WrittenCopy, written};
