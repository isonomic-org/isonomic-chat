// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The client side of the app's tools: registering them in a session,
//! handing each call to its tool once, and sending the answer back.

use super::{AssistantEvent, AssistantPanel, ClientOutcome, ClientTool};
use conversation_model::schema::{ErrorInfo, SessionId, ToolKind};
use conversation_model::{ToolUse, Turn};
use futures::FutureExt as _;
use futures::future::LocalBoxFuture;
use std::rc::Rc;
use ui::prelude::*;

use crate::{ConversationCopy, ToolBinding, ToolRegistry, ToolRow};

/// The error code of a call to a tool the app does not have.
const UNKNOWN_TOOL: &str = "tool.unknown";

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

/// The built-in tools' rows, and the app's client tools' own.
pub(super) fn rows(tools: &[Rc<dyn ClientTool>]) -> ToolRegistry {
    tools.iter().fold(ToolRegistry::standard(), |rows, tool| {
        rows.with(Row(tool.clone()))
    })
}

/// Whether a client call may run now. A call that declares effects, or
/// whose tool does, runs only once an approval for it was allowed; one
/// whose approval waits or was refused does not.
fn may_run(turn: &Turn, call: &ToolUse, tool: Option<&Rc<dyn ClientTool>>) -> bool {
    match turn.approval_for(&call.call) {
        Some(approval) => approval.allowed(),
        None => call.effects.is_empty() && tool.is_none_or(|tool| tool.spec().effects.is_empty()),
    }
}

impl AssistantPanel {
    fn tool(&self, name: &str) -> Option<Rc<dyn ClientTool>> {
        self.tools.iter().find(|tool| tool.name() == name).cloned()
    }

    /// Offer the app's tools in `session`, once per session.
    pub(super) fn register(&mut self, session: SessionId, cx: &mut Context<Self>) {
        if self.registered.as_ref() == Some(&session) || self.tools.is_empty() {
            return;
        }
        self.registered = Some(session.clone());
        let specs = self.tools.iter().map(|tool| tool.spec()).collect();
        let request = self.channel.register(&session, specs);
        self._register = Some(cx.spawn(async move |this, cx| {
            if let Err(error) = request.await {
                let _ = this.update(cx, |_, cx| {
                    cx.emit(AssistantEvent::ClientError(error.message.into()))
                });
            }
        }));
    }

    /// Hand each client call of the open turn that may run, and has not
    /// yet, to its tool.
    pub(super) fn dispatch(&mut self, cx: &mut Context<Self>) {
        let (session, ready) = {
            let view = self.view.read(cx);
            let Some(session) = view.session() else {
                return;
            };
            let thread = view.thread();
            // Only the open turn's calls can still be answered; a fork's
            // shared turns belong to the session it came from.
            let Some(turn) = thread.turns().last().filter(|t| t.state.is_open()) else {
                return;
            };
            let ready: Vec<ToolUse> = turn
                .tools
                .iter()
                .filter(|call| call.kind == ToolKind::Client && call.outcome.is_none())
                .filter(|call| !self.handled.contains(&call.call))
                .filter(|call| may_run(turn, call, self.tool(&call.tool).as_ref()))
                .cloned()
                .collect();
            (session, ready)
        };
        for call in ready {
            self.run(session.clone(), call, cx);
        }
    }

    fn run(&mut self, session: SessionId, call: ToolUse, cx: &mut Context<Self>) {
        self.handled.insert(call.call.clone());
        let work: LocalBoxFuture<'static, ClientOutcome> = match self.tool(&call.tool) {
            Some(tool) => tool.run(&call),
            None => {
                let error = ErrorInfo::new(UNKNOWN_TOOL, self.copy.unknown_tool.to_string());
                futures::future::ready(Err(error)).boxed_local()
            }
        };
        let channel = self.channel.clone();
        let id = call.call.clone();
        let task = cx.spawn(async move |this, cx| {
            let outcome = work.await;
            let sent = channel.result(&session, &id, outcome).await;
            let _ = this.update(cx, |this, cx| {
                this.tasks.remove(&id);
                if let Err(error) = sent {
                    cx.emit(AssistantEvent::ClientError(error.message.into()));
                }
                cx.notify();
            });
        });
        self.tasks.insert(call.call, task);
    }
}
