// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Settings › General: the model new chats run on, how reasoning shows,
//! how replies are written and the location opt-in, in Isonomic UI's
//! setting fields. Chat keeps them in its store; the kit's view draws
//! reasoning as set, and the host reads the rest for each turn.

use conversation_ui::{ConversationView, ReasoningDisplay};
use ui::component::setting::{SettingField, SettingGroup, SettingItem, SettingPage};
use ui::prelude::*;
use ui::{App, Entity, SharedString};

use super::ChatShell;
use crate::settings::{GeneralSettings, Shared, Style};
use crate::{Backend, copy};

/// A page of Settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsPage {
    /// Default model, reasoning, style and location.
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
    /// Whether what the store holds was read; until then a save writes
    /// only what changed over it.
    loaded: bool,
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
    /// model is the one the next chat runs on. Until the stored settings
    /// were read, only what changed here is written over them, so a failed
    /// or late read never resets the rest.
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
        let (store, loaded) = (backend.store, self.screens.general.loaded);
        let write = async move {
            if loaded {
                return store.save_settings(&settings).await.map(|()| settings);
            }
            let merged = settings.over(store.settings().await?);
            store.save_settings(&merged).await.map(|()| merged)
        };
        // A newer save replaces one still on its way: it writes every row.
        self.screens.general._save = Some(cx.spawn(async move |this, cx| {
            let result = write.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(kept) => {
                        this.screens.general.loaded = true;
                        this.screens.general.error = None;
                        let before = this.general_settings();
                        this.apply_settings(&before, kept, cx);
                    }
                    Err(_) => this.screens.general.error = Some(copy::SETTINGS_SAVE_FAILED.into()),
                }
                cx.notify();
            });
        }));
    }

    /// Read the general settings from the store, once at the start.
    pub(super) fn load_settings(&mut self, backend: &Backend, cx: &mut Context<Self>) {
        let read = backend.store.settings();
        cx.spawn(async move |this, cx| {
            let read = read.await;
            let _ = this.update(cx, |this, cx| {
                // Changed meanwhile: that change's save reads the store itself.
                if this.screens.general.edited {
                    return;
                }
                match read {
                    Ok(settings) => {
                        this.screens.general.loaded = true;
                        let before = this.general_settings();
                        this.apply_settings(&before, settings, cx);
                    }
                    Err(_) => this.screens.general.error = Some(copy::SETTINGS_LOAD_FAILED.into()),
                }
                cx.notify();
            });
        })
        .detach();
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
                (catalog.options().iter()).map(|o| (o.id.clone().into(), o.name.clone().into())),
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

        let styles = Style::ALL.map(|s| (s.id().into(), copy::style(s).into()));
        let (read, write) = change(|s, id| s.style = Style::from_id(&id));
        let style = SettingField::dropdown(styles.into(), read(|s| s.style.id().into()), write);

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
            .item(SettingItem::new(copy::STYLE, style).description(copy::STYLE_HINT))
            .item(SettingItem::new(copy::LOCATION, location).description(copy::LOCATION_HINT));
        if let Some(error) = self.screens.general.error.clone() {
            group = group.description(error);
        }
        SettingPage::new(copy::GENERAL)
            .resettable(false)
            .default_open(true)
            .group(group)
    }
}
