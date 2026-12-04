// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The screens beside the chats: Settings, whose Inference page mounts the
//! kit's inference settings, and Projects, which mounts the kit's workers
//! view; from it, a worker's transcript opens in the kit's conversation
//! view. Chat supplies the words and the sources; the kit does the rest.
//! Until the platform's sources exist, both read the example sources in
//! [`demo`](crate::demo).

use conversation_host::{InferenceSource, WorkerSource};
use conversation_model::schema::SessionId;
use conversation_ui::{ConversationView, InferenceSettings, WorkersEvent, WorkersView};
use std::rc::Rc;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::setting::{SettingGroup, SettingItem, SettingPage, Settings};
use ui::component::{Sizable as _, v_flex};
use ui::prelude::*;
use ui::{AnyElement, Entity, SharedString, Subscription, Window, div};

use super::{ChatShell, Route};
use crate::{copy, demo};

/// The screens' views, made once and kept while Chat is open.
pub(super) struct Screens {
    inference: Entity<InferenceSettings>,
    workers: Entity<WorkersView>,
    transcript: Option<(SharedString, Entity<ConversationView>)>,
    _workers: Subscription,
}

impl Screens {
    pub(super) fn new(window: &mut Window, cx: &mut Context<ChatShell>) -> Self {
        let inference = Rc::new(demo::inference());
        let workers = Rc::new(demo::workers(crate::clock::now_ms()));
        let inference = cx.new(|cx| InferenceSettings::new(inference, copy::inference(), cx));
        let (workers, subscription) = workers_view(workers, window, cx);
        Self {
            inference,
            workers,
            transcript: None,
            _workers: subscription,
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
        self.screens.inference = cx.new(|cx| InferenceSettings::new(source, copy::inference(), cx));
        cx.notify();
    }

    /// Read projects and their workers from `source` from now on.
    pub fn set_worker_source(
        &mut self,
        source: Rc<dyn WorkerSource>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (view, subscription) = workers_view(source, window, cx);
        self.screens.workers = view;
        self.screens._workers = subscription;
        cx.notify();
    }

    /// The inference settings, as mounted.
    pub fn inference(&self) -> &Entity<InferenceSettings> {
        &self.screens.inference
    }

    /// The projects' workers, as mounted.
    pub fn workers(&self) -> &Entity<WorkersView> {
        &self.screens.workers
    }

    /// The open transcript, if one is open.
    pub fn transcript(&self) -> Option<&Entity<ConversationView>> {
        self.screens.transcript.as_ref().map(|(_, view)| view)
    }

    /// Open Settings, on its Inference page.
    pub fn open_settings(&mut self, cx: &mut Context<Self>) {
        self.rename = None;
        self.route = Route::Settings;
        cx.notify();
    }

    /// Open Projects, reading its workers again.
    pub fn open_projects(&mut self, cx: &mut Context<Self>) {
        self.rename = None;
        self.route = Route::Projects;
        self.screens.workers.update(cx, |view, cx| view.reload(cx));
        cx.notify();
    }

    /// Open a worker's transcript, on the host its source names or else
    /// Chat's own. Without either it stays on Projects.
    pub fn open_transcript(
        &mut self,
        session: SessionId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let host = self
            .screens
            .workers
            .read(cx)
            .transcripts()
            .or_else(|| self.backend.as_ref().map(|b| b.host.clone()));
        let Some(host) = host else {
            return;
        };
        let id = SharedString::from(session.as_str().to_string());
        let view = cx.new(|cx| {
            let mut view = ConversationView::open(host, session, copy::conversation(), window, cx);
            view.set_model_menu(false, cx);
            view
        });
        self.rename = None;
        self.screens.transcript = Some((id.clone(), view));
        self.route = Route::Transcript(id);
        cx.notify();
    }

    pub(super) fn render_screen(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        match &self.route {
            Route::Settings => Some(self.render_settings()),
            Route::Projects => Some(page(self.screens.workers.clone().into_any_element())),
            Route::Transcript(id) => Some(self.render_transcript(id, cx)),
            Route::Home | Route::Session(_) => None,
        }
    }

    fn render_settings(&self) -> AnyElement {
        let inference = self.screens.inference.clone();
        div()
            .id("settings")
            .size_full()
            .child(
                Settings::new("chat-settings").page(
                    SettingPage::new(copy::INFERENCE)
                        .resettable(false)
                        .default_open(true)
                        .group(
                            SettingGroup::new()
                                .item(SettingItem::render(move |_, _, _| inference.clone())),
                        ),
                ),
            )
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
