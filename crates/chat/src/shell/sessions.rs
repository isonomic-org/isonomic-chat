// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The shell's chats when it has a backend: the list comes from the host,
//! pins from Chat's store, and opening, renaming and deleting go through
//! them. Without a backend the shell shows the static example chats.

use conversation_host::ConversationHost;
use conversation_model::schema::SessionId;
use conversation_model::{Availability, TurnState};
use conversation_ui::{ConversationEvent, ConversationView};
use std::rc::Rc;
use ui::prelude::*;
use ui::{Entity, SharedString, Window};

use super::ChatShell;
use crate::demo::SessionSummary;
use crate::{copy, metrics};

impl ChatShell {
    /// Ask the window to install a model, then watch it until it is ready.
    /// `false` if there is no window to ask, or it could not take the
    /// request now.
    pub fn install_model(&mut self, model: &str, cx: &mut Context<Self>) -> bool {
        let asked = self
            .backend
            .as_ref()
            .and_then(|b| b.install_model.as_ref())
            .is_some_and(|install| install(model));
        self.install_asked = asked.then(|| model.to_owned().into());
        self.asked_polls = 0;
        if asked {
            self.watch_models(cx);
        }
        asked
    }

    /// Watch the models on their way (downloading, or asked of the window)
    /// until each settles: home leaves Downloading the moment the model is
    /// ready. The SDK has no models watch, so this asks each one's state on
    /// a short interval while any is pending, and stops when none is.
    pub(super) fn watch_models(&mut self, cx: &mut Context<Self>) {
        let Some(backend) = self.backend.clone() else {
            return;
        };
        if self._watch.is_some() || self.pending_models().is_empty() {
            return;
        }
        self._watch = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(metrics::model_poll()).await;
                let pending = this
                    .update(cx, |this, _| this.pending_models())
                    .unwrap_or_default();
                if pending.is_empty() {
                    break;
                }
                for id in pending {
                    let state = backend.host.availability(&id).await;
                    if this
                        .update(cx, |this, cx| this.model_changed(&id, state.ok(), cx))
                        .is_err()
                    {
                        return;
                    }
                }
            }
            let _ = this.update(cx, |this, _| this._watch = None);
        }));
    }

    /// The models still on their way. The one asked of the window counts
    /// until it is ready or failed, for at most `metrics::ASK_POLLS` polls
    /// while the window has not started it.
    fn pending_models(&mut self) -> Vec<String> {
        let mut pending: Vec<String> = self
            .catalog
            .iter()
            .flat_map(|catalog| catalog.downloading())
            .map(|option| option.id.clone())
            .collect();
        if let Some(asked) = self.install_asked.clone() {
            let state = self
                .catalog
                .as_ref()
                .and_then(|c| c.get(&asked))
                .map(|o| o.availability);
            let waiting = state != Some(Availability::Downloading);
            if waiting {
                self.asked_polls += 1;
            }
            if waiting && self.asked_polls > metrics::ASK_POLLS {
                // The window never started it: stop asking.
                self.install_asked = None;
            } else if !pending.contains(&asked.to_string()) {
                pending.push(asked.to_string());
            }
        }
        pending
    }

    /// A model's state as the host reported it.
    fn model_changed(&mut self, id: &str, state: Option<Availability>, cx: &mut Context<Self>) {
        let Some(state) = state else {
            return;
        };
        if let Some(catalog) = self.catalog.as_mut() {
            catalog.set_availability(id, state);
        }
        let settled = matches!(state, Availability::Installed | Availability::Unavailable);
        if settled && self.install_asked.as_deref() == Some(id) {
            self.install_asked = None;
        }
        cx.notify();
    }

    /// The model Chat last asked the window to install, if it took it.
    pub fn install_asked(&self) -> Option<&SharedString> {
        self.install_asked.as_ref()
    }

    /// The model to install when no chat model can answer: the recommended
    /// one, else the first listed. `None` while one can answer, or before
    /// the catalog has loaded.
    pub fn missing_model(&self) -> Option<&conversation_model::ModelOption> {
        let catalog = self.catalog.as_ref()?;
        if catalog.can_answer() {
            return None;
        }
        // A hosted one is connected in the window, not installed.
        let here = |option: &&conversation_model::ModelOption| !option.remote;
        let recommended = catalog.recommended().filter(here);
        recommended.or_else(|| catalog.options().iter().find(here))
    }

    /// That a model runs at a provider, and where what is written goes.
    pub(crate) fn hosted_note(&self, model: &str) -> Option<SharedString> {
        let option = self.catalog.as_ref()?.get(model)?;
        let note = || match self.remote_off {
            true => copy::HOSTED_OFF.into(),
            false => copy::hosted_note(option.provider()).into(),
        };
        option.remote.then(note)
    }

    /// Hear from a chat when hosted models are refused, so the note under
    /// each composer says so.
    fn hear_remote(&mut self, thread: &Entity<ConversationView>, cx: &mut Context<Self>) {
        let mut heard = thread.read(cx).remote_refusals();
        let observed = cx.observe(thread, move |this, thread, cx| {
            let now = thread.read(cx).remote_refusals();
            if std::mem::replace(&mut heard, now) < now && !this.remote_off {
                this.remote_off = true;
                cx.notify();
            }
        });
        self._subscriptions.push(observed);
    }

    /// A reply from a hosted model went through: they are on again.
    /// By the model the chat ran on, as its disclaimer says it.
    fn hosted_went_through(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        let chat = self.sessions.iter().find(|chat| chat.id == *id);
        let model = chat.and_then(|chat| chat.model.as_deref());
        let hosted = self.is_hosted(model);
        if self.remote_off && hosted {
            self.remote_off = false;
            cx.notify();
        }
    }

    /// Where a model runs, as the disclaimer says it: here, or the hosted
    /// note. Nothing while the catalog doesn't know the model, so the line
    /// never claims a chat stays here when it might not.
    pub(crate) fn place_note(&self, model: &str) -> Option<SharedString> {
        if !self.catalog.as_ref()?.get(model)?.availability.can_answer() {
            return None;
        }
        Some(
            self.hosted_note(model)
                .unwrap_or_else(|| copy::RUNS_HERE.into()),
        )
    }

    /// Whether listing the models failed; home offers to try again.
    pub fn models_failed(&self) -> bool {
        self.models_failed
    }

    /// List the models again, after a failure.
    pub fn reload_models(&mut self, cx: &mut Context<Self>) {
        if let Some(backend) = self.backend.clone() {
            self.load_models(&backend, cx);
        }
    }

    /// Pick the model new chats run on.
    pub fn pick_model(&mut self, model: String, cx: &mut Context<Self>) {
        self.hosted_pick = self.is_hosted(Some(&model)).then(|| model.clone());
        self.model = Some(model);
        cx.notify();
    }

    /// The models Chat can run on, once loaded.
    pub fn catalog(&self) -> Option<&conversation_model::ModelCatalog> {
        self.catalog.as_ref()
    }

    /// Choose a model in home's picker: one that can answer is picked for
    /// new chats; one that is not installed is asked of the window.
    pub fn choose_model(&mut self, id: String, cx: &mut Context<Self>) {
        let availability = self
            .catalog
            .as_ref()
            .and_then(|catalog| catalog.get(&id))
            .map(|option| option.availability);
        match availability {
            Some(Availability::Installed) => self.pick_model(id, cx),
            Some(Availability::NotInstalled) => {
                self.install_model(&id, cx);
                cx.notify();
            }
            // Downloading, unavailable or unknown: nothing to do yet.
            _ => {}
        }
    }

    /// The model new chats run on, once one has been picked.
    pub fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }

    /// Load the chat list and the projects again, after one failed.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        if let Some(backend) = self.backend.clone() {
            self.load_error = None;
            self.load(backend, cx);
            self.load_projects(cx);
            self.load_archived(cx);
            self.load_project_files(cx);
            cx.notify();
        }
    }

    /// Whether the first load of the list has finished.
    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    /// Whether a load of the list is on its way: the first, or a reload.
    pub fn is_reloading(&self) -> bool {
        self.reloading
    }

    /// How many loads of the list have finished, failed ones included. A
    /// reload has finished once this passes the count read when it began.
    pub fn loads_finished(&self) -> u64 {
        self.loads
    }

    /// Why the list could not load, if it could not.
    pub fn load_error(&self) -> Option<&SharedString> {
        self.load_error.as_ref()
    }

    /// The conversation for a stored chat, opened on first visit.
    pub(super) fn ensure_thread(
        &mut self,
        id: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.threads.contains_key(id) {
            return;
        }
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let session = SessionId::new(id.to_string());
        let host = backend.host.clone();
        let thread = cx.new(|cx| {
            let mut view = ConversationView::open(host, session, copy::conversation(), window, cx);
            view.set_model_menu(false, cx);
            view
        });
        self.watch(id.clone(), &thread, cx);
        self.keep_unsent(&thread, window, cx);
        self.threads.insert(id.clone(), thread);
    }

    /// A new conversation, before the host has named its session.
    pub(super) fn new_thread(
        &mut self,
        id: SharedString,
        host: Rc<dyn ConversationHost>,
        preset: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<ConversationView> {
        let model = self.model_for_new_chat();
        let thread = cx.new(|cx| {
            let mut view = ConversationView::new(host, preset, copy::conversation(), window, cx);
            // Home's footer picks the model; the thread's composer has none.
            view.set_model_menu(false, cx);
            // The model picked on home, or in an earlier chat, runs this one.
            if let Some(model) = model {
                view.select_model(model, cx);
            }
            view
        });
        self.watch(id.clone(), &thread, cx);
        self.keep_unsent(&thread, window, cx);
        if let Some(route) = self.project_route()
            && let Some(kept) = &mut self.kept
        {
            kept.access.begin(&id, route);
        }
        self.unnamed.insert(id.clone());
        self.threads.insert(id, thread.clone());
        thread
    }

    /// Keep the sidebar in step with a conversation: its title, and its id
    /// once the host creates the session.
    fn watch(
        &mut self,
        id: SharedString,
        thread: &Entity<ConversationView>,
        cx: &mut Context<Self>,
    ) {
        let shell = cx.weak_entity();
        thread.update(cx, |view, _| {
            view.on_new_conversation(move |window, cx| {
                let shell = shell.clone();
                window.defer(cx, move |window, cx| {
                    let _ = shell.update(cx, |shell, cx| {
                        shell.reload_models(cx);
                        shell.new_chat(window, cx);
                    });
                });
            });
        });
        self.dress(thread, cx);
        self.give_thread_files(thread, cx);
        // The kit's ask cards and Chat's own tools. An ask left open when
        // Chat went away can be answered again.
        if let Some(kept) = &self.kept {
            thread.update(cx, |view, cx| kept.equip(view, cx));
        }
        let local = Rc::new(std::cell::RefCell::new(id));
        self.mark_from(local.clone(), thread, cx);
        self.find_the_version_shown(thread, cx);
        self.hear_remote(thread, cx);
        let subscription = cx.subscribe(thread, move |this, thread, event, cx| {
            let current = local.borrow().clone();
            if let ConversationEvent::TurnEnded(TurnState::Done, _) = event {
                this.hosted_went_through(&current, cx);
            }
            match event {
                ConversationEvent::TitleChanged(title) => {
                    this.retitle(&current, title);
                }
                ConversationEvent::SessionStarted(session) => {
                    let named = SharedString::from(session.0.clone());
                    this.unnamed.remove(&current);
                    if let Some(kept) = &mut this.kept {
                        kept.access
                            .started(&current, &named, thread.read(cx).began_on());
                    }
                    *local.borrow_mut() = named.clone();
                    if this.leaving.remove(&current).is_some() {
                        this.projects.leave(&current);
                        // Deleted before the host named it: archived now.
                        this.archive_left(named, cx);
                        return;
                    }
                    if let Some(summary) = this.sessions.iter_mut().find(|s| s.id == current) {
                        summary.id = named.clone();
                        // It may not be the one that was picked.
                        summary.model = thread.read(cx).began_on().map(str::to_owned);
                    }
                    this.place_named(&current, &named, cx);
                    this.link_from_named(&current, &named);
                    this.threads.remove(&current);
                    this.threads.insert(named.clone(), thread);
                    this.renamed_shown(&current, &named);
                    let was = super::Route::Session(current.clone());
                    let named_route = super::Route::Session(named.clone());
                    this.rename_steps(&was, &named_route);
                    if this.route == was {
                        this.route = named_route;
                    }
                }
                ConversationEvent::TurnEnded(state, None) => {
                    let view = thread.read(cx);
                    let wrote = view
                        .thread()
                        .turns()
                        .last()
                        .is_some_and(|t| !t.reply().is_empty());
                    this.keep_first_words(&current, state, wrote, cx);
                }
                ConversationEvent::TurnEnded(..) => {}
                ConversationEvent::ModelSelected(model) => this.model = Some(model.to_string()),
                ConversationEvent::DetailChanged => this.detail_changed(&thread, cx),
                // Downloads belong to the window: ask it to offer this one.
                ConversationEvent::ModelUnavailable(model) => {
                    // A disconnected provider cannot be installed locally.
                    if this
                        .catalog()
                        .and_then(|c| c.get(model))
                        .is_some_and(|m| !m.remote)
                    {
                        this.install_model(model, cx);
                    }
                    this.reload_models(cx);
                }
                // A deleted chat the host never named has nothing to archive.
                ConversationEvent::HostError(_) => {
                    if thread.read(cx).session().is_none() {
                        this.leaving.remove(&current);
                    }
                }
            }
            cx.notify();
        });
        self._subscriptions.push(subscription);
    }

    /// A chat whose reply failed or was refused before the host named it,
    /// or was stopped before a word, keeps the first words it is shown
    /// with, stored in the host now, so neither a reload nor a restart calls
    /// it "New chat" (CH01.2). They stand from then on, as a name the
    /// person gave would. A reply stopped part way can be continued, and
    /// the host names the chat then.
    fn keep_first_words(
        &mut self,
        id: &SharedString,
        state: &TurnState,
        wrote: bool,
        cx: &mut Context<Self>,
    ) {
        let ended = match state {
            TurnState::Stopped => !wrote,
            TurnState::Failed(_) | TurnState::Rejected(_) => true,
            _ => false,
        };
        let chat = self.sessions.iter().find(|chat| chat.id == *id);
        let title = chat.map(|chat| chat.title.to_string());
        let Some(title) = title.filter(|title| ended && title != copy::NEW_CHAT) else {
            return;
        };
        if !self.unnamed.contains(id) {
            self.sync(id, super::writes::Change::Rename(title), cx);
        }
    }

    /// Pin or unpin a chat. Pinned chats sort first, in pin order.
    pub fn set_pinned(&mut self, id: &SharedString, pinned: bool, cx: &mut Context<Self>) {
        let Some(index) = self.sessions.iter().position(|s| &s.id == id) else {
            return;
        };
        self.pin_changes += 1;
        let mut session = self.sessions.remove(index);
        session.pinned = pinned;
        let pins = self.sessions.iter().take_while(|s| s.pinned).count();
        // An unpinned chat goes back to its place by last activity (CH01.8).
        let newer = |s: &SessionSummary| s.active_at > session.active_at;
        let later = match pinned {
            true => 0,
            false => self.sessions[pins..]
                .iter()
                .take_while(|s| newer(s))
                .count(),
        };
        self.sessions.insert(pins + later, session);
        if let Some(backend) = &self.backend {
            let request = backend.store.set_pinned(id, pinned);
            self.save(
                async move { request.await.map_err(|e| (e.message, Vec::new())) },
                cx,
            );
        }
        cx.notify();
    }
}
