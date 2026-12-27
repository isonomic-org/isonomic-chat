// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Home's composer: Isonomic UI's prompt composer at its own size,
//! the same one the thread uses. The model picker sits in its row of
//! controls, just before Send.

use conversation_host::{FileStore, UnsentStore};
use conversation_model::Prompt;
use conversation_ui::{Attachments, DraftKeeper};
use std::rc::Rc;
use ui::extra::prompt_composer::{PromptComposer, PromptComposerEvent};
use ui::prelude::*;
use ui::{
    AnyView, App, Entity, EventEmitter, Focusable as _, Pixels, SharedString, Subscription,
    TestSupportExt as _, Window, div,
};

use crate::{copy, metrics};

/// What the composer reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComposerEvent {
    /// The person sent this: its words trimmed, never empty without a file.
    Submit(Prompt),
}

/// Home's composer.
pub struct Composer {
    field: Entity<PromptComposer>,
    files: Option<Entity<Attachments>>,
    draft: Option<Entity<DraftKeeper>>,
    _subscription: Subscription,
}

impl EventEmitter<ComposerEvent> for Composer {}

impl Composer {
    /// A composer with the home placeholder.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| {
            let mut field = PromptComposer::new(copy::COMPOSER_HOME, window, cx);
            field.set_dictation(false, cx);
            field.set_max_chars(Some(conversation_host::files::WORDS_MOST), cx);
            // Until files have somewhere to be kept.
            field.set_attach(false, cx);
            field
        });
        let subscription = cx.subscribe(&field, |this, _, event, cx| match event {
            PromptComposerEvent::Submit { text, .. } => {
                let text = text.trim().to_owned();
                let prompt = match &this.files {
                    Some(files) => files.update(cx, |files, cx| files.take(text, cx)),
                    None => text.into(),
                };
                if !prompt.is_empty() {
                    cx.emit(ComposerEvent::Submit(prompt));
                }
            }
            PromptComposerEvent::Changed(_) => cx.notify(),
            _ => {}
        });
        Self {
            field,
            files: None,
            draft: None,
            _subscription: subscription,
        }
    }

    /// Home's composer, which stands taller than a chat's (CH-01).
    pub fn home(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut composer = Self::new(window, cx);
        composer.set_min_height(Some(metrics::home_composer_height()), cx);
        composer
    }

    /// Lets messages carry files, kept in `store`.
    pub fn set_files(&mut self, store: Rc<dyn FileStore>, cx: &mut Context<Self>) {
        let words = copy::conversation().files;
        self.files = Some(Attachments::new(store, words, &self.field, cx));
        if let Some(draft) = &self.draft {
            draft.update(cx, |draft, cx| draft.set_files(self.files.clone(), cx));
        }
    }

    /// Keeps what is written here at `place` in `store`, and puts back what
    /// was kept there.
    pub fn keep_draft(
        &mut self,
        store: Rc<dyn UnsentStore>,
        place: &str,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let (field, files) = (self.field.clone(), self.files.clone());
        let draft = DraftKeeper::new(store, field, files, window, cx);
        draft.update(cx, |draft, cx| draft.set_place(place, cx));
        self.draft = Some(draft);
    }

    /// Keeps nothing more: what this belongs to is going away.
    pub fn stop_keeping(&mut self, cx: &mut Context<Self>) {
        if let Some(draft) = self.draft.take() {
            draft.update(cx, |draft, cx| draft.stop(cx));
        }
    }

    /// The files of the message being written, once Chat keeps files.
    pub fn files(&self) -> Option<&Entity<Attachments>> {
        self.files.as_ref()
    }

    /// The current text.
    pub fn text(&self, cx: &App) -> SharedString {
        self.field.read(cx).text(cx)
    }

    /// Whether it has the keyboard.
    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.field
            .read(cx)
            .focus_handle(cx)
            .contains_focused(window, cx)
    }

    /// Replaces the text and moves focus to the field.
    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = text.to_owned();
        self.field
            .update(cx, |field, cx| field.set_text(text, window, cx));
        if let Some(draft) = &self.draft {
            draft.update(cx, |draft, cx| draft.touch(cx));
        }
        self.focus(window, cx);
        cx.notify();
    }

    /// Changes the placeholder (home and thread differ).
    pub fn set_placeholder(
        &mut self,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.field.update(cx, |field, cx| {
            field.set_placeholder(text.into(), window, cx)
        });
    }

    /// Puts `view` in the row of controls, just before Send.
    pub fn set_trailing(&mut self, view: Option<AnyView>, cx: &mut Context<Self>) {
        self.field
            .update(cx, |field, cx| field.set_trailing_slot(view, cx));
    }

    /// Holds the composer at least this tall, the room under the text.
    pub fn set_min_height(&mut self, height: Option<Pixels>, cx: &mut Context<Self>) {
        self.field
            .update(cx, |field, cx| field.set_min_height(height, cx));
    }

    /// Moves focus to the field.
    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.field.clone();
        field.update(cx, |field, cx| field.focus(window, cx));
    }
}

impl Render for Composer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("composer")
            .test_support()
            .w_full()
            .max_w(metrics::content_max_width())
            .child(self.field.clone())
    }
}
