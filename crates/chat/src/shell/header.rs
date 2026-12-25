// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The headers inside the panels. Over the conversation: the open chat's
//! title, its menu behind the chevron beside it, or the screen's name
//! (nothing on home), led by the sidebar's toggle; at the right, the
//! button that opens the second pane while it is closed. Over the second
//! pane: its name and the button that closes it.

use ui::component::Sizable as _;
use ui::component::app_bar::{AppBar, AppBarAction};
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::input::Input;
use ui::component::menu::DropdownMenu as _;
use ui::prelude::*;
use ui::{AnyElement, TestSupportExt as _, div};

use super::chat_menu::{ChatMenu, Opener};
use super::{ChatShell, Route};
use crate::{ToggleSecondPane, ToggleSidebar, copy, icons, metrics};

/// The conversation's header.
pub(super) fn conversation(shell: &ChatShell, cx: &mut Context<ChatShell>) -> impl IntoElement {
    let sidebar = if shell.sidebar_open() {
        copy::COLLAPSE_SIDEBAR
    } else {
        copy::EXPAND_SIDEBAR
    };
    let header = AppBar::new("chat_header")
        .bordered(false)
        .navigation(
            Button::new("sidebar-toggle")
                .ghost()
                .compact()
                .small()
                .icon(icons::toggle_sidebar())
                .tooltip(sidebar)
                .accessibility_label(sidebar)
                .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleSidebar), cx)),
        )
        // While the second pane is open, its own header closes it.
        .when(!shell.second_pane_open(), |header| {
            header.action(
                AppBarAction::new("second-pane-toggle", copy::OPEN_SECOND_PANE)
                    .icon(icons::toggle_second_pane())
                    // Too narrow for two panes: the toggle is there, off.
                    .disabled(!shell.second_pane_fits())
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(ToggleSecondPane), cx)
                    }),
            )
        });
    match screen_name(shell) {
        Some(name) => header.title(name),
        None => header.children(title(shell, cx)),
    }
}

/// The second pane's header: its name, if what it shows has one, and the
/// button that closes the pane.
pub(super) fn second_pane(name: Option<&'static str>) -> impl IntoElement {
    AppBar::new("second_pane_header")
        .bordered(false)
        .when_some(name, AppBar::title)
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
    let session = shell.current()?;
    let menu = ChatMenu::of(session, shell);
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
                    .dropdown_menu(move |items, window, cx| {
                        menu.build(items, "chat-title-menu", Opener::Title, &view, window, cx)
                    }),
            )
            .into_any_element(),
    )
}
