// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! One conversation: the turns, the composer and continue.

use conversation_host::{ConversationHost, HostError, NewSession};
use conversation_model::schema::{Block, SessionId};
use conversation_model::{InputState, ModelCatalog, Thread, Update};
use futures::StreamExt as _;
use std::cell::RefCell;
use std::rc::Rc;
use ui::component::message_scroller::MessageScrollerState;
use ui::extra::prompt_composer::{ComposerChoice, PromptComposer, PromptComposerEvent};
use ui::prelude::*;
use ui::{App, Entity, EventEmitter, FocusHandle, Focusable, SharedString, Task, Window};

use crate::ConversationCopy;

mod approvals;
mod asks;
mod edit;
mod notice;
mod read_only;
mod reasoning;
mod render;
mod replies;
mod requests;
mod versions;
mod widgets;

pub use asks::ASKS_DRAWN;
use edit::Editing;
use replies::Replies;
use requests::Requests;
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
    /// The picked model is not installed; the app may offer its download.
    ModelUnavailable(SharedString),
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
    wanted: Option<String>,
    _models: Option<Task<()>>,
    reconnecting: bool,
    reconnects: u32,
    _follow: Option<Task<()>>,
    /// Sends, stops, continues, forks and replies, each in its own task.
    requests: Requests,
    /// How many loads have started, so a late answer to a request made
    /// before the last one is not shown on what it loaded.
    loads: u64,
    _load: Option<Task<()>>,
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
    /// The card of the open question, and replies on their way.
    ask_card: Option<asks::AskCard>,
    answering: Vec<conversation_model::schema::QuestionId>,
    /// A message sent while a question was open, held for the turn's end.
    queued: Option<String>,
    /// The built-in tools' rows.
    tool_rows: Rc<crate::ToolRegistry>,
    /// The display widgets this view draws.
    widgets: Rc<crate::WidgetRegistry>,
    /// How the person sorted each display call's widget.
    sorts: Rc<std::collections::HashMap<conversation_model::schema::CallId, (usize, bool)>>,
    /// Words given back unsent, for the composer, and why.
    returned: Option<String>,
    notice: Option<SharedString>,
    read_only: bool,
    /// Read-only, whether the model's questions are still the person's.
    answers_questions: bool,
    reasoning: crate::ReasoningDisplay,
    _composer_events: ui::Subscription,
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
            // The kit sends text only: no files, dropped or pasted.
            composer.set_attach(false, cx);
            composer.set_comfortable(true, cx);
            // Design 0.2: the composer never turns blue; it holds the
            // keyboard whenever its screen is open.
            composer.set_quiet_focus(true, cx);
            composer
        });
        let composer_events =
            cx.subscribe_in(&composer, window, |this, _, event, _, cx| match event {
                PromptComposerEvent::Submit { text, .. } => this.send(text.to_string(), cx),
                PromptComposerEvent::Stop => this.stop(cx),
                PromptComposerEvent::SelectModel(id) => this.select_model(id.to_string(), cx),
                _ => {}
            });
        let mut view = Self {
            host,
            preset: preset.into(),
            copy: Rc::new(copy),
            thread: Rc::new(RefCell::new(Thread::new())),
            scroller: cx.new(|cx| MessageScrollerState::new(0, cx)),
            replies: Replies::default(),
            composer,
            focus: cx.focus_handle(),
            title: None,
            catalog: ModelCatalog::default(),
            catalog_loaded: false,
            model_menu: true,
            wanted: None,
            _models: None,
            reconnecting: false,
            reconnects: 0,
            _follow: None,
            requests: Requests::default(),
            loads: 0,
            _load: None,
            slots: Vec::new(),
            owners: Vec::new(),
            editing: None,
            load_failed: None,
            dismissed: None,
            deciding: Vec::new(),
            ask_card: None,
            answering: Vec::new(),
            queued: None,
            tool_rows: Rc::new(crate::ToolRegistry::standard()),
            widgets: Rc::new(crate::WidgetRegistry::standard()),
            sorts: Rc::default(),
            returned: None,
            notice: None,
            read_only: false,
            answers_questions: false,
            reasoning: Default::default(),
            _composer_events: composer_events,
        };
        view.load_models(cx);
        view
    }

    /// The models on offer, in order.
    pub fn catalog(&self) -> &ModelCatalog {
        &self.catalog
    }

    /// The model a new session runs on: the picked one if the host listed
    /// it, else the one the catalog would choose, else the preset's.
    pub fn model(&self) -> Option<&str> {
        match self.wanted.as_deref() {
            // Until the catalog arrives, a pick the app made stands; once it
            // has, only a listed model does.
            Some(id) if !self.catalog_loaded || self.catalog.get(id).is_some() => Some(id),
            _ => self.catalog.choose(None).map(|o| o.id.as_str()),
        }
    }

    /// Prefer this model for the session this view creates.
    pub fn select_model(&mut self, id: String, cx: &mut Context<Self>) {
        self.wanted = Some(id.clone());
        self.show_models(cx);
        cx.emit(ConversationEvent::ModelSelected(id.into()));
    }

    fn load_models(&mut self, cx: &mut Context<Self>) {
        let request = self.host.models();
        self._models = Some(cx.spawn(async move |this, cx| {
            // No catalog is not an error: the preset's model is used.
            let catalog = request.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                this.catalog = catalog;
                this.catalog_loaded = true;
                this.show_models(cx);
            });
        }));
    }

    /// Show or leave out the model menu in the composer. With it out, the
    /// app picks the model elsewhere and hands it over with `select_model`.
    pub fn set_model_menu(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.model_menu = shown;
        self.show_models(cx);
    }

    fn show_models(&mut self, cx: &mut Context<Self>) {
        if !self.model_menu {
            self.composer
                .update(cx, |composer, cx| composer.set_models(Vec::new(), None, cx));
            cx.notify();
            return;
        }
        let choices = self
            .catalog
            .options()
            .iter()
            .map(|option| ComposerChoice::new(option.id.clone(), option.name.clone()))
            .collect();
        let selected = self.model().map(|id| SharedString::from(id.to_owned()));
        self.composer.update(cx, |composer, cx| {
            composer.set_models(choices, selected, cx)
        });
        cx.notify();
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

    /// Focus the composer.
    pub fn focus_composer(&self, window: &mut Window, cx: &mut App) {
        self.composer
            .update(cx, |composer, cx| composer.focus(window, cx));
    }

    /// Send a prompt: shown at once, then confirmed by the host.
    pub fn send(&mut self, text: String, cx: &mut Context<Self>) {
        if text.trim().is_empty() || self.read_only {
            return;
        }
        self.notice = None;
        if !self.input_state().can_send() {
            if self.open_ask().is_some() {
                self.move_on(text, cx);
            }
            return;
        }
        self.thread.borrow_mut().begin_send(text.clone());
        self.rows_changed(cx);
        let host = self.host.clone();
        let session = self.session();
        let preset = self.preset.clone();
        let model = self.model().map(str::to_owned);
        let loads = self.loads;
        self.spawn_request(cx, async move |this, cx| {
            let session = match session {
                Some(session) => session,
                None => {
                    let request = NewSession {
                        preset,
                        title: None,
                        model,
                    };
                    match host.create(request).await {
                        Ok(session) => {
                            let started = session.clone();
                            let current = this
                                .update(cx, |this, cx| {
                                    // A view loaded on another session
                                    // since keeps showing that one.
                                    if this.loads != loads {
                                        return false;
                                    }
                                    this.follow(started.clone(), cx);
                                    cx.emit(ConversationEvent::SessionStarted(started));
                                    true
                                })
                                .unwrap_or(false);
                            // The view shows another session now: the
                            // message goes back to the person, unsent, and
                            // the empty session is archived, out of sight.
                            if !current {
                                let _ = host.archive(&session, true).await;
                                let _ = this.update(cx, |this, cx| this.return_unsent(text, cx));
                                return;
                            }
                            session
                        }
                        Err(error) => {
                            let _ =
                                this.update(cx, |this, cx| this.refused_during(loads, error, cx));
                            return;
                        }
                    }
                }
            };
            if let Err(error) = host.send(&session, vec![Block::text(text)]).await {
                let _ = this.update(cx, |this, cx| this.refused_during(loads, error, cx));
            }
        });
    }

    /// Send the last prompt again after a failure.
    pub fn retry(&mut self, cx: &mut Context<Self>) {
        // A read-only view sends nothing, so the failed turn stays as it is.
        if self.read_only {
            return;
        }
        let prompt = self.thread.borrow_mut().take_retry();
        if let Some(prompt) = prompt {
            self.rows_changed(cx);
            self.send(prompt, cx);
        }
    }

    /// Whether the connection to the host is being restored.
    pub fn is_reconnecting(&self) -> bool {
        self.reconnecting
    }

    /// Stop the reply being written. The partial reply is kept.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.session().filter(|_| !self.read_only) else {
            return;
        };
        let request = self.host.cancel(&session);
        self.request(request, cx);
    }

    /// Continue the last reply from where it stopped.
    pub fn resume(&mut self, cx: &mut Context<Self>) {
        if !self.input_state().can_continue() || self.read_only {
            return;
        }
        let Some(session) = self.session() else {
            return;
        };
        let request = self.host.resume(&session);
        let loads = self.loads;
        self.spawn_request(cx, async move |this, cx| {
            if let Err(error) = request.await {
                let _ = this.update(cx, |this, cx| {
                    // Another load's turns are not this continue's.
                    if this.loads != loads {
                        return;
                    }
                    // A refused continue is shown on the turn, never dropped.
                    this.thread
                        .borrow_mut()
                        .fail_continue(error.message.clone());
                    this.rows_changed(cx);
                    cx.emit(ConversationEvent::HostError(error.message.into()));
                });
            }
        });
    }

    fn request(&mut self, request: conversation_host::HostFuture<()>, cx: &mut Context<Self>) {
        let loads = self.loads;
        self.spawn_request(cx, async move |this, cx| {
            if let Err(error) = request.await {
                let _ = this.update(cx, |this, cx| this.refused_during(loads, error, cx));
            }
        });
    }

    fn refused(&mut self, error: HostError, cx: &mut Context<Self>) {
        let pending = self
            .thread
            .borrow()
            .turns()
            .last()
            .is_some_and(|turn| turn.state == conversation_model::TurnState::Sending);
        let message = match error.code.as_str() {
            "capability_denied" if self.session().is_none() => self.copy.model_denied.to_string(),
            "unknown_model" => self.copy.model_unknown.to_string(),
            "model_unavailable" => {
                if let Some(model) = self.model() {
                    cx.emit(ConversationEvent::ModelUnavailable(model.to_owned().into()));
                }
                self.copy.model_unavailable.to_string()
            }
            _ => error.message.clone(),
        };
        if pending {
            self.thread.borrow_mut().fail_send(message.clone());
            self.rows_changed(cx);
        }
        cx.emit(ConversationEvent::HostError(message.into()));
    }

    /// Follow the session's updates from the last `seq` seen. When the
    /// stream ends, follow again from there after a short wait that grows
    /// with each try, so nothing is missed and nothing is shown twice.
    fn follow(&mut self, session: SessionId, cx: &mut Context<Self>) {
        let from = self.thread.borrow().last_seq();
        let subscribe = self.host.subscribe(&session, from);
        let wait = crate::metrics::reconnect_wait(self.reconnects);
        self._follow = Some(cx.spawn(async move |this, cx| {
            match subscribe.await {
                Ok(mut updates) => {
                    let _ = this.update(cx, |this, cx| this.connected(cx));
                    while let Some(update) = updates.next().await {
                        if this.update(cx, |this, cx| this.apply(update, cx)).is_err() {
                            return;
                        }
                    }
                }
                Err(error) if error.code != "disconnected" => {
                    let _ = this.update(cx, |this, cx| this.refused(error, cx));
                    return;
                }
                Err(_) => {}
            }
            let again = this.update(cx, |this, cx| this.lost(cx)).unwrap_or(false);
            if !again {
                return;
            }
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |this, cx| this.follow(session, cx));
        }));
    }

    fn connected(&mut self, cx: &mut Context<Self>) {
        if self.reconnecting {
            self.reconnecting = false;
            self.reconnects = 0;
            cx.notify();
        }
    }

    /// The stream ended. Follow again unless the session is closed (failed,
    /// or purged: `Update::Ended` closes it).
    fn lost(&mut self, cx: &mut Context<Self>) -> bool {
        if self.thread.borrow().input_state() == InputState::Closed {
            return false;
        }
        self.reconnecting = true;
        self.reconnects = self.reconnects.saturating_add(1);
        cx.notify();
        true
    }

    /// Fold one update in and re-render only what moved.
    fn apply(&mut self, update: Update, cx: &mut Context<Self>) {
        self.thread.borrow_mut().apply(&update);
        if self.queued.is_some() {
            self.flush_queued(cx);
        }
        let title = self.thread.borrow().title().map(str::to_owned);
        if title.is_some() && title != self.title {
            self.title = title.clone();
            cx.emit(ConversationEvent::TitleChanged(
                title.unwrap_or_default().into(),
            ));
        }
        self.rows_changed(cx);
    }

    fn rows_changed(&mut self, cx: &mut Context<Self>) {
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
            if count > 0 {
                scroller.remeasure_items(count - 1..count, cx);
            }
        });
        self.composer.update(cx, |composer, cx| {
            composer.set_busy(busy, cx);
            composer.set_disabled(closed, cx);
        });
        cx.notify();
    }
}
