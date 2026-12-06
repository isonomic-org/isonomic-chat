// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The assistant panel: a conversation an app keeps beside its own work,
//! whose model can call tools the app runs itself (`kind: client`).
//!
//! The panel is a [`ConversationView`] under a small header, plus the
//! client side of the app's tools: it registers their specs when a session
//! starts or opens, hands each client call the model makes to its tool
//! once, and sends the tool's answer back. It reads the folded thread and
//! nothing else, so the conversation view and the host stay as they are.
//!
//! Deny-safe: a call whose tool declares effects runs only once an
//! approval for that very call was allowed; a refused or pending one never
//! runs it. A call to a tool the app does not have is answered with an
//! error, never guessed at.

mod client;
mod render;

use conversation_host::{ConversationHost, HostFuture};
use conversation_model::ToolUse;
use conversation_model::schema::{Block, CallId, ErrorInfo, SessionId, ToolSpec};
use futures::future::LocalBoxFuture;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use ui::prelude::*;
use ui::{
    App, Entity, EventEmitter, FocusHandle, Focusable, SharedString, Subscription, Task, Window,
};

use crate::{ConversationCopy, ConversationEvent, ConversationView, ToolBinding};

pub use render::{ASSISTANT_ID, assistant_part_id};

/// What a client tool answers: the content the model reads, or why it
/// failed, in words the model and the person can read.
pub type ClientOutcome = Result<Vec<Block>, ErrorInfo>;

/// A tool the app that mounts the panel runs itself. Its row in the thread
/// comes from its [`ToolBinding`] side.
pub trait ClientTool: ToolBinding {
    /// What the model is told about it. Its kind must be `client`.
    fn spec(&self) -> ToolSpec;
    /// Run one call. Called at most once per call, on the foreground.
    fn run(&self, call: &ToolUse) -> LocalBoxFuture<'static, ClientOutcome>;
}

/// The host's side of client tools: the SDK's `tools.register_client` and
/// `tools.result`. A channel sends each request when it is called, so a
/// registration made as a session starts goes out before the first send.
pub trait ClientChannel {
    /// Offer these tools in `session`, replacing the app's earlier ones.
    fn register(&self, session: &SessionId, specs: Vec<ToolSpec>) -> HostFuture<()>;
    /// Answer a client call.
    fn result(&self, session: &SessionId, call: &CallId, outcome: ClientOutcome) -> HostFuture<()>;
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
    channel: Rc<dyn ClientChannel>,
    tools: Rc<Vec<Rc<dyn ClientTool>>>,
    preset: String,
    copy: Rc<AssistantCopy>,
    view: Entity<ConversationView>,
    /// The session the tools were last registered in.
    registered: Option<SessionId>,
    /// Calls already handed to their tool or answered, never run twice.
    handled: HashSet<CallId>,
    /// Each running call's task, until its answer is sent.
    tasks: HashMap<CallId, Task<()>>,
    _register: Option<Task<()>>,
    focus: FocusHandle,
    _view_events: [Subscription; 2],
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
        let mut panel = Self::build(parts, Some(session.clone()), window, cx);
        panel.register(session, cx);
        panel
    }

    fn build(
        parts: Parts,
        session: Option<SessionId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let tools = Rc::new(parts.tools);
        let view = Self::make_view(
            &parts.host,
            &tools,
            &parts.preset,
            &parts.copy,
            session,
            window,
            cx,
        );
        let view_events = Self::watch(&view, window, cx);
        Self {
            host: parts.host,
            channel: parts.channel,
            tools,
            preset: parts.preset,
            copy: Rc::new(parts.copy),
            view,
            registered: None,
            handled: HashSet::new(),
            tasks: HashMap::new(),
            _register: None,
            focus: cx.focus_handle(),
            _view_events: view_events,
        }
    }

    fn make_view(
        host: &Rc<dyn ConversationHost>,
        tools: &Rc<Vec<Rc<dyn ClientTool>>>,
        preset: &str,
        copy: &AssistantCopy,
        session: Option<SessionId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<ConversationView> {
        let rows = client::rows(tools);
        let (host, words) = (host.clone(), copy.conversation.clone());
        cx.new(|cx| {
            let mut view = match session {
                Some(session) => ConversationView::open(host, session, words, window, cx),
                None => ConversationView::new(host, preset.to_owned(), words, window, cx),
            };
            view.set_tool_rows(rows, cx);
            view
        })
    }

    /// Follow the view: its events, and each change to its thread.
    fn watch(
        view: &Entity<ConversationView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> [Subscription; 2] {
        let events = cx.subscribe_in(view, window, |this, _, event, _, cx| {
            if let ConversationEvent::SessionStarted(session) = event {
                this.register(session.clone(), cx);
            }
            cx.emit(AssistantEvent::Conversation(event.clone()));
        });
        let changes = cx.observe(view, |this, _, cx| this.dispatch(cx));
        [events, changes]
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
        self.handled.contains(call)
    }

    /// How many calls run in the app now.
    pub fn running(&self) -> usize {
        self.tasks.len()
    }

    /// Start over with a new conversation. The old session stays as it is.
    pub fn new_conversation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.view = Self::make_view(
            &self.host,
            &self.tools,
            &self.preset,
            &self.copy,
            None,
            window,
            cx,
        );
        self._view_events = Self::watch(&self.view, window, cx);
        self.registered = None;
        self.view
            .update(cx, |view, cx| view.focus_composer(window, cx));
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
