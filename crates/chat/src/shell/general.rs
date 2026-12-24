// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Settings › General: the model new chats run on, how reasoning shows,
//! the location opt-in and the person's instructions, in Isonomic UI's setting fields. Chat keeps
//! them in its store; the kit's view draws reasoning as set, and the host
//! reads the opt-in for each new chat. Every setting shown does something:
//! a response style joins them once the SDK carries one (requests O25).

use conversation_host::HostError;
use conversation_ui::{ConversationView, ReasoningDisplay};
use ui::component::setting::{SettingField, SettingGroup, SettingItem, SettingPage};
use ui::prelude::*;
use ui::{App, Entity, SharedString};

use super::ChatShell;
use super::instructions::Instructions;
use super::reads::may_pass;
use crate::settings::{GeneralSettings, Shared};
use crate::{Backend, copy, metrics};

/// A page of Settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsPage {
    /// Default model, reasoning and location.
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

/// The general settings as the shell holds them.
#[derive(Default)]
pub(super) struct General {
    pub(super) settings: Shared,
    /// Why the settings could not be read or kept, until the next save.
    pub(super) error: Option<SharedString>,
    /// Changed here, so a late read never undoes the change.
    edited: bool,
    /// What the store was last known to hold, the defaults until it was
    /// read: a save writes only what differs from it.
    kept: GeneralSettings,
    pub(super) instructions: Instructions,
    _save: Option<ui::Task<()>>,
}

impl ChatShell {
    /// The general settings as they are now.
    pub fn general_settings(&self) -> GeneralSettings {
        self.screens.general.settings.borrow().clone()
    }

    /// Why the general settings could not be read or kept, if they could not.
    pub fn settings_error(&self) -> Option<&SharedString> {
        self.screens.general.error.as_ref()
    }

    /// Keep the general settings in `shared` from now on, so the host reads
    /// them for each turn. What is set now moves into it.
    pub fn share_settings(&mut self, shared: Shared) {
        *shared.borrow_mut() = self.general_settings();
        self.screens.general.settings = shared;
    }

    /// Change the general settings, apply them and keep them. A new default
    /// model is the one the next chat runs on. Only what
    /// changed here is written over what the store holds, so a failed or
    /// late read, or another window's change, never resets the rest.
    pub fn set_general_settings(&mut self, settings: GeneralSettings, cx: &mut Context<Self>) {
        let before = self.general_settings();
        if before == settings {
            return;
        }
        self.screens.general.edited = true;
        self.apply_settings(&before, settings.clone(), cx);
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let (store, before) = (backend.store, self.screens.general.kept.clone());
        let write = async move {
            let merged = settings.over(&before, store.settings().await?);
            store.save_settings(&merged).await.map(|()| merged)
        };
        // A newer save replaces one still on its way: it writes its changes
        // too, since they differ from what was last kept.
        self.screens.general._save = Some(cx.spawn(async move |this, cx| {
            let result = write.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(kept) => {
                        this.screens.general.kept = kept.clone();
                        this.screens.general.error = None;
                        let before = this.general_settings();
                        this.instructions_kept(kept.instructions.clone(), false, cx);
                        this.apply_settings(&before, kept, cx);
                    }
                    Err(_) => this.screens.general.error = Some(copy::SETTINGS_SAVE_FAILED.into()),
                }
                cx.notify();
            });
        }));
    }

    /// Read the general settings from the store at the start, again and
    /// again while the engine cannot answer yet.
    pub(super) fn load_settings(&mut self, backend: &Backend, cx: &mut Context<Self>) {
        let store = backend.store.clone();
        let mut read = store.settings();
        cx.spawn(async move |this, cx| {
            for tries in 0.. {
                let answer = read.await;
                let again = answer.as_ref().is_err_and(may_pass);
                let shown = this.update(cx, |this, cx| this.settings_read(answer, cx));
                if !again || !shown.unwrap_or(false) {
                    return;
                }
                cx.background_executor()
                    .timer(metrics::read_again(tries))
                    .await;
                read = store.settings();
            }
        })
        .detach();
    }

    /// Take the settings as the store answered. `false` once they were
    /// changed here: that change's save reads the store itself.
    fn settings_read(
        &mut self,
        read: Result<GeneralSettings, HostError>,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.screens.general.edited {
            return false;
        }
        match read {
            Ok(settings) => {
                self.screens.general.kept = settings.clone();
                self.screens.general.error = None;
                let before = self.general_settings();
                self.instructions_kept(settings.instructions.clone(), true, cx);
                // A model picked while they were on their way stays picked.
                let picked = self.model.clone();
                self.apply_settings(&before, settings, cx);
                self.model = picked.or(self.model.take());
            }
            Err(_) => self.screens.general.error = Some(copy::SETTINGS_LOAD_FAILED.into()),
        }
        cx.notify();
        true
    }

    fn apply_settings(
        &mut self,
        before: &GeneralSettings,
        settings: GeneralSettings,
        cx: &mut Context<Self>,
    ) {
        if settings.default_model != before.default_model {
            self.model = settings.default_model.clone();
        }
        let reasoning = settings.reasoning;
        *self.screens.general.settings.borrow_mut() = settings;
        if reasoning != before.reasoning {
            let transcript = self.screens.transcript.as_ref().map(|(_, view)| view);
            let thread = self.screens.thread.as_ref().map(|(_, view)| view);
            for view in self.threads.values().chain(transcript).chain(thread) {
                view.update(cx, |view, cx| view.set_reasoning(reasoning, cx));
            }
        }
        cx.notify();
    }

    /// Show `view`'s reasoning as the settings say.
    pub(super) fn dress(&self, view: &Entity<ConversationView>, cx: &mut Context<Self>) {
        let reasoning = self.general_settings().reasoning;
        view.update(cx, |view, cx| view.set_reasoning(reasoning, cx));
    }

    /// The General page.
    pub(super) fn general_page(&self, cx: &mut Context<Self>) -> SettingPage {
        let shell = cx.entity().downgrade();
        let shared = self.screens.general.settings.clone();
        // Change one setting through the shell, which applies and keeps it.
        let change = move |edit: fn(&mut GeneralSettings, SharedString)| {
            let (shell, shared) = (shell.clone(), shared.clone());
            let read = move |pick: fn(&GeneralSettings) -> SharedString| {
                let shared = shared.clone();
                move |_: &App| pick(&shared.borrow())
            };
            let write = move |value: SharedString, cx: &mut App| {
                let _ = shell.update(cx, |shell, cx| {
                    let mut settings = shell.general_settings();
                    edit(&mut settings, value);
                    shell.set_general_settings(settings, cx);
                });
            };
            (read, write)
        };

        let mut models = vec![(SharedString::default(), copy::MODEL_RECOMMENDED.into())];
        if let Some(catalog) = &self.catalog {
            models.extend(
                (catalog.options().iter())
                    .map(|o| (o.id.clone().into(), copy::model_name(o).into())),
            );
        }
        let (read, write) = change(|s, id| s.default_model = (!id.is_empty()).then(|| id.into()));
        let model = SettingField::scrollable_dropdown(
            models,
            read(|s| s.default_model.clone().unwrap_or_default().into()),
            write,
        );

        let displays = ReasoningDisplay::ALL.map(|d| (d.id().into(), copy::reasoning(d).into()));
        let (read, write) = change(|s, id| s.reasoning = ReasoningDisplay::from_id(&id));
        let reasoning =
            SettingField::dropdown(displays.into(), read(|s| s.reasoning.id().into()), write);

        let (shell, shared) = (
            cx.entity().downgrade(),
            self.screens.general.settings.clone(),
        );
        let location = SettingField::switch(
            move |_| shared.borrow().share_location,
            move |on, cx| {
                let _ = shell.update(cx, |shell, cx| {
                    let mut settings = shell.general_settings();
                    settings.share_location = on;
                    shell.set_general_settings(settings, cx);
                });
            },
        );

        let mut group = SettingGroup::new()
            .item(
                SettingItem::new(copy::DEFAULT_MODEL, model).description(copy::DEFAULT_MODEL_HINT),
            )
            .item(SettingItem::new(copy::REASONING, reasoning).description(copy::REASONING_HINT))
            .item(SettingItem::new(copy::LOCATION, location).description(copy::LOCATION_HINT));
        if let Some(item) = self.instructions_item(cx) {
            group = group.item(item);
        }
        let refused = self.instructions_refused();
        let refused = refused.then(|| copy::INSTRUCTIONS_REFUSED.into());
        if let Some(error) = self.screens.general.error.clone().or(refused) {
            group = group.description(error);
        }
        SettingPage::new(copy::GENERAL)
            .icon(crate::icons::settings())
            .resettable(false)
            .default_open(true)
            .group(group)
    }
}
