// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The headers inside the panels. Over the conversation: the open chat's
//! title, its menu behind the chevron beside it, or the screen's name
//! (nothing on home), and the second pane's toggle at the right. Over the
//! second pane: its name and its close button. With the sidebar closed,
//! the conversation's header starts with the button that opens it again.

use ui::component::Sizable as _;
use ui::component::app_bar::{AppBar, AppBarAction};
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::input::Input;
use ui::component::menu::{DropdownMenu as _, PopupMenuItem};
use ui::prelude::*;
use ui::{AnyElement, TestSupportExt as _, div};

use super::{ChatShell, Route, written};
use crate::{ToggleSecondPane, ToggleSidebar, copy, icons, metrics};

/// The conversation's header.
pub(super) fn conversation(shell: &ChatShell, cx: &mut Context<ChatShell>) -> impl IntoElement {
    let name = if shell.second_pane_open() {
        copy::CLOSE_SECOND_PANE
    } else {
        copy::OPEN_SECOND_PANE
    };
    let header = AppBar::new("chat_header")
        .bordered(false)
        .when(!shell.sidebar_open(), |header| {
            header.navigation(
                Button::new("sidebar-toggle")
                    .ghost()
                    .small()
                    .icon(icons::toggle_sidebar())
                    .tooltip(copy::EXPAND_SIDEBAR)
                    .accessibility_label(copy::EXPAND_SIDEBAR)
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleSidebar), cx)),
            )
        })
        .action(
            AppBarAction::new("second-pane-toggle", name)
                .icon(icons::toggle_second_pane())
                // Too narrow for two panes: the toggle is there, off.
                .disabled(!shell.second_pane_fits())
                .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleSecondPane), cx)),
        );
    match screen_name(shell) {
        Some(name) => header.title(name),
        None => header.children(title(shell, cx)),
    }
}

/// The second pane's header: its name and a close button.
pub(super) fn second_pane() -> impl IntoElement {
    AppBar::new("second_pane_header")
        .bordered(false)
        .title(copy::PANE_TAB)
        .action(
            AppBarAction::new("second-pane-close", copy::CLOSE_SECOND_PANE)
                .icon(icons::close())
                .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleSecondPane), cx)),
        )
}

/// A screen beside the chats: its name. None on home and in a chat.
fn screen_name(shell: &ChatShell) -> Option<&'static str> {
    match shell.route() {
        Route::Settings => Some(copy::SETTINGS),
        Route::Projects | Route::Project(_) => Some(copy::PROJECTS),
        Route::Artifacts => Some(copy::artifacts::ARTIFACTS),
        Route::Archived => Some(copy::archive::ARCHIVED),
        Route::Transcript(_) => Some(copy::TRANSCRIPT),
        Route::Thread(_) => Some(copy::THREAD),
        Route::Home | Route::Session(_) => None,
    }
}

/// The open chat's title, which opens its menu: pin or unpin, rename,
/// move to a project, copy, save, archive, delete. While renaming, an
/// inline field.
fn title(shell: &ChatShell, cx: &mut Context<ChatShell>) -> Option<AnyElement> {
    if let Some(rename) = &shell.rename {
        return Some(
            div()
                .w_full()
                .max_w(metrics::rename_width())
                // Escape leaves the title as it was.
                .on_key_down(cx.listener(|shell, event: &ui::KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        shell.cancel_rename(window, cx);
                    }
                }))
                .child(
                    Input::new(&rename.field)
                        .id("chat-title-rename")
                        .aria_label(copy::CHAT_TITLE),
                )
                .into_any_element(),
        );
    }
    let session = shell.current()?.clone();
    let places = shell.places().of(&session.id, shell);
    let may_archive = shell.may_archive(&session.id);
    let may_write = shell.may_write_out(&session.id);
    let view = cx.entity();
    Some(
        div()
            .id("chat-title")
            .test_support()
            .min_w_0()
            .child(
                Button::new("chat-title-menu")
                    .ghost()
                    .small()
                    .label(session.title.clone())
                    .truncate_label(true)
                    .dropdown_caret(true)
                    .accessibility_label(copy::chat_options(&session.title))
                    .dropdown_menu(move |menu, window, cx| {
                        let (rename, pin, delete) = (view.clone(), view.clone(), view.clone());
                        let (pin_id, delete_id) = (session.id.clone(), session.id.clone());
                        let pinned = session.pinned;
                        let (pin_label, pin_icon) = if pinned {
                            (copy::UNPIN, icons::unpin())
                        } else {
                            (copy::PIN, icons::pin())
                        };
                        // The same order as a row's menu.
                        let menu = menu
                            .min_w(metrics::menu_width())
                            .item(
                                PopupMenuItem::new(pin_label)
                                    .id("chat-title-menu-pin")
                                    .icon(pin_icon)
                                    .on_click(move |_, _, cx| {
                                        pin.update(cx, |shell, cx| {
                                            shell.set_pinned(&pin_id, !pinned, cx)
                                        })
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(copy::RENAME)
                                    .id("chat-title-menu-rename")
                                    .icon(icons::rename())
                                    .on_click(move |_, window, cx| {
                                        rename
                                            .update(cx, |shell, cx| shell.begin_rename(window, cx))
                                    }),
                            );
                        let menu = places.add(menu, &session.id, &view, window, cx);
                        written::add_items(menu, "chat-title-menu", &session.id, &view, may_write)
                            .item(super::sidebar::archive_item(
                                "chat-title-menu-archive",
                                &session.id,
                                &view,
                                may_archive,
                            ))
                            .separator()
                            .item(
                                PopupMenuItem::new(copy::DELETE)
                                    .id("chat-title-menu-delete")
                                    .destructive()
                                    .icon(icons::delete())
                                    .on_click(move |_, window, cx| {
                                        delete.update(cx, |shell, cx| {
                                            shell.confirm_delete(&delete_id, window, cx)
                                        })
                                    }),
                            )
                    }),
            )
            .into_any_element(),
    )
}
