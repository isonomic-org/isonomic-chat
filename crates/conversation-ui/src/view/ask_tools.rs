// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The app's ask tools: which the kit draws, and offering them to every
//! session the view follows. Each is drawn by its binding in the view's
//! [`AskRegistry`](crate::AskRegistry).

use super::ConversationView;
use std::rc::Rc;
use ui::prelude::*;

/// The ask tools the kit draws with their own components.
pub const ASK_TOOLS_DRAWN: [&str; 6] = [
    "ask_form",
    "ask_decisions",
    "ask_time_slot",
    "ask_period",
    "ask_amount",
    "ask_review",
];

/// The specs of the ask tools the kit draws, as the engine defines them,
/// for [`ConversationView::set_ask_tools`].
pub fn ask_tool_specs() -> Vec<conversation_model::schema::ToolSpec> {
    crate::AskRegistry::standard().specs()
}

impl ConversationView {
    /// The app's ask tools (from the SDK's ask specs), offered to every
    /// session this view follows. Without them the model can only ask in
    /// words.
    pub fn set_ask_tools(
        &mut self,
        specs: Vec<conversation_model::schema::ToolSpec>,
        cx: &mut Context<Self>,
    ) {
        self.ask_tools = specs;
        if let Some(session) = self.session() {
            self.register_ask_tools(&session, cx);
        }
    }

    pub(super) fn register_ask_tools(
        &mut self,
        session: &conversation_model::schema::SessionId,
        cx: &mut Context<Self>,
    ) {
        if self.ask_tools.is_empty() {
            return;
        }
        let request = self.host.register_tools(session, self.ask_tools.clone());
        // A host that does not take them (a profile without ask widgets,
        // say) leaves the model asking in words: nothing for the person
        // to act on, so nothing is shown.
        self.spawn_request(cx, async move |_, _| {
            let _ = request.await;
        });
    }

    /// Draw the app's ask tools with these bindings instead of the kit's.
    /// An ask no binding reads shows the question card.
    pub fn set_ask_registry(&mut self, asks: crate::AskRegistry, cx: &mut Context<Self>) {
        self.asks = Rc::new(asks);
        self.ask_card = None;
        cx.notify();
    }
}
