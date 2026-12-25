// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sidebar, in the first panel beside the conversation: Search, then
//! the nav (New chat, Projects, Artifacts), then the Pinned and Recents
//! groups of chats, the newest of them first, and the archived ones behind
//! the last row; Settings at the foot, until the window's own Settings
//! shows Chat's page. Every row is the kit's, at its defaults. Closed, it leaves
//! the panel to the conversation; the window's top bar keeps the toggle.

use ui::component::button::{Button, ButtonVariants as _};
use ui::component::menu::{DropdownMenu as _, PopupMenuItem};
use ui::component::sidebar::{
    Sidebar, SidebarCollapsible, SidebarGroup, SidebarItem as _, SidebarMenu, SidebarMenuItem,
};
use ui::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use ui::prelude::*;
use ui::{Entity, SharedString, Window, div};

use super::projects::Places;
use super::{ChatShell, Route, marks, written};
use crate::demo::SessionSummary;
use crate::{NewChat, SearchChats, copy, icons, metrics};

pub(super) fn render(
    shell: &ChatShell,
    window: &mut Window,
    cx: &mut Context<ChatShell>,
) -> impl IntoElement {
    // New chat stays selected on home, under the palette too.
    let home = shell.route() == &Route::Home;
    let nav = SidebarMenu::new()
        .child(
            row(copy::SEARCH)
                .id("chat-search")
                .icon(icons::search())
                .on_click(|_, window, cx| window.dispatch_action(Box::new(SearchChats), cx)),
        )
        .child(
            row(copy::NEW_CHAT)
                .id("chat-new")
                .icon(icons::new_chat())
                .active(home)
                .on_click(|_, window, cx| window.dispatch_action(Box::new(NewChat), cx)),
        )
        .child(
            row(copy::PROJECTS)
                .id("chat-projects")
                .icon(icons::projects())
                .active(shell.in_projects())
                .on_click(cx.listener(|shell, _, _, cx| shell.open_projects(cx))),
        )
        .child(
            row(copy::artifacts::ARTIFACTS)
                .id("chat-artifacts")
                .icon(icons::artifacts())
                .active(shell.route() == &Route::Artifacts)
                .on_click(cx.listener(|shell, _, _, cx| shell.open_artifacts(cx))),
        );

    let mut sidebar = Sidebar::new("chat_sidebar")
        .collapsible(SidebarCollapsible::None)
        .w(metrics::sidebar_width())
        .h_full()
        .header(nav.render("chat-nav", window, cx));
    let (pinned, recents): (Vec<_>, Vec<_>) =
        shell.sessions().iter().partition(|session| session.pinned);
    if !pinned.is_empty() {
        sidebar = sidebar.child(group(copy::PINNED, &pinned, shell, cx));
    }
    // The open chat is always among those shown.
    let open = match shell.route() {
        Route::Session(id) => recents.iter().position(|chat| chat.id == *id),
        _ => None,
    };
    let rows = shell.rows.max(open.map_or(0, |at| at + 1));
    let more = recents.len() > rows;
    let archived =
        !shell.archived().is_empty() || shell.archive_failed() || shell.route() == &Route::Archived;
    if !recents.is_empty() {
        let shown = &recents[..rows.min(recents.len())];
        sidebar = sidebar.child(group(copy::RECENTS, shown, shell, cx));
    }
    if more || archived {
        sidebar = sidebar.child(last_rows(more.then_some(rows), archived, shell, cx));
    }
    sidebar.footer(status(shell, window, cx))
}

/// What ends the list: the next chats, and the archived ones.
fn last_rows(
    more_after: Option<usize>,
    archived: bool,
    shell: &ChatShell,
    cx: &mut Context<ChatShell>,
) -> SidebarGroup<SidebarMenu> {
    let more = more_after.map(|rows| {
        row(copy::archive::SHOW_MORE)
            .id("chats-more")
            .on_click(cx.listener(move |shell, _, _, cx| {
                shell.rows = rows + metrics::ROWS;
                cx.notify();
            }))
    });
    let archived = archived.then(|| {
        row(copy::archive::ARCHIVED)
            .id("chats-archived")
            .icon(icons::archive())
            .active(shell.route() == &Route::Archived)
            .on_click(cx.listener(|shell, _, _, cx| shell.open_archived(cx)))
    });
    SidebarGroup::new("").child(SidebarMenu::new().children(more.into_iter().chain(archived)))
}

/// One group of chat rows.
fn group(
    label: &'static str,
    sessions: &[&SessionSummary],
    shell: &ChatShell,
    cx: &mut Context<ChatShell>,
) -> SidebarGroup<SidebarMenu> {
    let selected = match shell.route() {
        Route::Session(id) => Some(id.clone()),
        _ => None,
    };
    let places = shell.places();
    let rows = sessions.iter().map(|session| {
        let places = places.of(&session.id, shell);
        let id = session.id.clone();
        let mark = shell.mark(&session.id, cx);
        let archive = shell.may_archive(&session.id);
        let write = shell.may_write_out(&session.id);
        let (view, menu_id, pinned) = (cx.entity(), session.id.clone(), session.pinned);
        let title = session.title.clone();
        let name = marks::name(mark, &title);
        row(session.title.clone())
            .id(SharedString::from(format!("chat-row-{}", session.id)))
            .icon(icons::chat())
            .accessibility_label(name)
            .active(selected.as_ref() == Some(&session.id))
            .suffix(move |_, cx| {
                h_flex()
                    .gap_2p5()
                    .children(mark.map(|mark| marks::render(mark, cx)))
                    .child(row_menu(
                        view.clone(),
                        menu_id.clone(),
                        title.clone(),
                        pinned,
                        (archive, write),
                        places.clone(),
                    ))
            })
            .on_click(
                cx.listener(move |shell, _, window, cx| shell.open_session(id.clone(), window, cx)),
            )
    });
    SidebarGroup::new(label).child(SidebarMenu::new().children(rows))
}

/// A row's menu: open, pin or unpin, rename, move to a project, copy, save,
/// archive, delete.
fn row_menu(
    view: Entity<ChatShell>,
    id: SharedString,
    title: SharedString,
    pinned: bool,
    (may_archive, may_write): (bool, Option<bool>),
    places: Places,
) -> impl IntoElement {
    Button::new(SharedString::from(format!("chat-row-menu-{id}")))
        .ghost()
        .xsmall()
        .icon(icons::more())
        .tooltip(copy::MORE)
        .accessibility_label(copy::more_for(&title))
        .dropdown_menu(move |menu, window, cx| {
            let (open, pin, rename, delete) =
                (view.clone(), view.clone(), view.clone(), view.clone());
            let (open_id, pin_id, rename_id, delete_id) =
                (id.clone(), id.clone(), id.clone(), id.clone());
            let (pin_label, pin_icon) = if pinned {
                (copy::UNPIN, icons::unpin())
            } else {
                (copy::PIN, icons::pin())
            };
            let menu = menu
                .min_w(metrics::menu_width())
                .item(
                    PopupMenuItem::new(copy::OPEN)
                        .id(SharedString::from(format!("chat-row-menu-{id}-open")))
                        .icon(icons::open())
                        .on_click(move |_, window, cx| {
                            open.update(cx, |shell, cx| {
                                shell.open_session(open_id.clone(), window, cx)
                            })
                        }),
                )
                .item(
                    PopupMenuItem::new(pin_label)
                        .id(SharedString::from(format!("chat-row-menu-{id}-pin")))
                        .icon(pin_icon)
                        .on_click(move |_, _, cx| {
                            pin.update(cx, |shell, cx| shell.set_pinned(&pin_id, !pinned, cx))
                        }),
                )
                .item(
                    PopupMenuItem::new(copy::RENAME)
                        .id(SharedString::from(format!("chat-row-menu-{id}-rename")))
                        .icon(icons::rename())
                        .on_click(move |_, window, cx| {
                            rename.update(cx, |shell, cx| {
                                shell.open_session(rename_id.clone(), window, cx);
                                shell.begin_rename(window, cx);
                            })
                        }),
                );
            let menu = places.add(menu, &id, &view, window, cx);
            let ids = format!("chat-row-menu-{id}");
            let menu = written::add_items(menu, &ids, &id, &view, may_write).item(archive_item(
                format!("chat-row-menu-{id}-archive"),
                &id,
                &view,
                may_archive,
            ));
            menu.separator().item(
                PopupMenuItem::new(copy::DELETE)
                    .id(SharedString::from(format!("chat-row-menu-{id}-delete")))
                    .destructive()
                    .icon(icons::delete())
                    .on_click(move |_, window, cx| {
                        delete.update(cx, |shell, cx| shell.confirm_delete(&delete_id, window, cx))
                    }),
            )
        })
}

/// The item that archives a chat, in a row's menu and in the title's.
pub(super) fn archive_item(
    item: impl Into<SharedString>,
    id: &SharedString,
    view: &Entity<ChatShell>,
    may: bool,
) -> PopupMenuItem {
    let (id, view) = (id.clone(), view.clone());
    PopupMenuItem::new(copy::archive::ARCHIVE)
        .id(item.into())
        .icon(icons::archive())
        .disabled(!may)
        .on_click(move |_, window, cx| {
            view.update(cx, |shell, cx| shell.archive_session(&id, window, cx))
        })
}

/// The foot of the sidebar: a failed list or a failed write, in words,
/// then Settings. An empty list shows nothing under the nav.
fn status(shell: &ChatShell, window: &mut Window, cx: &mut Context<ChatShell>) -> impl IntoElement {
    let muted = cx.theme().muted_foreground;
    let note = |id: &'static str, text: SharedString| {
        div()
            .id(id)
            .px_2()
            .py_1()
            .text_sm()
            .text_color(muted)
            .child(text)
    };
    let list = shell.load_error().map(|error| {
        v_flex()
            .gap_2()
            .child(note(
                "chats-failed",
                format!("{} {error}", copy::LIST_FAILED).into(),
            ))
            .child(
                h_flex().px_2().child(
                    Button::new("chats-retry")
                        .outline()
                        .small()
                        .label(copy::TRY_AGAIN)
                        .accessibility_label(copy::RETRY_CHATS)
                        .on_click(cx.listener(|shell, _, _, cx| shell.reload(cx))),
                ),
            )
            .into_any_element()
    });
    let settings = SidebarMenu::new().child(
        row(copy::SETTINGS)
            .id("chat-settings")
            .icon(icons::settings())
            .active(shell.route() == &Route::Settings)
            .on_click(cx.listener(|shell, _, _, cx| shell.open_settings(cx))),
    );
    v_flex()
        .w_full()
        .gap_2()
        .children(list)
        .children(
            shell
                .save_error()
                .map(|_| note("save-failed", copy::SAVE_FAILED.into())),
        )
        .child(settings.render("chat-foot", window, cx))
}

/// A row the keyboard reaches: Tab stops on it, Up and Down move along.
fn row(label: impl Into<SharedString>) -> SidebarMenuItem {
    SidebarMenuItem::new(label).focusable(true)
}
