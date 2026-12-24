// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sidebar, in the first panel beside the conversation: New chat and
//! the search button, the nav (Projects), then the Pinned and Recents
//! groups of chats. Closed, it leaves the panel to the conversation; the
//! rail and the bar's toggle stay.

use ui::component::button::{Button, ButtonVariants as _};
use ui::component::menu::{DropdownMenu as _, PopupMenuItem};
use ui::component::sidebar::{
    Sidebar, SidebarCollapsible, SidebarGroup, SidebarItem as _, SidebarMenu, SidebarMenuItem,
};
use ui::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use ui::prelude::*;
use ui::{Entity, SharedString, Window, div};

use super::projects::Places;
use super::{ChatShell, Route};
use crate::demo::SessionSummary;
use crate::{NewChat, SearchChats, copy, icons, metrics};

pub(super) fn render(
    shell: &ChatShell,
    window: &mut Window,
    cx: &mut Context<ChatShell>,
) -> impl IntoElement {
    // New chat stays selected on home, under the palette too.
    let home = shell.route() == &Route::Home;
    let new_chat = SidebarMenu::new().child(
        row_padding(SidebarMenuItem::new(copy::NEW_CHAT))
            .icon(icons::new_chat())
            .active(home)
            .on_click(|_, window, cx| window.dispatch_action(Box::new(NewChat), cx)),
    );
    let search = Button::new("chat-search")
        .ghost()
        .small()
        .size(metrics::icon_button())
        .icon(icons::search())
        .tooltip(copy::SEARCH)
        .accessibility_label(copy::SEARCH)
        .on_click(|_, window, cx| window.dispatch_action(Box::new(SearchChats), cx));
    let nav = SidebarMenu::new().gap(metrics::row_gap()).child(
        row_padding(SidebarMenuItem::new(copy::PROJECTS))
            .id("chat-projects")
            .icon(icons::projects())
            .active(shell.in_projects())
            .on_click(cx.listener(|shell, _, _, cx| shell.open_projects(cx))),
    );
    let header = v_flex()
        .w_full()
        .gap(metrics::row_gap())
        .child(
            h_flex()
                .w_full()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(new_chat.render("chat-new", window, cx)),
                )
                .child(search),
        )
        .child(nav.render("chat-nav", window, cx));

    let mut sidebar = Sidebar::new("chat_sidebar")
        .collapsible(SidebarCollapsible::None)
        .w(metrics::sidebar_width())
        .h_full()
        .header_padding(metrics::header_padding())
        .content_padding(metrics::content_padding())
        .footer_padding(metrics::content_padding())
        .content_gap(metrics::row_gap())
        .header(header);
    let (pinned, recents): (Vec<_>, Vec<_>) =
        shell.sessions().iter().partition(|session| session.pinned);
    if !pinned.is_empty() {
        sidebar = sidebar.child(group(copy::PINNED, &pinned, shell, cx));
    }
    if !recents.is_empty() {
        sidebar = sidebar.child(group(copy::RECENTS, &recents, shell, cx));
    }
    sidebar.footer(status(shell, cx))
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
        let running = shell.is_running(&session.id, cx);
        let (view, row, pinned) = (cx.entity(), session.id.clone(), session.pinned);
        let title = session.title.clone();
        let name = if running {
            SharedString::from(copy::running(&title))
        } else {
            title.clone()
        };
        row_padding(SidebarMenuItem::new(session.title.clone()))
            .id(SharedString::from(format!("chat-row-{}", session.id)))
            .accessibility_label(name)
            .active(selected.as_ref() == Some(&session.id))
            .suffix(move |_, cx| {
                h_flex()
                    .gap_2p5()
                    .when(running, |this| {
                        this.child(
                            div()
                                .size(metrics::status_box())
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .id("running")
                                        .size(metrics::status_dot())
                                        .rounded_full()
                                        .bg(cx.theme().muted_foreground),
                                ),
                        )
                    })
                    .child(row_menu(
                        view.clone(),
                        row.clone(),
                        title.clone(),
                        pinned,
                        places.clone(),
                    ))
            })
            .on_click(
                cx.listener(move |shell, _, window, cx| shell.open_session(id.clone(), window, cx)),
            )
    });
    SidebarGroup::new(label)
        .padding(metrics::group_padding())
        .child(SidebarMenu::new().gap(metrics::row_gap()).children(rows))
}

/// A row's padding: 8 at the sides, 8 between icon and label.
fn row_padding(item: SidebarMenuItem) -> SidebarMenuItem {
    item.px_2()
        .gap_x_2()
        .height(metrics::row_height())
        .focusable(true)
}

/// A row's menu: open, pin or unpin, rename, move to a project, delete.
fn row_menu(
    view: Entity<ChatShell>,
    id: SharedString,
    title: SharedString,
    pinned: bool,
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
            places.add(menu, &id, &view, window, cx).separator().item(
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

/// The foot of the sidebar: an empty list, a failed list, or a
/// failed write, in words.
fn status(shell: &ChatShell, cx: &mut Context<ChatShell>) -> impl IntoElement {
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
    let list = if let Some(error) = shell.load_error() {
        Some(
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
                .into_any_element(),
        )
    } else if shell.is_loaded() && shell.sessions().is_empty() {
        Some(note("chats-empty", copy::NO_CHATS.into()).into_any_element())
    } else {
        None
    };
    v_flex().w_full().gap_2().children(list).children(
        shell
            .save_error()
            .map(|_| note("save-failed", copy::SAVE_FAILED.into())),
    )
}
