// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The screens beside the chats: Settings, whose General page is Chat's own
//! ([`general`](super::general)) and whose Inference page mounts the kit's
//! inference settings, and Projects, which mounts the kit's workers
//! view; from it, a worker's transcript opens, read-only, in the kit's
//! conversation view, where the person answers what the worker asks.
//! Chat supplies the words and the sources; the kit does the rest.
//! In demo mode (no backend) both read the example sources in
//! [`demo`](crate::demo), whose workers' transcripts open on their own
//! scripted host. On a backend nothing is mounted until the platform's
//! sources are set: each screen says it is not offered yet.

use conversation_host::{InferenceSource, WorkerSource};
use conversation_model::schema::SessionId;
use conversation_ui::{ConversationView, InferenceSettings, WorkersEvent, WorkersView};
use std::rc::Rc;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::empty::{Empty, EmptyDescription, EmptyHeader};
use ui::component::setting::{SelectIndex, SettingGroup, SettingItem, SettingPage, Settings};
use ui::component::{Sizable as _, v_flex};
use ui::prelude::*;
use ui::{AnyElement, Entity, SharedString, Subscription, Window, div};

use super::general::{General, SettingsPage};
use super::{ChatShell, Route};
use crate::{copy, demo};

/// The screens' views, made once and kept while Chat is open.
pub(super) struct Screens {
    inference: Option<Entity<InferenceSettings>>,
    workers: Option<(Entity<WorkersView>, Subscription)>,
    /// Whether the workers are the demo's, whose sessions no backend has.
    demo_workers: bool,
    pub(super) transcript: Option<(SharedString, Entity<ConversationView>)>,
    pub(super) general: General,
    /// The page Settings opens on.
    pub(super) page: SettingsPage,
}

impl Screens {
    /// The demo's sources in demo mode; on a backend, none until set.
    pub(super) fn new(demo: bool, window: &mut Window, cx: &mut Context<ChatShell>) -> Self {
        if !demo {
            return Self {
                inference: None,
                workers: None,
                demo_workers: false,
                transcript: None,
                general: General::default(),
                page: SettingsPage::default(),
            };
        }
        let inference: Rc<dyn InferenceSource> = Rc::new(demo::inference());
        let workers = Rc::new(demo::workers(crate::clock::now_ms()));
        let inference = cx.new(|cx| InferenceSettings::new(inference, copy::inference(), cx));
        Self {
            inference: Some(inference),
            workers: Some(workers_view(workers, window, cx)),
            demo_workers: true,
            transcript: None,
            general: General::default(),
            page: SettingsPage::default(),
        }
    }
}

fn workers_view(
    source: Rc<dyn WorkerSource>,
    window: &mut Window,
    cx: &mut Context<ChatShell>,
) -> (Entity<WorkersView>, Subscription) {
    let view = cx.new(|cx| WorkersView::new(source, copy::workers(), cx));
    let subscription = cx.subscribe_in(&view, window, |shell, _, event, window, cx| match event {
        WorkersEvent::OpenTranscript(session) => shell.open_transcript(session.clone(), window, cx),
        // The view shows the new worker itself, and follows it live.
        WorkersEvent::Started(_) => {}
    });
    (view, subscription)
}

impl ChatShell {
    /// Read endpoints from `source` from now on.
    pub fn set_inference_source(
        &mut self,
        source: Rc<dyn InferenceSource>,
        cx: &mut Context<Self>,
    ) {
        self.screens.inference =
            Some(cx.new(|cx| InferenceSettings::new(source, copy::inference(), cx)));
        cx.notify();
    }

    /// Read projects and their workers from `source` from now on. A
    /// transcript opened from the old source closes with it: its session
    /// and host were that source's, so the screen goes back to Projects.
    pub fn set_worker_source(
        &mut self,
        source: Rc<dyn WorkerSource>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.screens.workers = Some(workers_view(source, window, cx));
        self.screens.demo_workers = false;
        self.screens.transcript = None;
        if matches!(self.route, Route::Transcript(_)) {
            self.route = Route::Projects;
        }
        cx.notify();
    }

    /// The inference settings, if a source is mounted.
    pub fn inference(&self) -> Option<&Entity<InferenceSettings>> {
        self.screens.inference.as_ref()
    }

    /// The projects' workers, if a source is mounted.
    pub fn workers(&self) -> Option<&Entity<WorkersView>> {
        self.screens.workers.as_ref().map(|(view, _)| view)
    }

    /// The open transcript, if one is open.
    pub fn transcript(&self) -> Option<&Entity<ConversationView>> {
        self.screens.transcript.as_ref().map(|(_, view)| view)
    }

    /// Open Settings, on the page last asked for: General unless
    /// [`Self::open_settings_page`] said otherwise.
    pub fn open_settings(&mut self, cx: &mut Context<Self>) {
        self.rename = None;
        self.route = Route::Settings;
        cx.notify();
    }

    /// Open Projects, reading its workers again.
    pub fn open_projects(&mut self, cx: &mut Context<Self>) {
        self.rename = None;
        self.route = Route::Projects;
        if let Some((view, _)) = &self.screens.workers {
            view.update(cx, |view, cx| view.reload(cx));
        }
        cx.notify();
    }

    /// Open a worker's transcript, on the host its source names or else
    /// Chat's own. The demo's workers only ever open on their own host.
    /// Without a host it stays on Projects.
    pub fn open_transcript(
        &mut self,
        session: SessionId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let named = self
            .screens
            .workers
            .as_ref()
            .and_then(|(view, _)| view.read(cx).transcripts());
        let host = match named {
            Some(host) => Some(host),
            None if self.screens.demo_workers => None,
            None => self.backend.as_ref().map(|b| b.host.clone()),
        };
        let Some(host) = host else {
            return;
        };
        let id = SharedString::from(session.as_str().to_string());
        let reasoning = self.general_settings().reasoning;
        let view = cx.new(|cx| {
            let mut view = ConversationView::open(host, session, copy::conversation(), window, cx);
            view.set_model_menu(false, cx);
            // A worker's transcript is read, not written in: the worker
            // owns its session, so the person neither sends nor decides.
            // What it asks the person is still theirs to answer.
            view.set_read_only(true, cx);
            view.set_answers_questions(true, cx);
            view.set_reasoning(reasoning, cx);
            view
        });
        self.rename = None;
        self.screens.transcript = Some((id.clone(), view));
        self.route = Route::Transcript(id);
        cx.notify();
    }

    pub(super) fn render_screen(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        match &self.route {
            Route::Settings => Some(self.render_settings(cx)),
            Route::Projects => Some(page(match &self.screens.workers {
                Some((view, _)) => view.clone().into_any_element(),
                None => not_offered(copy::PROJECTS_NOT_OFFERED),
            })),
            Route::Transcript(id) => Some(self.render_transcript(id, cx)),
            Route::Home | Route::Session(_) => None,
        }
    }

    fn render_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let inference = self.screens.inference.clone();
        let item = SettingItem::render(move |_, _, _| match &inference {
            Some(view) => view.clone().into_any_element(),
            None => not_offered(copy::INFERENCE_NOT_OFFERED),
        });
        // One id per page asked for, so asking for another opens on it.
        let page = self.screens.page;
        let settings = Settings::new(("chat-settings", page.index()))
            .default_selected_index(SelectIndex {
                page_ix: page.index(),
                group_ix: None,
            })
            .page(self.general_page(cx))
            .page(
                SettingPage::new(copy::INFERENCE)
                    .resettable(false)
                    .default_open(true)
                    .group(SettingGroup::new().item(item)),
            );
        div()
            .id("settings")
            .size_full()
            .child(settings)
            .into_any_element()
    }

    fn render_transcript(&self, id: &SharedString, cx: &mut Context<Self>) -> AnyElement {
        let Some((_, view)) = self
            .screens
            .transcript
            .as_ref()
            .filter(|(open, _)| open == id)
        else {
            return page(div().into_any_element());
        };
        v_flex()
            .id("transcript")
            .size_full()
            .child(
                div().px_4().child(
                    Button::new("back-to-projects")
                        .ghost()
                        .small()
                        .label(copy::BACK_TO_PROJECTS)
                        .on_click(cx.listener(|shell, _, _, cx| shell.open_projects(cx))),
                ),
            )
            .child(div().flex_1().min_h_0().w_full().child(view.clone()))
            .into_any_element()
    }
}

/// What a screen shows on a backend that does not offer its source yet.
fn not_offered(words: &'static str) -> AnyElement {
    Empty::new()
        .header(EmptyHeader::new().description(EmptyDescription::new().child(words)))
        .into_any_element()
}

/// A screen's content, scrolling, centred in the panel.
fn page(content: AnyElement) -> AnyElement {
    div()
        .id("screen")
        .size_full()
        .overflow_y_scroll()
        .flex()
        .justify_center()
        .px_6()
        .py_4()
        .child(content)
        .into_any_element()
}
