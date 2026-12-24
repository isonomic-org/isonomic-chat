// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The conversation kit's headless models.
//!
//! [`Thread`] folds one session's durable events and live deltas into turns
//! a view can render: the prompt, the reply as it streams, the tools it used
//! and how the turn ended. [`InputState`] says what the composer offers next.
//!
//! Nothing here knows about a window, a socket or a product. Events reach the
//! model as [`Update`]s from whatever host the binding talks to.
//!
//! The event schema is harness-core's, re-exported as [`schema`]. When the
//! SDK's agents interface ships, it re-exports the same crate.

mod actions;
mod artifacts;
mod asks;
mod catalog;
mod input;
mod instance;
mod models;
mod placement;
mod prompt;
mod thread;
mod tools;
mod turn;
mod versions;
mod writing;
mod written;

pub use actions::ComponentAction;
pub use artifacts::{ArtifactRef, VIEW_MEDIA_TYPE};
pub use asks::{ASK_TOOLS, Ask, AskChoice, AskState, NoAnswer, Reply};
pub use catalog::{
    CATALOG, COMPONENT_RULES, COMPONENTS_LIMIT, CatalogEntry, ComponentKind, FIND_WIDGET, Offer,
    components, instructions,
};
pub use harness_core as schema;
pub use input::InputState;
pub use instance::InstanceState;
pub use models::{Availability, ModelCatalog, ModelOption, display_name};
pub use placement::{Placement, Resolved, Zone, Zones, resolve};
pub use prompt::Prompt;
pub use thread::{TOO_LARGE, Thread};
pub use tools::{Approval, Target, ToolUse, pretty, summary_lines};
pub use turn::{Notice, Turn, TurnState};
pub use versions::{Branch, Path, Slot, newest_first, plan};
pub use writing::{WRITING_MAX, Writing, partial_input};
pub use written::{Sides, written};

use schema::{LiveDelta, SessionEvent};

/// One thing a host reports about a session. Later kinds may be added, so
/// a `match` on it outside this crate needs a `_` arm.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Update {
    /// A durable event, in `seq` order.
    Event(Box<SessionEvent>),
    /// A lossy live delta of a reply in progress.
    Delta(LiveDelta),
    /// The session is gone (purged): nothing more will come. Do not follow
    /// it again.
    Ended,
    /// The events after `after` and before `next` can never be delivered
    /// (too large to send, or malformed) and were passed over; the event at
    /// `next` comes next.
    Gap {
        /// The last `seq` delivered before the gap.
        after: schema::Seq,
        /// The `seq` of the first event after it.
        next: schema::Seq,
    },
}

impl From<SessionEvent> for Update {
    fn from(event: SessionEvent) -> Self {
        Update::Event(Box::new(event))
    }
}

impl From<LiveDelta> for Update {
    fn from(delta: LiveDelta) -> Self {
        Update::Delta(delta)
    }
}
