// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A chat copied or saved as Markdown, from its menus: read anew from its
//! log, in the version on show, whether or not it is open.

use conversation_host::kept::ArtifactKind;
use conversation_host::{HostError, read_conversation};
use conversation_model::schema::SessionId;
use conversation_model::{Sides, written};
use futures::future::{Either, select};
use ui::component::WindowExt as _;
use ui::component::menu::{PopupMenu, PopupMenuItem};
use ui::component::notification::Notification;
use ui::prelude::*;
use ui::{ClipboardItem, Entity, SharedString, Window};

use super::ChatShell;
use super::links::has_layers;
use crate::{copy, icons, metrics};

/// Where a chat's text goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Out {
    /// To the clipboard.
    Copied,
    /// To a file the person picks.
    Saved,
}

/// The two items, in a row's menu and in the title's; their ids begin with
/// `menu`. None where [`ChatShell::may_write_out`] has no answer.
pub(super) fn add_items(
    items: PopupMenu,
    menu: &str,
    id: &SharedString,
    view: &Entity<ChatShell>,
    may: Option<bool>,
) -> PopupMenu {
    let Some(may) = may else {
        return items;
    };
    let item = |name: &str, label: &'static str, icon, out| {
        let (id, view) = (id.clone(), view.clone());
        PopupMenuItem::new(label)
            .id(SharedString::from(format!("{menu}-{name}")))
            .icon(icon)
            .disabled(!may)
            .on_click(move |_, window, cx| {
                view.update(cx, |shell, cx| shell.write_out(&id, out, window, cx))
            })
    };
    let copied = item("copy", copy::written::COPY, icons::duplicate(), Out::Copied);
    let saved = item("save", copy::written::SAVE, icons::save(), Out::Saved);
    items.item(copied).item(saved)
}

impl ChatShell {
    /// Whether a chat can be written out now: the host has it. `None` for
    /// the examples, which have no host.
    pub(super) fn may_write_out(&self, id: &SharedString) -> Option<bool> {
        let kept = self.backend.is_some();
        kept.then(|| !self.unnamed.contains(id))
    }

    /// Copy a chat, or save it, as Markdown.
    pub(super) fn write_out(
        &mut self,
        id: &SharedString,
        out: Out,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let chat = self.sessions.iter().find(|chat| chat.id == *id);
        let (Some(chat), Some(true), Some(backend)) = (chat, self.may_write_out(id), &self.backend)
        else {
            return;
        };
        let (title, host) = (chat.title.clone(), backend.host.clone());
        let root = SessionId::new(id.to_string());
        let shown = self.threads.get(id);
        let shown = shown.and_then(|thread| thread.read(cx).shown_session());
        let limit = cx.background_executor().timer(metrics::words_limit());
        cx.spawn_in(window, async move |this, cx| {
            let read = Box::pin(read_conversation(&*host, &root, shown.as_ref()));
            let turns = match select(read, limit).await {
                Either::Left((turns, _)) => turns,
                Either::Right(_) => Err(HostError::new("timed_out", "The log took too long.")),
            };
            let _ = this.update_in(cx, |this, window, cx| {
                let Ok(turns) = turns else {
                    return say(Notification::error(copy::written::FAILED), window, cx);
                };
                let sides = Sides {
                    person: copy::written::YOU,
                    other: copy::written::CHAT,
                };
                let text = written(&title, &turns, sides);
                match out {
                    Out::Copied => {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                        say(Notification::info(copy::written::COPIED), window, cx);
                    }
                    Out::Saved => {
                        let name = conversation_ui::file_name(&title, ArtifactKind::Document, None);
                        this.save_file(name.into(), text.into(), cx);
                    }
                }
            });
        })
        .detach();
    }
}

fn say(what: Notification, window: &mut Window, cx: &mut Context<ChatShell>) {
    if has_layers(window) {
        window.push_notification(what, cx);
    }
}
