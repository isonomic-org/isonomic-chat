// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The assistant panel: a conversation an app keeps beside its own work,
//! whose model can call tools the app runs itself (`kind: client`).
//!
//! The panel is a [`ConversationView`] under a small header, with a tool
//! desk of its own ([`SessionTools`]) that every conversation it starts
//! shares: the desk offers the app's tools, runs the calls the model makes
//! and sends the answers back.

mod render;

use conversation_host::{ConversationHost, SessionTools, ToolsEvent};
use conversation_model::ToolUse;
use conversation_model::schema::{CallId, SessionId, ToolSpec};
use futures::StreamExt as _;
use futures::future::LocalBoxFuture;
use std::rc::Rc;
use ui::prelude::*;
use ui::{
    App, Entity, EventEmitter, FocusHandle, Focusable, SharedString, Subscription, Task, Window,
};

use crate::{ConversationCopy, ConversationEvent, ConversationView, ToolBinding};

pub use conversation_host::{ClientChannel, ClientOutcome};
pub use render::{ASSISTANT_ID, assistant_part_id};

/// A tool the app that mounts a conversation runs itself. Its row in the thread
/// comes from its [`ToolBinding`] side.
pub trait ClientTool: ToolBinding {
    /// What the model is told about it. Its kind must be `client`.
    fn spec(&self) -> ToolSpec;
    /// Run one call, on the foreground. A call left without an answer when
    /// the app stopped runs again at the next start, so a tool that writes
    /// keys what it writes on [`ToolUse::call`].
    fn run(&self, call: &ToolUse) -> LocalBoxFuture<'static, ClientOutcome>;
}

/// The words the panel's own parts show; the conversation's are in
/// [`ConversationCopy`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssistantCopy {
    /// The header's title.
    pub title: SharedString,
    /// The button that starts a new conversation.
    pub new_conversation: SharedString,
    /// The button that closes the panel.
    pub close: SharedString,
    /// The error a call to a tool the app does not have gets.
    pub unknown_tool: SharedString,
    /// The words of the conversation inside.
    pub conversation: ConversationCopy,
}

impl Default for AssistantCopy {
    fn default() -> Self {
        Self {
            title: "Assistant".into(),
            new_conversation: "New conversation".into(),
            close: "Close".into(),
            unknown_tool: "This app has no tool by that name.".into(),
            conversation: ConversationCopy::default(),
        }
    }
}

/// What the panel reports to the app that mounts it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssistantEvent {
    /// The person closed the panel.
    Close,
    /// What the conversation inside reported.
    Conversation(ConversationEvent),
    /// The host refused a registration or a tool's answer.
    ClientError(SharedString),
}

/// What a panel is made of.
struct Parts {
    host: Rc<dyn ConversationHost>,
    channel: Rc<dyn ClientChannel>,
    tools: Vec<Rc<dyn ClientTool>>,
    preset: String,
    copy: AssistantCopy,
}

/// A conversation beside the app's work, with the app's client tools.
pub struct AssistantPanel {
    host: Rc<dyn ConversationHost>,
    tools: Rc<Vec<Rc<dyn ClientTool>>>,
    preset: String,
    copy: Rc<AssistantCopy>,
    view: Entity<ConversationView>,
    desk: SessionTools,
    /// The desk's work, and what it reports.
    _desk: [Task<()>; 2],
    focus: FocusHandle,
    _view_events: Subscription,
}

impl EventEmitter<AssistantEvent> for AssistantPanel {}

impl Focusable for AssistantPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl AssistantPanel {
    /// A panel with a new conversation; its first send creates a session
    /// from `preset`.
    pub fn new(
        host: Rc<dyn ConversationHost>,
        channel: Rc<dyn ClientChannel>,
        tools: Vec<Rc<dyn ClientTool>>,
        preset: impl Into<String>,
        copy: AssistantCopy,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let parts = Parts {
            host,
            channel,
            tools,
            preset: preset.into(),
            copy,
        };
        Self::build(parts, None, window, cx)
    }

    /// A panel on an existing session: its tools are registered again and
    /// any client call still unanswered in it runs.
    pub fn open(
        host: Rc<dyn ConversationHost>,
        channel: Rc<dyn ClientChannel>,
        tools: Vec<Rc<dyn ClientTool>>,
        session: SessionId,
        copy: AssistantCopy,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let parts = Parts {
            host,
            channel,
            tools,
            preset: String::new(),
            copy,
        };
        Self::build(parts, Some(session), window, cx)
    }

    fn build(
        parts: Parts,
        session: Option<SessionId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let tools = Rc::new(parts.tools);
        let (desk, serving) = crate::session_tools(parts.host.clone(), parts.channel, cx);
        desk.set_unknown_tool(parts.copy.unknown_tool.to_string());
        let reports = Self::listen(&desk, cx);
        let view = Self::make_view(&parts.host, &parts.preset, &parts.copy, session, window, cx);
        view.update(cx, |view, cx| {
            view.set_session_tools(desk.clone());
            view.set_client_tools(&tools, cx);
        });
        let view_events = Self::watch(&view, window, cx);
        Self {
            host: parts.host,
            tools,
            preset: parts.preset,
            copy: Rc::new(parts.copy),
            view,
            desk,
            _desk: [serving, reports],
            focus: cx.focus_handle(),
            _view_events: view_events,
        }
    }

    fn make_view(
        host: &Rc<dyn ConversationHost>,
        preset: &str,
        copy: &AssistantCopy,
        session: Option<SessionId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<ConversationView> {
        let (host, words) = (host.clone(), copy.conversation.clone());
        cx.new(|cx| match session {
            Some(session) => ConversationView::open(host, session, words, window, cx),
            None => ConversationView::new(host, preset.to_owned(), words, window, cx),
        })
    }

    /// Pass on what the desk reports.
    fn listen(desk: &SessionTools, cx: &mut Context<Self>) -> Task<()> {
        let mut events = desk.events();
        cx.spawn(async move |this, cx| {
            while let Some(event) = events.next().await {
                let told = this.update(cx, |_, cx| match event {
                    ToolsEvent::Changed => cx.notify(),
                    ToolsEvent::Refused { error, .. } => {
                        cx.emit(AssistantEvent::ClientError(error.message.into()))
                    }
                });
                if told.is_err() {
                    return;
                }
            }
        })
    }

    /// Pass on the view's events.
    fn watch(
        view: &Entity<ConversationView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Subscription {
        cx.subscribe_in(view, window, |_, _, event, _, cx| {
            cx.emit(AssistantEvent::Conversation(event.clone()));
        })
    }

    /// The conversation inside.
    pub fn view(&self) -> &Entity<ConversationView> {
        &self.view
    }

    /// The app's client tools' names, in the order given.
    pub fn tool_names(&self) -> Vec<&'static str> {
        self.tools.iter().map(|tool| tool.name()).collect()
    }

    /// Whether this call was handed to its tool or answered.
    pub fn handled(&self, call: &CallId) -> bool {
        self.desk.handled(call)
    }

    /// How many calls run in the app now.
    pub fn running(&self) -> usize {
        self.desk.running()
    }

    /// Start over with a new conversation. The old session stays as it is,
    /// and a reply still being written there can still use the tools.
    pub fn new_conversation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.view = Self::make_view(&self.host, &self.preset, &self.copy, None, window, cx);
        self._view_events = Self::watch(&self.view, window, cx);
        let (desk, tools) = (self.desk.clone(), self.tools.clone());
        self.view.update(cx, |view, cx| {
            view.set_session_tools(desk);
            view.set_client_tools(&tools, cx);
            view.focus_composer(window, cx);
        });
        cx.notify();
    }

    /// Close the panel: the app that mounts it takes it away.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        cx.emit(AssistantEvent::Close);
    }

    /// Focus the composer.
    pub fn focus_composer(&self, window: &mut Window, cx: &mut App) {
        self.view
            .update(cx, |view, cx| view.focus_composer(window, cx));
    }
}
