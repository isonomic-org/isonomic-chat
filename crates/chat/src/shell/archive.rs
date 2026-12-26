// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Archiving a chat: it leaves the sidebar with everything in it, and
//! comes back with Undo, or later with Restore on the Archived screen,
//! which the row at the end of the sidebar opens.

use conversation_host::{ConversationHost, FileStore, HostError, SessionEntry, SessionQuery};
use conversation_model::schema::SessionId;
use futures::channel::oneshot;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::notification::Notification;
use ui::component::{ActiveTheme as _, Sizable as _, WindowExt as _, v_flex};
use ui::extra::media_list_row::MediaListRow;
use ui::prelude::*;
use ui::{AnyElement, SharedString, Task, TestSupportExt as _, Window, div};

use super::reads::may_pass;
use super::{ChatShell, Route};
use crate::copy::archive as copy;
use crate::demo::SessionSummary;
use crate::metrics;
use crate::store::Store;

/// The archived chats, as far as they are known.
#[derive(Default)]
pub(super) struct Archive {
    /// The last archived first.
    chats: Vec<SessionSummary>,
    /// Those archived here since the host last listed the others.
    away: HashSet<SharedString>,
    failed: bool,
    /// Whether they were read, or could not be, at least once.
    read: bool,
    /// How many rows the screen shows.
    rows: usize,
    /// How many writes were begun, of any kind: an answer asked for before
    /// the last of them is out of date.
    changes: u64,
    /// Done once the last write is. The next waits for it, so an Undo can
    /// not pass the archiving it undoes.
    writing: Option<oneshot::Receiver<()>>,
    _load: Option<Task<()>>,
}

/// Names the notice of one archived chat.
struct Archived;

impl ChatShell {
    /// The archived chats, the last archived first.
    pub fn archived(&self) -> &[SessionSummary] {
        &self.archive.chats
    }

    /// Open the Archived screen, reading the chats again.
    pub fn open_archived(&mut self, cx: &mut Context<Self>) {
        self.rename = None;
        self.go(Route::Archived, cx);
        self.archive.rows = metrics::ROWS;
        // The sidebar's too: what left one list is in the other.
        self.reload(cx);
        cx.notify();
    }

    /// Whether a chat can be archived: one the host has not named yet can
    /// not, for as long as that takes.
    pub(super) fn may_archive(&self, id: &SharedString) -> bool {
        !self.unnamed.contains(id)
    }

    /// Put a chat away and offer to undo it. What it is doing goes on.
    pub fn archive_session(
        &mut self,
        id: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(at) = self.sessions.iter().position(|chat| chat.id == *id) else {
            return;
        };
        if !self.may_archive(id) {
            return;
        }
        let chat = self.sessions.remove(at);
        let title = chat.title.clone();
        self.archive.chats.retain(|other| other.id != *id);
        self.archive.chats.insert(0, chat);
        self.archive.away.insert(id.clone());
        if self.route == Route::Session(id.clone()) {
            self.new_chat(window, cx);
        } else {
            self.focus_back(window, cx);
        }
        if let Some(backend) = self.backend.clone() {
            let (chat, refused) = (id.to_string(), vec![id.clone()]);
            let (before, done) = self.next_write();
            self.save(
                async move {
                    let _done = done;
                    let _ = before.await;
                    // Noted first: archived and not noted, it would be in
                    // neither list.
                    let noted = backend.store.set_archived(&chat, true).await;
                    noted.map_err(|e| (e.message, refused.clone()))?;
                    let session = SessionId::new(chat.clone());
                    if let Err(error) = backend.host.archive(&session, true).await {
                        // With no answer it may be archived all the same,
                        // and is found by its note then.
                        if !may_pass(&error) {
                            let _ = backend.store.set_archived(&chat, false).await;
                        }
                        return Err((error.message, refused));
                    }
                    Ok(())
                },
                cx,
            );
        }
        self.marks_changed(cx);
        self.offer_undo(id.clone(), &title, window, cx);
        cx.notify();
    }

    fn offer_undo(
        &self,
        id: SharedString,
        title: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shell = cx.entity().downgrade();
        let undo = id.clone();
        let notice = Notification::info(copy::done(title))
            .id1::<Archived>(id)
            .action(move |_, _, cx| {
                let (shell, id) = (shell.clone(), undo.clone());
                Button::new("archive-undo")
                    .outline()
                    .label(copy::UNDO)
                    .on_click(cx.listener(move |notice, _, window, cx| {
                        let _ = shell.update(cx, |shell, cx| shell.restore_session(&id, cx));
                        notice.dismiss(window, cx);
                    }))
            })
            // It can be brought back from Archived just as well.
            .autohide(true);
        window.push_notification(notice, cx);
    }

    /// Bring an archived chat back to the sidebar, once the host has. One
    /// that is not archived any more, such as one deleted while its Undo
    /// was still on screen, stays as it is.
    pub fn restore_session(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        if !self.archive.chats.iter().any(|chat| chat.id == *id) {
            return;
        }
        let Some(backend) = self.backend.clone() else {
            return self.restored(id, cx);
        };
        let (chat, id) = (id.to_string(), id.clone());
        let (before, done) = self.next_write();
        self.save_then(
            async move {
                let _done = done;
                let _ = before.await;
                let session = SessionId::new(chat.clone());
                let back = backend.host.archive(&session, false).await;
                back.map_err(|e| (e.message, Vec::new()))?;
                // A note left behind lists nothing while the host has the
                // chat back, and goes with the chat.
                let _ = backend.store.set_archived(&chat, false).await;
                Ok(())
            },
            move |this, cx| this.restored(&id, cx),
            cx,
        );
    }

    fn restored(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        self.archive.away.remove(id);
        let Some(at) = self.archive.chats.iter().position(|chat| chat.id == *id) else {
            return;
        };
        let chat = self.archive.chats.remove(at);
        self.sessions.retain(|other| other.id != *id);
        self.sessions.push(chat);
        // Pinned first, the rest newest first; the host's list then says
        // exactly where, and by what name.
        self.sessions.sort_by_key(|chat| match chat.pinned {
            true => (0, 0),
            false => (1, u64::MAX - chat.active_at.unwrap_or_default()),
        });
        self.look_at(id.clone());
        self.marks_changed(cx);
        self.reload(cx);
        cx.notify();
    }

    /// Whether a host's list, as it says now, leaves this chat out.
    pub(super) fn is_away(&self, id: &SharedString) -> bool {
        self.archive.away.contains(id)
    }

    /// A write begins: what is being read now will be out of date.
    pub(super) fn write_begins(&mut self) {
        self.archive.changes += 1;
    }

    /// Whether it is known by now which chats are archived, if it can be.
    pub(super) fn archive_read(&self) -> bool {
        self.archive.read
    }

    /// Whether the archived chats could not be read.
    pub(super) fn archive_failed(&self) -> bool {
        self.archive.failed
    }

    /// What tells whether an answer is from after the last write made
    /// here: nothing while one is on its way.
    pub(super) fn writes(&self) -> Option<u64> {
        (!self.is_saving()).then_some(self.archive.changes)
    }

    /// The host lists these, asked when nothing was being changed: none of
    /// them is archived, whatever was done or refused here before.
    pub(super) fn not_archived(&mut self, listed: &[SessionEntry]) {
        self.archive.away.clear();
        let listed: HashSet<&str> = listed.iter().map(|entry| entry.id.0.as_str()).collect();
        let gone = |chat: &SessionSummary| !listed.contains(chat.id.as_ref());
        self.archive.chats.retain(gone);
    }

    /// A chat's title changed in the host.
    pub(super) fn retitle(&mut self, id: &SharedString, title: &SharedString) {
        let chats = self.sessions.iter_mut().chain(&mut self.archive.chats);
        for chat in chats.filter(|chat| chat.id == *id) {
            chat.title = title.clone();
        }
    }

    /// A chat whose delete or archiving was refused is there again.
    pub(super) fn is_back(&mut self, id: SharedString) {
        self.deleted.remove(&id);
        self.archive.away.remove(&id);
        self.look_at(id);
    }

    /// What the next write waits for, and what it drops when it is done:
    /// a chat's archiving, restoring and deleting happen in that order.
    pub(super) fn next_write(&mut self) -> (oneshot::Receiver<()>, oneshot::Sender<()>) {
        let (done, wait) = oneshot::channel();
        let before = self.archive.writing.replace(wait);
        // Nothing before it: a sender already gone does not hold it up.
        (before.unwrap_or_else(|| oneshot::channel().1), done)
    }

    /// Read which chats are archived; again while they cannot be read yet,
    /// or one was archived or restored meanwhile.
    pub(super) fn load_archived(&mut self, cx: &mut Context<Self>) {
        let Some(backend) = self.backend.clone() else {
            return;
        };
        self.archive._load = Some(cx.spawn(async move |this, cx| {
            for tries in 0.. {
                let Ok(changes) = this.update(cx, |this, _| this.archive.changes) else {
                    return;
                };
                let noted = backend.store.archived().await;
                let archived = SessionQuery {
                    archived: true,
                    ..SessionQuery::default()
                };
                // Most people have none: nothing more need be read.
                let some = noted.as_ref().is_ok_and(|noted| !noted.is_empty());
                let (listed, pins) = match some {
                    true => (
                        backend.host.list(archived).await,
                        backend.store.pins().await.unwrap_or_default(),
                    ),
                    false => (Ok(Vec::new()), Vec::new()),
                };
                let again =
                    noted.as_ref().is_err_and(may_pass) || listed.as_ref().is_err_and(may_pass);
                let done = this.update(cx, |this, cx| {
                    if this.archive.changes != changes || this.is_saving() {
                        return false;
                    }
                    this.archive.failed = noted.is_err() || listed.is_err();
                    if let (Ok(noted), Ok(listed)) = (noted, listed) {
                        let chats = archived_chats(&noted, &pins, listed);
                        // Archived in another window. The open one stays.
                        let open = this.route.clone();
                        this.sessions.retain(|chat| {
                            open == Route::Session(chat.id.clone())
                                || !chats.iter().any(|away| away.id == chat.id)
                        });
                        this.archive.chats = chats;
                        this.marks_changed(cx);
                    }
                    this.archive.read |= !again;
                    this.read_words(cx);
                    cx.notify();
                    !again
                });
                if done.unwrap_or(true) {
                    return;
                }
                let wait = metrics::read_again(tries);
                cx.background_executor().timer(wait).await;
            }
        }));
    }

    pub(super) fn render_archived(&self, cx: &mut Context<Self>) -> AnyElement {
        let quiet = cx.theme().muted_foreground;
        let screen = v_flex()
            .id("archived")
            .w_full()
            .max_w(metrics::projects_width())
            .gap_4();
        if self.archive.failed {
            return screen
                .items_start()
                .child(copy::LOAD_FAILED)
                .child(
                    Button::new("archived-retry")
                        .outline()
                        .small()
                        .label(crate::copy::TRY_AGAIN)
                        .on_click(cx.listener(|shell, _, _, cx| shell.load_archived(cx))),
                )
                .into_any_element();
        }
        let chats = &self.archive.chats;
        if chats.is_empty() {
            let none = div().text_color(quiet).child(copy::EMPTY);
            return screen.child(none).into_any_element();
        }
        let rows = chats.iter().take(self.archive.rows).map(|chat| {
            let id = chat.id.clone();
            let restore = Button::new("restore")
                .outline()
                .small()
                .label(copy::RESTORE)
                .accessibility_label(copy::restore(&chat.title))
                .on_click(cx.listener(move |shell, _, _, cx| shell.restore_session(&id, cx)));
            div()
                .id(SharedString::from(format!("archived-{}", chat.id)))
                .test_support()
                .w_full()
                .child(MediaListRow::new("row", chat.title.clone()).trailing(restore))
        });
        let rows: Vec<_> = rows.collect();
        screen
            .child(div().text_color(quiet).child(copy::NOTE))
            .child(v_flex().w_full().children(rows))
            .when(chats.len() > self.archive.rows, |this| {
                this.items_start().child(
                    Button::new("archived-more")
                        .ghost()
                        .small()
                        .label(copy::SHOW_MORE)
                        .on_click(cx.listener(|shell, _, _, cx| {
                            shell.archive.rows += metrics::ROWS;
                            cx.notify();
                        })),
                )
            })
            .into_any_element()
    }
}

/// Stop the replies of chats the host has archived for a delete: a
/// deleted chat writes no more (CH01.7). Called only once the archive
/// went, so a refused delete leaves a reply, or a question, as it was.
pub(super) async fn stop_deleted(host: &Rc<dyn ConversationHost>, sessions: &[SessionId]) {
    for session in sessions {
        let _ = host.cancel(session).await;
    }
}

/// Take what is noted of these chats off, before they are deleted: a
/// deleted chat is archived in the host too, and is never listed here. What
/// was written in them and not sent goes too, with its files.
pub(super) async fn forget(
    store: &Rc<dyn Store>,
    files: Option<&Rc<dyn FileStore>>,
    chats: &[SharedString],
) -> Result<(), HostError> {
    let noted = store.archived().await?;
    for chat in chats {
        forget_unsent(store, files, chat).await?;
        if noted.iter().any(|id| *id == chat.as_ref()) {
            store.set_archived(chat, false).await?;
        }
    }
    Ok(())
}

/// Forget what was written at a place and not sent.
pub(super) async fn forget_unsent(
    store: &Rc<dyn Store>,
    files: Option<&Rc<dyn FileStore>>,
    place: &str,
) -> Result<(), HostError> {
    let named = store.unsent().forget(place).await?;
    for file in named {
        if let Some(files) = files {
            let _ = files.delete(&file).await;
        }
    }
    Ok(())
}

/// Those the person archived among all the host has archived, the last
/// archived first. The rest were deleted, or are versions of a chat.
fn archived_chats(
    noted: &[String],
    pins: &[String],
    listed: Vec<SessionEntry>,
) -> Vec<SessionSummary> {
    let mut listed: HashMap<String, SessionEntry> = (listed.into_iter())
        .map(|entry| (entry.id.0.clone(), entry))
        .collect();
    noted
        .iter()
        .filter_map(|id| listed.remove(id))
        .map(|entry| {
            let title = entry.title.unwrap_or_else(|| crate::copy::NEW_CHAT.into());
            let pinned = pins.contains(&entry.id.0);
            SessionSummary::new(entry.id.0, title, pinned)
                .active_at(entry.updated_at)
                .on_model(entry.model)
        })
        .collect()
}
