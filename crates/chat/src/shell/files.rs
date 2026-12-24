// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Files in messages: where they are kept, given to every composer, and how
//! much of them the model of each chat has room for.

use conversation_host::FileStore;
use conversation_host::files::{HOSTED_BUDGET, LOCAL_BUDGET};
use conversation_ui::{Attachments, ConversationView};
use std::rc::Rc;
use ui::Entity;
use ui::prelude::*;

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

    /// Cut the files of the composer on screen to what its model reads: far
    /// less on this computer than on a hosted one.
    pub(super) fn budget_files(&mut self, cx: &mut Context<Self>) {
        let (files, model): (Option<Entity<Attachments>>, _) = match &self.route {
            Route::Home => (
                self.composer.read(cx).files().cloned(),
                self.model_for_new_chat(),
            ),
            Route::Project(id) => (
                self.project_composer(id)
                    .and_then(|composer| composer.read(cx).files().cloned()),
                self.model_for_new_chat(),
            ),
            Route::Session(id) => (
                self.thread(id)
                    .and_then(|thread| thread.read(cx).files().cloned()),
                self.current().and_then(|chat| chat.model.clone()),
            ),
            _ => return,
        };
        let budget = self.file_budget(model.as_deref());
        if let Some(files) = files {
            files.update(cx, |files, cx| files.set_budget(budget, cx));
        }
    }

    /// A model not known to be hosted is taken for one on this computer.
    fn file_budget(&self, model: Option<&str>) -> usize {
        let option = model.zip(self.catalog.as_ref());
        let option = option.and_then(|(id, catalog)| catalog.get(id));
        match option.is_some_and(|option| option.remote) {
            true => HOSTED_BUDGET,
            false => LOCAL_BUDGET,
        }
    }
}
