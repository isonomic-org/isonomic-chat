// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! One conversation: the turns, the composer and continue.

use conversation_host::{ConversationHost, HostChannel};
use conversation_model::schema::SessionId;
use conversation_model::{InputState, ModelCatalog, Prompt, Thread, TurnState};
use std::cell::RefCell;
use std::rc::Rc;
use ui::component::message_scroller::MessageScrollerState;
use ui::extra::prompt_composer::{PromptComposer, PromptComposerEvent};
use ui::prelude::*;
use ui::{App, Entity, EventEmitter, FocusHandle, Focusable, SharedString, Task, Window};

use crate::ConversationCopy;

mod agentic;
mod approvals;
mod ask_tools;
mod asks;
mod edit;
mod find;
mod follow;
mod input;
mod keyboard;
mod models;
mod notice;
mod plain;
pub(crate) mod pointer;
mod previews;
mod read_only;
mod reasoning;
mod render;
mod replies;
mod requests;
mod sending;
mod versions;
mod waiting;
mod widgets;
mod zones;

pub(crate) use agentic::TypedDialogs;
pub(crate) use approvals::RefusedDecision;
pub use ask_tools::{ASK_TOOLS_DRAWN, ask_tool_specs, session_tools};
pub use asks::{ASK_REFUSED_ID, ASKS_DRAWN};
use edit::Editing;
pub use find::FindCopy;
pub(crate) use input::one_press;
pub(crate) use input::{HoldHandler, answers_with};
pub use pointer::gate_frame_id;
pub use previews::{preview_id, show_preview_id};
use replies::Replies;
use requests::Requests;
pub use sending::Opening;
use versions::{SlotAt, Start};

/// What a conversation view reports to the app that mounts it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConversationEvent {
    /// The first send created the session.
    SessionStarted(SessionId),
    /// The session's title changed.
    TitleChanged(SharedString),
    /// The host refused a request; the message is readable.
    HostError(SharedString),
    /// A model was picked. It applies to the next new conversation.
    ModelSelected(SharedString),
    /// The person opened a call's detail, or closed it: the app draws
    /// [`ConversationView::detail`] in its panel or sheet, or stops.
    DetailChanged,
    /// The picked model is not installed; the app may offer its download.
    ModelUnavailable(SharedString),
    /// The last turn ended, as it now stands, with the title it has if any.
    TurnEnded(TurnState, Option<SharedString>),
}

/// One conversation, bound to a host.
pub struct ConversationView {
    host: Rc<dyn ConversationHost>,
    preset: String,
    copy: Rc<ConversationCopy>,
    thread: Rc<RefCell<Thread>>,
    scroller: Entity<MessageScrollerState>,
    /// The text view state behind each reply.
    replies: Replies,
    composer: Entity<PromptComposer>,
    focus: FocusHandle,
    title: Option<String>,
    catalog: ModelCatalog,
    catalog_loaded: bool,
    model_menu: bool,
    new_chat: Option<crate::status::OnClick>,
    wanted: Option<String>,
    /// The model the session was made with, if this view made it with one.
    began_on: Option<String>,
    _models: Option<Task<()>>,
    reconnecting: bool,
    reconnects: u32,
    /// Times in a row the engine said it could not serve the session now.
    faults: u32,
    _follow: Option<Task<()>>,
    /// Sends, stops, continues, forks and replies, each in its own task.
    requests: Requests,
    /// How many loads have started, so a late answer to a request made
    /// before the last one is not shown on what it loaded.
    loads: u64,
    /// Whether the last of them has ended well, if there was one.
    loaded: bool,
    _load: Option<Task<()>>,
    /// The message the host has not been given yet, while it is on its way
    /// there: set once the person stops it.
    stopped_early: std::rc::Weak<std::cell::Cell<bool>>,
    /// Whether a new version is being forked, so a second press waits.
    forking: bool,
    /// Whether the last turn was open when the turns last changed.
    turn_open: bool,
    /// How many sends hosted models were refused while "Only this
    /// device" is on.
    remote_refusals: usize,
    /// The turns with more than one version, in order.
    slots: Vec<SlotAt>,
    /// Each session shown, with the index of its first own turn.
    owners: Vec<(SessionId, usize)>,
    /// The prompt being edited, if any.
    editing: Option<Editing>,
    /// A load that failed, to try again.
    load_failed: Option<Start>,
    /// The last turn (index, revision) whose status bar was dismissed.
    dismissed: Option<(usize, u64)>,
    /// Approvals whose answer is on its way.
    deciding: Vec<conversation_model::schema::ApprovalId>,
    /// Approvals whose last answer did not go, each with why.
    decisions_refused: Vec<approvals::RefusedDecision>,
    /// Actions on their way, and the typed gates' dialogs.
    agentic: agentic::Agentic,
    /// The card of the open question, and replies on their way.
    ask_card: Option<asks::AskCard>,
    /// Why the last answer to the open ask did not go.
    answer_refused: Option<(conversation_model::schema::QuestionId, SharedString)>,
    answering: Vec<conversation_model::schema::QuestionId>,
    /// A message sent while a question was open, held for the turn's end.
    queued: Option<Prompt>,
    /// Messages that wait for the reply to end, and the draft.
    unsent_kept: Option<waiting::Unsent>,
    /// Files of messages that surely never went: this view alone holds them.
    unsent: Vec<conversation_model::schema::BlobId>,
    /// What the first message also carries, until it went.
    opening: Option<Opening>,
    /// Files that more than one try to send carried: never this view's
    /// alone again, whichever of the tries is refused last.
    shared: Vec<conversation_model::schema::BlobId>,
    /// The ask tools' cards.
    asks: Rc<crate::AskRegistry>,
    /// The gates' cards.
    gates: Rc<crate::GateRegistry>,
    /// The zones the app's layout has for this view.
    zones: conversation_model::Zones,
    /// What the person opened beside the conversation.
    opened: Option<zones::Opened>,
    /// The desk that offers the app's tools in every session followed.
    desk: conversation_host::SessionTools,
    /// The work of the view's own desk; `None` on one the app shares.
    _desk: Option<Task<()>>,
    /// The sessions it opened on the desk, every version it followed: all
    /// of them rest with it.
    served: Vec<conversation_model::schema::SessionId>,
    /// The built-in tools' rows.
    tool_rows: Rc<crate::ToolRegistry>,
    /// The display widgets this view draws.
    widgets: Rc<crate::WidgetRegistry>,
    /// The view documents the turns wrote, drawn live.
    previews: previews::Previews,
    /// How the person sorted each display call's widget.
    sorts: Rc<std::collections::HashMap<conversation_model::schema::CallId, (usize, bool)>>,
    /// Words given back unsent, for the composer, and why.
    returned: Option<Prompt>,
    /// The files of the message being written, where the app keeps files.
    files: Option<Entity<crate::Attachments>>,
    notice: Option<SharedString>,
    read_only: bool,
    /// Read-only, whether the model's questions are still the person's.
    answers_questions: bool,
    reasoning: crate::ReasoningDisplay,
    /// What is looked for in the conversation.
    finding: find::Finding,
    _events: [ui::Subscription; 2],
}

impl EventEmitter<ConversationEvent> for ConversationView {}

impl Focusable for ConversationView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ConversationView {
    /// A new conversation. The first send creates a session from `preset`.
    pub fn new(
        host: Rc<dyn ConversationHost>,
        preset: impl Into<String>,
        copy: ConversationCopy,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let composer = cx.new(|cx| {
            let mut composer = PromptComposer::new(copy.placeholder.clone(), window, cx);
            composer.set_dictation(false, cx);
            composer.set_max_chars(Some(conversation_host::files::WORDS_MOST), cx);
            // Until the app says where files are kept.
            composer.set_attach(false, cx);
            composer
        });
        let composer_events =
            cx.subscribe_in(
                &composer,
                window,
                |this, _, event, window, cx| match event {
                    PromptComposerEvent::Submit { text, .. } => this.submit(text.to_string(), cx),
                    PromptComposerEvent::Stop => this.stop(cx),
                    PromptComposerEvent::SelectModel(id) => this.select_model(id.to_string(), cx),
                    event => this.on_waiting(event, window, cx),
                },
            );
        let channel = Rc::new(HostChannel(host.clone()));
        let (desk, serving) = crate::session_tools(host.clone(), channel, cx);
        let focus = cx.focus_handle();
        let events = [composer_events, keyboard::keep(&focus, window, cx)];
        let mut view = Self {
            host,
            preset: preset.into(),
            copy: Rc::new(copy),
            thread: Rc::new(RefCell::new(Thread::new())),
            scroller: cx.new(|cx| MessageScrollerState::new(0, cx)),
            replies: Replies::default(),
            composer,
            focus,
            title: None,
            catalog: ModelCatalog::default(),
            catalog_loaded: false,
            model_menu: true,
            new_chat: None,
            wanted: None,
            began_on: None,
            _models: None,
            reconnecting: false,
            reconnects: 0,
            faults: 0,
            _follow: None,
            requests: Requests::default(),
            loads: 0,
            stopped_early: std::rc::Weak::new(),
            forking: false,
            turn_open: false,
            remote_refusals: 0,
            loaded: true,
            _load: None,
            slots: Vec::new(),
            owners: Vec::new(),
            editing: None,
            load_failed: None,
            dismissed: None,
            deciding: Vec::new(),
            decisions_refused: Vec::new(),
            agentic: Default::default(),
            ask_card: None,
            answer_refused: None,
            answering: Vec::new(),
            queued: None,
            unsent_kept: None,
            unsent: Vec::new(),
            opening: None,
            shared: Vec::new(),
            asks: Rc::new(crate::AskRegistry::standard()),
            gates: Rc::new(crate::GateRegistry::standard()),
            zones: conversation_model::Zones::CONVERSATION,
            opened: None,
            desk,
            _desk: Some(serving),
            served: Vec::new(),
            tool_rows: Rc::new(crate::ToolRegistry::standard()),
            widgets: Rc::new(crate::WidgetRegistry::standard()),
            previews: Default::default(),
            sorts: Rc::default(),
            returned: None,
            files: None,
            notice: None,
            read_only: false,
            answers_questions: false,
            reasoning: Default::default(),
            finding: Default::default(),
            _events: events,
        };
        view.load_models(cx);
        view
    }

    /// An existing session: replays its log, then follows it.
    pub fn open(
        host: Rc<dyn ConversationHost>,
        session: SessionId,
        copy: ConversationCopy,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self::new(host, String::new(), copy, window, cx);
        view.load(Start::root(session), cx);
        view
    }

    /// The folded thread.
    pub fn thread(&self) -> std::cell::Ref<'_, Thread> {
        self.thread.borrow()
    }

    /// The session, once created.
    pub fn session(&self) -> Option<SessionId> {
        self.thread.borrow().session().cloned()
    }

    /// What the composer offers now.
    pub fn input_state(&self) -> InputState {
        self.thread.borrow().input_state()
    }

    /// After a click away from text or controls, the keyboard goes back to
    /// the composer, unless the view is only read (CH01.5).
    pub(crate) fn leave_to_composer(&self, window: &mut Window, cx: &mut App) {
        if !self.read_only {
            self.focus_composer(window, cx);
        }
    }

    /// Focus the composer.
    pub fn focus_composer(&self, window: &mut Window, cx: &mut App) {
        self.composer
            .update(cx, |composer, cx| composer.focus(window, cx));
    }

    /// The rows changed: the last one is measured again.
    fn rows_changed(&mut self, cx: &mut Context<Self>) {
        let last = self.thread.borrow().turns().len().saturating_sub(1);
        self.rows_changed_from(last, cx);
    }

    /// Tell the app when the last turn stops being open, however it ended:
    /// every change to the turns passes here.
    fn mind_turn_end(&mut self, cx: &mut Context<Self>) {
        let state = self
            .thread
            .borrow()
            .turns()
            .last()
            .map(|turn| turn.state.clone());
        let open = state.as_ref().is_some_and(TurnState::is_open);
        if let Some(state) = state.filter(|_| std::mem::replace(&mut self.turn_open, open) && !open)
        {
            let title = self.title.clone().map(SharedString::from);
            cx.emit(ConversationEvent::TurnEnded(state, title));
        }
    }

    /// How many sends were refused because "Only this device" keeps
    /// hosted models from being used. It only grows.
    pub fn remote_refusals(&self) -> usize {
        self.remote_refusals
    }

    /// The rows from `first` on changed, or are new.
    fn rows_changed_from(&mut self, first: usize, cx: &mut Context<Self>) {
        self.mind_turn_end(cx);
        self.sync_previews(cx);
        let first = if self.previews_moved() { 0 } else { first };
        let count = self.thread.borrow().turns().len();
        let state = self.input_state();
        // While a question waits, the composer sends: a new message moves on.
        let busy = state.is_busy() && self.open_ask().is_none();
        let closed = state == InputState::Closed;
        self.scroller.update(cx, |scroller, cx| {
            let known = scroller.item_count();
            if count > known {
                scroller.append(count - known, cx);
            } else if count < known {
                scroller.reset(count, cx);
            }
            if first < count {
                scroller.remeasure_items(first..count, cx);
            }
        });
        self.composer.update(cx, |composer, cx| {
            composer.set_busy(busy, cx);
            composer.set_disabled(closed, cx);
        });
        self.turns_changed(cx);
        cx.notify();
    }
}
