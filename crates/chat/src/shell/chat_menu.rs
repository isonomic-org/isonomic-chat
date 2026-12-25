// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A chat's menu, the same behind its row in the sidebar and behind its
//! title in the conversation's header: open (from a row), pin or unpin,
//! rename, move to a project, copy, save, archive, delete.

use ui::component::menu::{PopupMenu, PopupMenuItem};
use ui::prelude::*;
use ui::{App, ClickEvent, Entity, SharedString, Window};

use super::projects::Places;
use super::{ChatShell, written};
use crate::demo::SessionSummary;
use crate::{copy, icons, metrics};

/// Where the menu opens from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Opener {
    /// A row in the sidebar: the menu starts with Open, and Rename opens
    /// the chat first.
    Row,
    /// The open chat's title.
    Title,
}

/// What a chat's menu needs, read from the shell while drawing.
#[derive(Clone)]
pub(super) struct ChatMenu {
    id: SharedString,
    pinned: bool,
    may_archive: bool,
    may_write: Option<bool>,
    places: Places,
}

impl ChatMenu {
    pub(super) fn of(session: &SessionSummary, shell: &ChatShell) -> Self {
        Self {
            id: session.id.clone(),
            pinned: session.pinned,
            may_archive: shell.may_archive(&session.id),
            may_write: shell.may_write_out(&session.id),
            places: shell.places().of(&session.id, shell),
        }
    }

    /// Fill `menu`. Each item's id is `prefix` and the item's name.
    pub(super) fn build(
        &self,
        menu: PopupMenu,
        prefix: &str,
        from: Opener,
        view: &Entity<ChatShell>,
        window: &mut Window,
        cx: &mut Context<PopupMenu>,
    ) -> PopupMenu {
        let item_id = |name: &str| SharedString::from(format!("{prefix}-{name}"));
        let on_shell =
            |act: fn(&mut ChatShell, &SharedString, &mut Window, &mut Context<ChatShell>)| {
                let (view, id) = (view.clone(), self.id.clone());
                move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                    view.update(cx, |shell, cx| act(shell, &id, window, cx))
                }
            };
        let mut menu = menu.min_w(metrics::menu_width());
        if from == Opener::Row {
            menu = menu.item(
                PopupMenuItem::new(copy::OPEN)
                    .id(item_id("open"))
                    .icon(icons::open())
                    .on_click(on_shell(|shell, id, window, cx| {
                        shell.open_session(id.clone(), window, cx)
                    })),
            );
        }
        let (pin_label, pin_icon) = if self.pinned {
            (copy::UNPIN, icons::unpin())
        } else {
            (copy::PIN, icons::pin())
        };
        let pin = if self.pinned {
            on_shell(|shell, id, _, cx| shell.set_pinned(id, false, cx))
        } else {
            on_shell(|shell, id, _, cx| shell.set_pinned(id, true, cx))
        };
        let rename = match from {
            Opener::Row => on_shell(|shell, id, window, cx| {
                shell.open_session(id.clone(), window, cx);
                shell.begin_rename(window, cx);
            }),
            Opener::Title => on_shell(|shell, _, window, cx| shell.begin_rename(window, cx)),
        };
        let menu = menu
            .item(
                PopupMenuItem::new(pin_label)
                    .id(item_id("pin"))
                    .icon(pin_icon)
                    .on_click(pin),
            )
            .item(
                PopupMenuItem::new(copy::RENAME)
                    .id(item_id("rename"))
                    .icon(icons::rename())
                    .on_click(rename),
            );
        let menu = self.places.add(menu, &self.id, view, window, cx);
        written::add_items(menu, prefix, &self.id, view, self.may_write)
            .item(
                PopupMenuItem::new(copy::archive::ARCHIVE)
                    .id(item_id("archive"))
                    .icon(icons::archive())
                    .disabled(!self.may_archive)
                    .on_click(on_shell(|shell, id, window, cx| {
                        shell.archive_session(id, window, cx)
                    })),
            )
            .separator()
            .item(
                PopupMenuItem::new(copy::DELETE)
                    .id(item_id("delete"))
                    .destructive()
                    .icon(icons::delete())
                    .on_click(on_shell(|shell, id, window, cx| {
                        shell.confirm_delete(id, window, cx)
                    })),
            )
    }
}
