// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chat's settings as the shell follows them, and Settings › General, the
//! page that changes them inside Chat. The window keeps the values
//! ([`settings`](crate::settings)) and gets the same rows as Chat's page in
//! its own Settings; this page goes once every window draws that one. The
//! kit's view draws reasoning as set. Every setting shown does something: a
//! response style joins them once the SDK carries one (requests O25).

use conversation_host::HostError;
use conversation_ui::{ConversationView, ReasoningDisplay};
use futures::channel::oneshot;
use ui::component::setting::{SettingField, SettingGroup, SettingItem, SettingPage};
use ui::prelude::*;
use ui::{App, Entity, SharedString, Subscription, Window};

use super::ChatShell;
use super::instructions::Instructions;
use super::reads::may_pass;
use crate::settings::{self, DEFAULT_MODEL, GeneralSettings, INSTRUCTIONS, REASONING};
use crate::{Backend, copy, metrics};

/// A page of Settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsPage {
    /// Default model, reasoning and instructions.
    #[default]
    General,
    /// Where models are served from.
    Inference,
    /// The chats themselves: delete all.
    Chats,
}

impl SettingsPage {
    /// Its place in the settings' sidebar.
    pub(super) fn index(self) -> usize {
        match self {
            Self::General => 0,
            Self::Inference => 1,
            Self::Chats => 2,
        }
    }
}

/// What the shell knows of the settings beside their values.
#[derive(Default)]
pub(super) struct General {
    /// Why what an earlier Chat kept could not be read, while it cannot.
    error: Option<SharedString>,
    /// The default model an earlier Chat kept, while it is moved: a model
    /// picked meanwhile stays picked, also if the window refuses the move.
    moving_model: Option<String>,
    /// Told once the chats are listed, for a delete of all asked before.
    pub(super) delete_all_due: Option<oneshot::Sender<()>>,
    pub(super) instructions: Instructions,
    _changes: Vec<Subscription>,
}

impl ChatShell {
    /// Why the settings could not be read or kept, if they could not.
    pub fn settings_error(&self, cx: &App) -> Option<SharedString> {
        let failed = settings::any_failed(cx).then(|| copy::SETTINGS_SAVE_FAILED.into());
        self.screens.general.error.clone().or(failed)
    }

    /// Whether what an earlier Chat kept could not be read yet.
    pub fn settings_unread(&self) -> bool {
        self.screens.general.error.is_some()
    }

    /// Follow the settings, whoever changes them. A new default model is
    /// the one the next chat runs on.
    pub(super) fn follow_settings(&mut self, cx: &mut Context<Self>) {
        isonomic_app::settings::add(settings::ALL, cx);
        self.model = DEFAULT_MODEL.get(cx);
        let [first, second, third] = std::array::from_fn(|_| cx.entity().downgrade());
        let changes = vec![
            DEFAULT_MODEL.observe(cx, move |model, cx| {
                let _ = first.update(cx, |shell, cx| {
                    let moving = &shell.screens.general.moving_model;
                    let moved = model == moving || DEFAULT_MODEL.failed(cx).is_some();
                    let stays = moving.is_some() && moved && shell.model != *moving;
                    let picked = shell.model.take().filter(|_| stays);
                    if !stays {
                        shell.hosted_pick = None;
                    }
                    shell.model = picked.or_else(|| model.clone());
                    cx.notify();
                });
            }),
            REASONING.observe(cx, move |reasoning, cx| {
                let reasoning = ReasoningDisplay::from(*reasoning);
                let _ = second.update(cx, |shell, cx| shell.show_reasoning(reasoning, cx));
            }),
            INSTRUCTIONS.observe(cx, move |text, cx| {
                let _ = third.update(cx, |shell, cx| shell.instructions_changed(text, cx));
            }),
        ];
        self.screens.general._changes = changes;
    }

    /// Give the window what an earlier Chat kept in its own table, once:
    /// asked for again and again while the engine cannot answer yet, and
    /// noted as moved unless the window refused it within a second. (It has
    /// no way to say that a write was kept: requests O44.)
    pub(super) fn move_settings(&mut self, backend: &Backend, cx: &mut Context<Self>) {
        let store = backend.store.clone();
        let mut read = store.old_settings();
        cx.spawn(async move |this, cx| {
            for tries in 0.. {
                let answer = read.await;
                let again = answer.as_ref().is_err_and(may_pass);
                let Ok(moving) = this.update(cx, |this, cx| this.old_settings_read(answer, cx))
                else {
                    return;
                };
                if moving {
                    cx.background_executor()
                        .timer(metrics::settings_kept())
                        .await;
                    let _ = this.update(cx, |this, _| {
                        this.screens.general.moving_model = None;
                    });
                    if cx.update(|cx| settings::any_failed(cx)) {
                        return; // Moved again at the next start.
                    }
                    for tries in 0.. {
                        let noted = store.settings_moved().await;
                        if !noted.as_ref().is_err_and(may_pass) {
                            return;
                        }
                        cx.background_executor()
                            .timer(metrics::read_again(tries))
                            .await;
                    }
                }
                if !again {
                    return;
                }
                cx.background_executor()
                    .timer(metrics::read_again(tries))
                    .await;
                read = store.old_settings();
            }
        })
        .detach();
    }

    /// Take the old settings as the store answered. Whether there were any
    /// to move.
    fn old_settings_read(
        &mut self,
        read: Result<Option<GeneralSettings>, HostError>,
        cx: &mut Context<Self>,
    ) -> bool {
        self.screens.general.error = match &read {
            Ok(_) => None,
            Err(_) => Some(copy::SETTINGS_LOAD_FAILED.into()),
        };
        cx.notify();
        let Ok(old) = read else {
            return false;
        };
        let moving = old.is_some();
        if let Some(old) = old {
            let before = DEFAULT_MODEL.get(cx);
            old.keep_unset(cx);
            let model = DEFAULT_MODEL.get(cx);
            self.screens.general.moving_model = model.filter(|_| before.is_none());
        }
        // From now on only what the window keeps counts, empty or not.
        self.screens.general.instructions.tell(INSTRUCTIONS.get(cx));
        moving
    }

    fn show_reasoning(&mut self, reasoning: ReasoningDisplay, cx: &mut Context<Self>) {
        let transcript = self.screens.transcript.as_ref().map(|(_, view)| view);
        let thread = self.screens.thread.as_ref().map(|(_, view)| view);
        for view in self.threads.values().chain(transcript).chain(thread) {
            view.update(cx, |view, cx| view.set_reasoning(reasoning, cx));
        }
        cx.notify();
    }

    /// Delete every chat, once they are listed: the person was asked by the
    /// window, whose Settings can open Chat only to do this.
    pub fn delete_all_asked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.chats_known() {
            if !self.sessions.is_empty() {
                self.delete_all_sessions(window, cx);
            }
            return;
        }
        let (due, listed) = oneshot::channel();
        self.screens.general.delete_all_due = Some(due);
        if !self.reloading {
            self.reload(cx);
        }
        cx.spawn_in(window, async move |this, cx| {
            if listed.await.is_ok() {
                let _ = this.update_in(cx, |this, window, cx| {
                    this.delete_all_sessions(window, cx);
                });
            }
        })
        .detach();
    }

    /// Whether the chats shown are the ones the host has.
    fn chats_known(&self) -> bool {
        self.loaded && !self.reloading && self.load_error.is_none()
    }

    /// How many chats a delete of all takes, in words; none while Chat
    /// cannot say.
    pub fn delete_all_words(&self) -> Option<String> {
        if !self.chats_known() {
            return None;
        }
        if self.sessions.is_empty() {
            return Some(copy::DELETE_ALL_NONE.into());
        }
        let body = copy::delete_all_body(self.sessions.len());
        Some(match self.archived().is_empty() {
            true => body,
            false => format!("{body} {}", copy::archive::STAY),
        })
    }

    /// Show `view`'s reasoning as the settings say.
    pub(super) fn dress(&self, view: &Entity<ConversationView>, cx: &mut Context<Self>) {
        let reasoning = REASONING.get(cx).into();
        view.update(cx, |view, cx| view.set_reasoning(reasoning, cx));
    }

    /// The General page.
    pub(super) fn general_page(&self, cx: &mut Context<Self>) -> SettingPage {
        let mut models = vec![(SharedString::default(), copy::MODEL_RECOMMENDED.into())];
        if let Some(catalog) = &self.catalog {
            models.extend(
                (catalog.options().iter())
                    .map(|o| (o.id.clone().into(), copy::model_name(o).into())),
            );
        }
        let model = SettingField::scrollable_dropdown(
            models,
            |cx: &App| DEFAULT_MODEL.get(cx).unwrap_or_default().into(),
            |id: SharedString, cx: &mut App| {
                let _ = DEFAULT_MODEL.set((!id.is_empty()).then(|| id.into()), cx);
            },
        );
        let displays = ReasoningDisplay::ALL.map(|d| (d.id().into(), copy::reasoning(d).into()));
        let reasoning = SettingField::dropdown(
            displays.into(),
            |cx: &App| ReasoningDisplay::from(REASONING.get(cx)).id().into(),
            |id: SharedString, cx: &mut App| {
                let _ = REASONING.set(ReasoningDisplay::from_id(&id).into(), cx);
            },
        );
        let mut group = SettingGroup::new()
            .item(
                SettingItem::new(copy::DEFAULT_MODEL, model).description(copy::DEFAULT_MODEL_HINT),
            )
            .item(SettingItem::new(copy::REASONING, reasoning).description(copy::REASONING_HINT));
        if let Some(item) = self.instructions_item(cx) {
            group = group.item(item);
        }
        let refused = self.instructions_refused();
        let refused = refused.then(|| copy::INSTRUCTIONS_REFUSED.into());
        if let Some(error) = self.settings_error(cx).or(refused) {
            group = group.description(error);
        }
        SettingPage::new(copy::GENERAL)
            .icon(crate::icons::settings())
            .resettable(false)
            .default_open(true)
            .group(group)
    }
}
