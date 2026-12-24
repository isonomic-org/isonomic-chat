// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Files in messages: where they are kept, given to every composer, and how
//! much of them the model of each chat has room for.

use conversation_host::FileStore;
use conversation_host::files::{HOSTED_BUDGET, LOCAL_BUDGET};
use conversation_ui::{Attachments, ConversationView};
use std::rc::Rc;
use ui::prelude::*;
use ui::{App, Entity, Window};

use super::{ChatShell, Route};
use crate::composer::Composer;

impl ChatShell {
    /// Lets messages carry files, kept in `store`.
    pub fn set_files(&mut self, store: Rc<dyn FileStore>, cx: &mut Context<Self>) {
        self.files = Some(store);
        let home = self.composer.clone();
        self.give_files(&home, cx);
    }

    pub(super) fn give_files(&self, composer: &Entity<Composer>, cx: &mut Context<Self>) {
        if let Some(store) = self.files.clone() {
            composer.update(cx, |composer, cx| composer.set_files(store, cx));
        }
    }

    pub(super) fn give_thread_files(
        &self,
        thread: &Entity<ConversationView>,
        cx: &mut Context<Self>,
    ) {
        if let Some(store) = self.files.clone() {
            thread.update(cx, |thread, cx| thread.set_files(store, cx));
        }
    }

    /// Lets messages wait in a chat, and keeps them and its draft.
    pub(super) fn keep_unsent(
        &self,
        thread: &Entity<ConversationView>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(backend) = &self.backend {
            let store = backend.store.unsent();
            thread.update(cx, |thread, cx| thread.set_unsent(store, window, cx));
        }
    }

    /// The files on the composer on screen, once Chat keeps files.
    pub fn files(&self, cx: &App) -> Option<Entity<Attachments>> {
        match &self.route {
            Route::Home => self.composer.read(cx).files().cloned(),
            Route::Project(id) => self.project_composer(id)?.read(cx).files().cloned(),
            Route::Session(id) => self.thread(id)?.read(cx).files().cloned(),
            _ => None,
        }
    }

    /// Cut the files on the composer on screen to what its model reads: far
    /// less on this computer than on a hosted one.
    pub(super) fn budget_files(&mut self, cx: &mut Context<Self>) {
        let Some(files) = self.files(cx) else {
            return;
        };
        let model = match &self.route {
            Route::Session(_) => self.current().and_then(|chat| chat.model.clone()),
            _ => self.model_for_new_chat(),
        };
        let budget = self.file_budget(model.as_deref());
        files.update(cx, |files, cx| files.set_budget(budget, cx));
    }

    /// A model not known to be hosted is taken for one on this computer.
    fn file_budget(&self, model: Option<&str>) -> usize {
        match self.is_hosted(model) {
            true => HOSTED_BUDGET,
            false => LOCAL_BUDGET,
        }
    }

    pub(super) fn is_hosted(&self, model: Option<&str>) -> bool {
        let option = model.zip(self.catalog.as_ref());
        let option = option.and_then(|(id, catalog)| catalog.get(id));
        option.is_some_and(|option| option.remote)
    }
}
