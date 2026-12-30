// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The model a new session runs on, and the composer's menu of them.

use super::{ConversationEvent, ConversationView};
use conversation_model::ModelCatalog;
use ui::SharedString;
use ui::extra::prompt_composer::ComposerChoice;
use ui::prelude::*;

impl ConversationView {
    /// Offer the host’s model picker after a model disappears or a
    /// conversation closes. The previous conversation stays intact.
    pub fn on_new_conversation(&mut self, open: impl Fn(&mut ui::Window, &mut ui::App) + 'static) {
        self.new_chat = Some(Box::new(open));
    }

    pub(super) fn offer_model_choice(&self, message: &str) -> bool {
        self.new_chat.is_some()
            && (message == self.copy.model_unknown.as_str()
                || message == self.copy.model_unavailable.as_str()
                || message == crate::turn::MISSING_MODEL
                || message == crate::turn::PROVIDER_DOWN)
    }

    /// The models on offer, in order.
    pub fn catalog(&self) -> &ModelCatalog {
        &self.catalog
    }

    /// Keep an explicit route through catalog changes and retries. If the
    /// model is gone, let creation report that instead of changing providers.
    pub fn model(&self) -> Option<&str> {
        self.wanted
            .as_deref()
            .or_else(|| self.catalog.choose(None).map(|o| o.id.as_str()))
    }

    /// The model the session was made with, which may not be the one that
    /// was picked when the message was sent: `None` until this view has made
    /// a session, and when the preset's model runs it.
    pub fn began_on(&self) -> Option<&str> {
        self.began_on.as_deref()
    }

    /// Prefer this model for the session this view creates.
    pub fn select_model(&mut self, id: String, cx: &mut Context<Self>) {
        self.wanted = Some(id.clone());
        self.show_models(cx);
        cx.emit(ConversationEvent::ModelSelected(id.into()));
    }

    pub(super) fn load_models(&mut self, cx: &mut Context<Self>) {
        let request = self.host.models();
        self._models = Some(cx.spawn(async move |this, cx| {
            // Without a catalog only an unpicked session uses the preset.
            let catalog = request.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                this.catalog = catalog;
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
}
