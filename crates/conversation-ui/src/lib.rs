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
//! (the work a coordinator handed out).
//!
//! The app that mounts it supplies the words ([`ConversationCopy`]) and the
//! preset; the kit carries no product terms.

extern crate ui as gpui;

mod bindings;
mod copy;
mod inference;
mod metrics;
mod permission;
mod reasoning;
mod status;
mod tools;
mod turn;
mod view;
mod widgets;
mod workers;

pub use bindings::{ToolBinding, ToolRegistry, ToolRow};
pub use copy::ConversationCopy;
pub use inference::render::INFERENCE_ID;
pub use inference::{
    Check, InferenceCopy, InferenceEvent, InferenceSettings, MODELS_FIELD, NAME_FIELD,
};
pub use permission::permission_prompt_id;
pub use reasoning::ReasoningDisplay;
pub use status::{STATUS_ID, StatusButton};
pub use tools::{approval_card_id, tool_row_id};
pub use view::{ASKS_DRAWN, ConversationEvent, ConversationView};
pub use widgets::{
    BindError, Shown, SortHandler, WidgetBinding, WidgetContext, WidgetProps, WidgetRegistry,
    widget_id,
};
pub use workers::{
    Clock, StartField, WORKERS_ID, WorkersCopy, WorkersEvent, WorkersView, fleet_state,
    worker_part_id,
};
