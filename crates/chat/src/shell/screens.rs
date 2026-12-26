// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The screens beside the chats: Settings, whose General page is Chat's own
//! ([`general`](super::general)), whose Inference page mounts the kit's
//! inference settings and whose Chats page deletes every chat (story 12,
//! after the same confirm as one chat's delete), and Projects, which mounts
//! the kit's workers
//! view; from it, a worker's transcript opens, read-only, in the kit's
//! conversation view, where the person answers what the worker asks, and
//! each project's coordinator thread opens in it too, written in.
//! Chat supplies the words and the sources; the kit does the rest.
//! In demo mode (no backend) both read the example sources in
//! [`demo`](crate::demo), whose workers' transcripts open on their own
//! scripted host. On a backend nothing is mounted until the platform's
//! sources are set: each screen says it is not offered yet.

use conversation_host::{ConversationHost, InferenceSource, WorkerSource};
use conversation_model::schema::SessionId;
use conversation_ui::{ConversationView, InferenceSettings, WorkersEvent, WorkersView};
use std::rc::Rc;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::empty::{Empty, EmptyDescription, EmptyHeader};
use ui::component::group_box::GroupBoxVariant;
use ui::component::setting::{
    SelectIndex, SettingField, SettingGroup, SettingItem, SettingPage, Settings,
};
use ui::component::{Disableable as _, Sizable as _, v_flex};
use ui::prelude::*;
use ui::{AnyElement, Entity, SharedString, Subscription, Window, div};

use super::general::{General, SettingsPage};
use super::{ChatShell, Route};
use crate::settings::REASONING;
use crate::{copy, demo, icons, metrics};

/// The screens' views, made once and kept while Chat is open.
pub(super) struct Screens {
    /// The page Settings opened on, and how many times it was opened: each
    /// open starts on its page, as a fresh Settings.
    settings: (SettingsPage, usize),
    inference: Option<Entity<InferenceSettings>>,
    workers: Option<(Entity<WorkersView>, Subscription)>,
    /// Whether the workers are the demo's, whose sessions no backend has.
    demo_workers: bool,
    pub(super) transcript: Option<(SharedString, Entity<ConversationView>)>,
    /// A coordinator's thread, by its session id.
    pub(super) thread: Option<(SharedString, Entity<ConversationView>)>,
    pub(super) general: General,
}

impl Screens {
    /// The demo's sources in demo mode; on a backend, none until set.
    pub(super) fn new(demo: bool, window: &mut Window, cx: &mut Context<ChatShell>) -> Self {
        if !demo {
            return Self {
                settings: Default::default(),
                inference: None,
                workers: None,
                demo_workers: false,
                transcript: None,
                thread: None,
                general: General::default(),
            };
        }
        let inference: Rc<dyn InferenceSource> = Rc::new(demo::inference());
        let workers = Rc::new(demo::workers(crate::clock::shown_ms(cx)));
        let inference = cx.new(|cx| InferenceSettings::new(inference, copy::inference(), cx));
        Self {
            settings: Default::default(),
            inference: Some(inference),
            workers: Some(workers_view(workers, window, cx)),
            demo_workers: true,
            transcript: None,
            thread: None,
            general: General::default(),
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
        // The question waits on its card in the transcript, where the
        // composer would be.
        WorkersEvent::OpenTranscript(session) | WorkersEvent::Answer(session) => {
            shell.open_transcript(session.clone(), window, cx)
        }
        // The view shows the new worker itself, and follows it live.
        WorkersEvent::Started(_) => {}
        WorkersEvent::OpenThread { session, .. } => shell.open_thread(session.clone(), window, cx),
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
    /// transcript or thread opened from the old source closes with it: its
    /// session and host were that source's, so the screen goes back to
    /// Projects.
    pub fn set_worker_source(
        &mut self,
        source: Rc<dyn WorkerSource>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.screens.workers = Some(workers_view(source, window, cx));
        self.screens.demo_workers = false;
        self.screens.transcript = None;
        self.screens.thread = None;
        if matches!(self.route, Route::Transcript(_) | Route::Thread(_)) {
            self.go(Route::Projects, cx);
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

    /// The open coordinator thread, if one is open.
    pub fn coordinator_thread(&self) -> Option<&Entity<ConversationView>> {
        self.screens.thread.as_ref().map(|(_, view)| view)
    }

    /// Open Settings, on its General page.
    pub fn open_settings(&mut self, cx: &mut Context<Self>) {
        self.open_settings_page(SettingsPage::General, cx);
    }

    /// The page Settings was last opened on.
    pub fn settings_page(&self) -> SettingsPage {
        self.screens.settings.0
    }

    /// Open Settings on `page`.
    pub fn open_settings_page(&mut self, page: SettingsPage, cx: &mut Context<Self>) {
        self.rename = None;
        self.go(Route::Settings, cx);
        self.screens.settings = (page, self.screens.settings.1 + 1);
        cx.notify();
    }

    /// Open Projects, reading them again. The demo's lists workers.
    pub fn open_projects(&mut self, cx: &mut Context<Self>) {
        self.rename = None;
        self.go(Route::Projects, cx);
        match &self.screens.workers {
            Some((view, _)) => view.update(cx, |view, cx| view.reload(cx)),
            // Another window may have changed them.
            None => self.load_projects(cx),
        }
        cx.notify();
    }

    /// The host a worker source's sessions open on: the one the source
    /// names, or else Chat's own. The demo's workers only ever open on
    /// their own host.
    fn worker_host(&self, cx: &Context<Self>) -> Option<Rc<dyn ConversationHost>> {
        let named = self
            .screens
            .workers
            .as_ref()
            .and_then(|(view, _)| view.read(cx).transcripts());
        match named {
            Some(host) => Some(host),
            None if self.screens.demo_workers => None,
            None => self.backend.as_ref().map(|b| b.host.clone()),
        }
    }

    /// Open a worker's transcript, on [`Self::worker_host`]. Without a
    /// host it stays on Projects.
    pub fn open_transcript(
        &mut self,
        session: SessionId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(host) = self.worker_host(cx) else {
            return;
        };
        let id = SharedString::from(session.as_str().to_string());
        let reasoning = REASONING.get(cx).into();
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
        self.go(Route::Transcript(id), cx);
        cx.notify();
    }

    /// Open a project's coordinator thread, on [`Self::worker_host`]: the
    /// person writes to the coordinator there, and decides what it asks.
    /// Its model is the coordinator's, so there is no model menu. Without
    /// a host it stays on Projects.
    pub fn open_thread(&mut self, session: SessionId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(host) = self.worker_host(cx) else {
            return;
        };
        let id = SharedString::from(session.as_str().to_string());
        let reasoning = REASONING.get(cx).into();
        let view = cx.new(|cx| {
            let mut view = ConversationView::open(host, session, copy::thread(), window, cx);
            view.set_model_menu(false, cx);
            view.set_reasoning(reasoning, cx);
            view
        });
        self.rename = None;
        self.screens.thread = Some((id.clone(), view));
        self.go(Route::Thread(id), cx);
        cx.notify();
    }

    pub(super) fn render_screen(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        match &self.route {
            Route::Settings => Some(self.render_settings(cx)),
            Route::Projects => Some(page(match &self.screens.workers {
                Some((view, _)) => view.clone().into_any_element(),
                None => self.render_projects(window, cx),
            })),
            Route::Project(id) => {
                let id = id.clone();
                Some(page(self.render_project(&id, window, cx)))
            }
            Route::Artifacts => Some(page(self.render_artifacts(window, cx))),
            Route::Archived => Some(page(self.render_archived(cx))),
            Route::Transcript(id) => {
                Some(self.render_opened("transcript", &self.screens.transcript, id, cx))
            }
            Route::Thread(id) => Some(self.render_opened("thread", &self.screens.thread, id, cx)),
            Route::Home | Route::Session(_) => None,
        }
    }

    fn render_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let inference = self.screens.inference.clone();
        let item = SettingItem::render(move |_, _, _| match &inference {
            Some(view) => view.clone().into_any_element(),
            None => not_offered(copy::INFERENCE_NOT_OFFERED),
        });
        let (page, opened) = self.screens.settings;
        // One id per opening, so each starts on the page asked for. As
        // the design draws it: a 236 sidebar of pages with their icons,
        // and each group of settings on a filled card.
        let settings = Settings::new(("chat-settings", opened))
            .sidebar_width(metrics::settings_sidebar_width())
            .with_group_variant(GroupBoxVariant::Fill)
            .default_selected_index(SelectIndex {
                page_ix: page.index(),
                group_ix: None,
            })
            .page(self.general_page(cx))
            .page(
                SettingPage::new(copy::INFERENCE)
                    .icon(icons::inference())
                    .resettable(false)
                    .group(SettingGroup::new().item(item)),
            )
            .page(
                SettingPage::new(copy::CHATS_PAGE)
                    .icon(icons::chat())
                    .resettable(false)
                    .group(SettingGroup::new().item(self.delete_all_item(cx))),
            );
        div()
            .id("settings")
            .size_full()
            .child(settings)
            .into_any_element()
    }

    /// Delete all chats: a destructive button that asks first. With no
    /// chats there is nothing to delete, and it is disabled.
    fn delete_all_item(&self, cx: &mut Context<Self>) -> SettingItem {
        let shell = cx.entity().downgrade();
        let none = self.sessions.is_empty();
        let field = SettingField::<SharedString>::render(move |options, _, _| {
            let shell = shell.clone();
            Button::new("delete-all-chats")
                .danger()
                .with_size(options.size())
                .label(copy::DELETE_ALL)
                .disabled(none || options.is_disabled())
                .on_click(move |_, window, cx| {
                    shell
                        .update(cx, |shell, cx| shell.confirm_delete_all(window, cx))
                        .ok();
                })
        });
        // With none, it says so rather than only greying out (CH01.12).
        let hint = match self.delete_all_words() {
            Some(none) if none == copy::DELETE_ALL_NONE => none,
            _ => copy::DELETE_ALL_HINT.to_owned(),
        };
        SettingItem::new(copy::DELETE_ALL_ITEM, field).description(hint)
    }

    /// A transcript or thread opened from Projects, with the way back.
    fn render_opened(
        &self,
        name: &'static str,
        opened: &Option<(SharedString, Entity<ConversationView>)>,
        id: &SharedString,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some((_, view)) = opened.as_ref().filter(|(open, _)| open == id) else {
            return page(div().into_any_element());
        };
        v_flex()
            .id(name)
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
        .items_start()
        .px_6()
        .py_4()
        .child(content)
        .into_any_element()
}
