// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writes to the host and to Chat's store: a rename, a delete, a pin. A
//! write that fails says why and the list loads again. A chat deleted
//! while the host has not named its session yet is archived once it has.

use conversation_model::schema::SessionId;
use conversation_ui::ConversationView;
use ui::prelude::*;
use ui::{Entity, SharedString};

use super::archive::forget;
use super::{ChatShell, Route};
use crate::metrics;

impl ChatShell {
    /// Drop a deleted chat's conversation. `false` for a chat still under
    /// its local id, which the host does not know: there is nothing to
    /// tell the host yet. Its conversation is kept, out of sight, until
    /// the host names its session ([`Self::archive_left`]) or refuses it.
    pub(super) fn drop_thread(&mut self, id: &SharedString, cx: &mut Context<Self>) -> bool {
        self.read_words(cx);
        self.shown.retain(|shown| shown != id);
        let thread = self.threads.remove(id);
        if let Some(thread) = &thread {
            thread.update(cx, |thread, cx| thread.stop_keeping(cx));
            self.stop_reply(thread, cx);
        }
        if !self.unnamed.remove(id) {
            return true;
        }
        if let Some(thread) = thread.filter(|_| self.backend.is_some()) {
            self.leaving.insert(id.clone(), thread);
        }
        false
    }

    /// A deleted chat's reply stops with it (CH01.7). Its view stops it,
    /// behind any send still on its way, so it is kept until the reply
    /// ends, or for as long as a stop may take.
    fn stop_reply(&self, thread: &Entity<ConversationView>, cx: &mut Context<Self>) {
        let busy = |thread: &ConversationView| thread.input_state().is_busy();
        if !busy(thread.read(cx)) {
            return;
        }
        thread.update(cx, |thread, cx| thread.stop(cx));
        let thread = thread.clone();
        cx.spawn(async move |_, cx| {
            for _ in 0..metrics::STOP_TRIES {
                if !thread.read_with(cx, |thread, _| busy(thread)) {
                    break;
                }
                cx.background_executor().timer(metrics::stop_wait()).await;
            }
            drop(thread);
        })
        .detach();
    }

    /// A chat deleted under its local id now has a session: archive it,
    /// so no reload brings it back.
    pub(super) fn archive_left(&mut self, named: SharedString, cx: &mut Context<Self>) {
        self.deleted.insert(named.clone());
        self.sync(&named, Change::Delete, cx);
        cx.notify();
    }

    /// Tell the host about a rename or a delete of a stored chat. A deleted
    /// chat is archived in the host and loses its pin.
    pub(super) fn sync(&mut self, id: &SharedString, change: Change, cx: &mut Context<Self>) {
        let Some(backend) = &self.backend else {
            return;
        };
        let session = SessionId::new(id.to_string());
        let Change::Rename(title) = change else {
            return self.delete_stored(id.clone(), cx);
        };
        let request = backend.host.rename(&session, title);
        self.save(
            async move { request.await.map_err(|e| (e.message, Vec::new())) },
            cx,
        );
    }

    /// Delete one chat in the host. A delete the host refused is undone;
    /// one archived but not unpinned stays done (an archived chat is not
    /// listed, pinned or not).
    fn delete_stored(&mut self, id: SharedString, cx: &mut Context<Self>) {
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let files = self.files.clone();
        let (before, done) = self.next_write();
        self.save(
            async move {
                let _done = done;
                let _ = before.await;
                let session = SessionId::new(id.to_string());
                let gone = async {
                    forget(&backend.store, files.as_ref(), std::slice::from_ref(&id)).await?;
                    backend.host.archive(&session, true).await
                };
                gone.await.map_err(|e| (e.message, vec![id.clone()]))?;
                let unpin = backend.store.set_pinned(&id, false).await;
                unpin.map_err(|e| (e.message, Vec::new()))
            },
            cx,
        );
    }

    /// Whether a change is still being written.
    pub fn is_saving(&self) -> bool {
        self.saving > 0
    }

    /// The last write that failed, if any; cleared by the next success.
    pub fn save_error(&self) -> Option<&SharedString> {
        self.save_error.as_ref()
    }

    /// Run a write and keep count of the ones in flight. A write that fails
    /// says why, and the list loads again, so the sidebar shows what the
    /// host and the store hold rather than the change that did not land; a
    /// chat whose delete failed comes back.
    pub(super) fn save(
        &mut self,
        write: impl Future<Output = Result<(), (String, Vec<SharedString>)>> + 'static,
        cx: &mut Context<Self>,
    ) {
        self.save_then(write, |_, _| {}, cx);
    }

    /// The same, and `then` once it is kept.
    pub(super) fn save_then(
        &mut self,
        write: impl Future<Output = Result<(), (String, Vec<SharedString>)>> + 'static,
        then: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.saving += 1;
        self.write_begins();
        cx.spawn(async move |this, cx| {
            let result = write.await;
            let _ = this.update(cx, |this, cx| {
                this.saving -= 1;
                match result {
                    Ok(()) => {
                        this.save_error = None;
                        then(this, cx);
                        // A chat may be gone, or back.
                        this.read_words(cx);
                    }
                    Err((message, restore)) => {
                        this.save_error = Some(message.into());
                        for id in restore {
                            this.is_back(id);
                        }
                        this.reload(cx);
                        if this.route == Route::Artifacts {
                            this.load_artifacts(cx);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

/// A change to a stored chat.
pub(super) enum Change {
    Rename(String),
    Delete,
}
