// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sidebar, in the first panel beside the conversation: Search, then
//! the nav (New chat, Projects, Artifacts), then the Pinned and Recents
//! groups of chats, the newest of them first, and the archived ones behind
//! the last row. Standalone shells also show Settings at the foot. Every row is the kit's, at its defaults. Closed, it leaves
//! the panel to the conversation; the toggle leads the conversation's header.

use ui::component::alert::Alert;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::key_hint::KeyHint;
use ui::component::menu::DropdownMenu as _;
use ui::component::sidebar::{
    Sidebar, SidebarCollapsible, SidebarGroup, SidebarItem as _, SidebarMenu, SidebarMenuItem,
};
use ui::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use ui::prelude::*;
use ui::{Entity, SharedString, Window, div};

use super::chat_menu::{ChatMenu, Opener};
use super::{ChatShell, Route, marks};
use crate::demo::SessionSummary;
use crate::{NewChat, SearchChats, copy, icons, metrics};

pub(super) fn render(
    shell: &ChatShell,
    window: &mut Window,
    cx: &mut Context<ChatShell>,
) -> impl IntoElement {
    // New chat stays selected on home, under the palette too.
    let home = shell.route() == &Route::Home;
    let shortcut = KeyHint::binding_for_action(&SearchChats, Some(crate::KEY_CONTEXT), window);
    let nav = SidebarMenu::new()
        .child(
            row(copy::SEARCH)
                .id("chat-search")
                .icon(icons::search())
                .when_some(shortcut, |row, key| {
                    row.suffix(move |_, _| key.clone().appearance(false))
                })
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
    let rows = sessions.iter().map(|session| {
        let id = session.id.to_string();
        let mark = shell.mark(&session.id, cx);
        let menu = ChatMenu::of(session, shell);
        let (view, title) = (cx.entity(), session.title.clone());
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
                    .child(row_menu(view.clone(), title.clone(), menu.clone(), &id))
            })
            .on_click({
                let id = session.id.clone();
                cx.listener(move |shell, _, window, cx| shell.open_session(id.clone(), window, cx))
            })
    });
    SidebarGroup::new(label).child(SidebarMenu::new().children(rows))
}

/// A row's More button, which opens the chat's menu.
fn row_menu(
    view: Entity<ChatShell>,
    title: SharedString,
    menu: ChatMenu,
    id: &str,
) -> impl IntoElement {
    let prefix = format!("chat-row-menu-{id}");
    Button::new(SharedString::from(prefix.clone()))
        .ghost()
        .xsmall()
        .icon(icons::more())
        .tooltip(copy::MORE)
        .accessibility_label(copy::more_for(&title))
        .dropdown_menu(move |items, window, cx| {
            menu.build(items, &prefix, Opener::Row, &view, window, cx)
        })
}

/// The foot of the sidebar: a failed list or a failed write, in words,
/// then Settings outside the host window. An empty list shows nothing under the nav.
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
            .child(Alert::error(
                "chats-failed",
                SharedString::from(format!("{} {error}", copy::LIST_FAILED)),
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
                .list_is_slow()
                .then(|| note("chats-slow", copy::LIST_SLOW.into())),
        )
        .children(
            shell
                .save_error()
                .map(|_| note("save-failed", copy::SAVE_FAILED.into())),
        )
        .children(
            (shell.save_is_slow() && shell.save_error().is_none())
                .then(|| note("save-slow", copy::SAVE_SLOW.into())),
        )
        .when(!shell.window_settings, |foot| {
            foot.child(settings.render("chat-foot", window, cx))
        })
}

/// A row the keyboard reaches: Tab stops on it, Up and Down move along.
fn row(label: impl Into<SharedString>) -> SidebarMenuItem {
    SidebarMenuItem::new(label).focusable(true)
}
