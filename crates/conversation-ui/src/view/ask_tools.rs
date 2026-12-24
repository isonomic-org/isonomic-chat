// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tools the app offers in the sessions the view follows: the ask
//! tools, each drawn by its binding in the view's
//! [`AskRegistry`](crate::AskRegistry), and the tools the app runs itself.
//! The view only adds them to its desk ([`SessionTools`]), which offers
//! them all together and runs the calls.

use super::ConversationView;
use conversation_host::{
    AppTool, ClientChannel, ClientOutcome, ConversationHost, SessionTools, Wait,
};
use conversation_model::ToolUse;
use conversation_model::schema::{SessionId, ToolSpec};
use futures::FutureExt as _;
use futures::future::LocalBoxFuture;
use std::rc::Rc;
use ui::prelude::*;
use ui::{App, Task};

use crate::{ClientTool, ConversationCopy, ToolBinding, ToolRow};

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
pub fn ask_tool_specs() -> Vec<ToolSpec> {
    crate::AskRegistry::standard().specs()
}

/// A tool desk for the sessions of `host`, served for as long as the task
/// is kept. An app keeps one for all its sessions and hands it to each view
/// ([`ConversationView::set_session_tools`]), so a session no view shows
/// can still use the app's tools.
pub fn session_tools(
    host: Rc<dyn ConversationHost>,
    channel: Rc<dyn ClientChannel>,
    cx: &mut App,
) -> (SessionTools, Task<()>) {
    let timer = cx.background_executor().clone();
    let wait: Wait = Rc::new(move |time| timer.timer(time).boxed_local());
    let (desk, work) = SessionTools::new(host, channel, wait);
    (desk, cx.spawn(async move |_| work.await))
}

/// A client tool on the desk, without its row.
struct OnDesk(Rc<dyn ClientTool>);

impl AppTool for OnDesk {
    fn spec(&self) -> ToolSpec {
        self.0.spec()
    }

    fn run(&self, _: &SessionId, call: &ToolUse) -> LocalBoxFuture<'static, ClientOutcome> {
        self.0.run(call)
    }
}

/// A client tool's row, through its binding.
struct Row(Rc<dyn ClientTool>);

impl ToolBinding for Row {
    fn name(&self) -> &'static str {
        self.0.name()
    }

    fn row(&self, call: &ToolUse, copy: &ConversationCopy) -> ToolRow {
        self.0.row(call, copy)
    }
}

impl ConversationView {
    /// Use the app's own desk instead of one that lives with this view.
    /// Set it before the tools: they are added to the desk set.
    pub fn set_session_tools(&mut self, desk: SessionTools) {
        self.desk = desk;
        self._desk = None;
        if let Some(session) = self.session() {
            self.desk.open(&session);
        }
    }

    /// The desk that offers the app's tools in the sessions this view
    /// follows.
    pub fn session_tools(&self) -> &SessionTools {
        &self.desk
    }

    /// Tools the app runs itself, added to the desk, each with its row in
    /// the thread.
    pub fn set_client_tools(&mut self, tools: &[Rc<dyn ClientTool>], cx: &mut Context<Self>) {
        let on_desk = tools
            .iter()
            .map(|tool| Rc::new(OnDesk(tool.clone())) as Rc<dyn AppTool>);
        self.desk.add_tools(on_desk);
        let rows = tools.iter().fold((*self.tool_rows).clone(), |rows, tool| {
            rows.with(Row(tool.clone()))
        });
        self.set_tool_rows(rows, cx);
    }

    /// The app's ask tools (from the SDK's ask specs), offered to every
    /// session this view follows. Without them the model can only ask in
    /// words. A host that does not take them (a profile without ask
    /// widgets, say) leaves it at that: nothing for the person to act on,
    /// so nothing is shown.
    pub fn set_ask_tools(&mut self, specs: Vec<ToolSpec>, _: &mut Context<Self>) {
        self.desk.set_asks(specs);
    }

    /// Draw the app's ask tools with these bindings instead of the kit's.
    /// An ask no binding reads shows the question card.
    pub fn set_ask_registry(&mut self, asks: crate::AskRegistry, cx: &mut Context<Self>) {
        self.asks = Rc::new(asks);
        self.ask_card = None;
        cx.notify();
    }
}
