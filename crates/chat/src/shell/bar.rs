// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The bar above the panels: the sidebar's toggle, clear of the window's
//! controls; over the conversation, the open chat's title with a menu to
//! rename, pin or delete it, or the screen's name (nothing on home); over
//! the second pane, its tab; at the right, the second pane's toggle.

use ui::component::button::{Button, ButtonVariants as _};
use ui::component::input::Input;
use ui::component::menu::{DropdownMenu as _, PopupMenuItem};
use ui::component::tab::{Tab, TabBar};
use ui::component::{Disableable as _, Icon, Sizable as _, StyledExt as _, h_flex};
use ui::prelude::*;
use ui::{AnyElement, TestSupportExt as _, div};

use super::{ChatShell, Route, written};
use crate::{ToggleSecondPane, ToggleSidebar, copy, icons, metrics};

pub(super) fn render(shell: &ChatShell, cx: &mut Context<ChatShell>) -> impl IntoElement {
    let sidebar = shell.sidebar_open();
    let second = shell.second_pane_open();
    let toggle_name = if sidebar {
        copy::COLLAPSE_SIDEBAR
    } else {
        copy::EXPAND_SIDEBAR
    };
    let toggle = Button::new("sidebar-toggle")
        .ghost()
        .small()
        .size(metrics::icon_button())
        .icon(icons::toggle_sidebar())
        .tooltip(toggle_name)
        .accessibility_label(toggle_name)
        .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleSidebar), cx));
    // The bar's columns follow the panels under it: the rail and the
    // sidebar, the conversation, then the second pane.
    let first_panel = metrics::rail_width() + metrics::panel_inset();
    let (left, title_inset) = if sidebar {
        (
            first_panel + metrics::sidebar_width(),
            metrics::pane_title_inset(),
        )
    } else {
        // The toggle sits over the conversation's corner: the title
        // starts after it.
        let after_toggle = metrics::title_bar_inset() + metrics::icon_button();
        (
            first_panel,
            after_toggle - first_panel + metrics::panel_gap(),
        )
    };
    h_flex()
        .id("chat_title_bar")
        .test_support()
        .relative()
        .w_full()
        .h(metrics::title_bar_height())
        .flex_shrink_0()
        .pr(metrics::panel_gap())
        .child(div().w(left).flex_shrink_0())
        .child(
            div()
                .absolute()
                .left(metrics::title_bar_inset())
                .h_full()
                .flex()
                .items_center()
                .child(toggle),
        )
        .child(column(
            "chat_header",
            h_flex()
                .size_full()
                .pl(title_inset)
                .pr_1()
                .gap_2()
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .children(title(shell, cx)),
                )
                .children(title_menu(shell, cx))
                .when(!second, |this| {
                    // Too narrow for two panes: the toggle is there, off.
                    this.child(second_toggle(false).disabled(!shell.second_pane_fits()))
                }),
        ))
        .when(second, |this| {
            this.child(div().w(metrics::panel_gap()).flex_shrink_0())
                .child(column(
                    "second_pane_header",
                    h_flex()
                        .size_full()
                        .pr_1()
                        .gap_2()
                        .child(div().flex_none().child(tabs()))
                        .child(div().flex_1())
                        .child(second_toggle(true)),
                ))
        })
}

/// A column of the bar, over a pane. It carries no padding of its own, so
/// the columns share the bar's width exactly as the panes share the row
/// under it.
fn column(id: &'static str, content: impl IntoElement) -> impl IntoElement {
    div()
        .id(id)
        .test_support()
        .flex_1()
        .min_w_0()
        .h_full()
        .child(content)
}

/// The second pane's toggle, at the bar's right end.
fn second_toggle(open: bool) -> Button {
    let name = if open {
        copy::CLOSE_SECOND_PANE
    } else {
        copy::OPEN_SECOND_PANE
    };
    Button::new("second-pane-toggle")
        .ghost()
        .small()
        .size(metrics::icon_button())
        .icon(icons::toggle_second_pane())
        .tooltip(name)
        .accessibility_label(name)
        .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleSecondPane), cx))
}

/// The second pane's tab. Its close button closes the pane.
fn tabs() -> impl IntoElement {
    TabBar::new("second-pane-tabs")
        .segmented()
        .selected_index(0)
        .child(
            Tab::new()
                .label(copy::PANE_TAB)
                .prefix(Icon::new(icons::pane_tab()).small())
                .suffix(
                    Button::new("second-pane-close")
                        .ghost()
                        .xsmall()
                        .icon(icons::close())
                        .tooltip(copy::CLOSE_TAB)
                        .accessibility_label(copy::CLOSE_TAB)
                        .on_click(|_, window, cx| {
                            window.dispatch_action(Box::new(ToggleSecondPane), cx)
                        }),
                ),
        )
}

/// The open chat's title; while renaming, an inline field. On a screen
/// beside the chats, its name. Nothing on home.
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
    // A screen beside the chats: its name, with no menu.
    let screen = match shell.route() {
        Route::Settings => Some(copy::SETTINGS),
        Route::Projects | Route::Project(_) => Some(copy::PROJECTS),
        Route::Artifacts => Some(copy::artifacts::ARTIFACTS),
        Route::Archived => Some(copy::archive::ARCHIVED),
        Route::Transcript(_) => Some(copy::TRANSCRIPT),
        Route::Thread(_) => Some(copy::THREAD),
        Route::Home | Route::Session(_) => None,
    };
    if let Some(name) = screen {
        return Some(
            div()
                .id("screen-title")
                .test_support()
                .font_medium()
                .child(name)
                .into_any_element(),
        );
    }
    let session = shell.current()?;
    Some(
        div()
            .id("chat-title")
            .test_support()
            .font_medium()
            .truncate()
            .child(session.title.clone())
            .into_any_element(),
    )
}

/// The open chat's menu, at the right of its title's column: pin or
/// unpin, rename, move to a project, copy, save, archive, delete. None while renaming and off a chat.
fn title_menu(shell: &ChatShell, cx: &mut Context<ChatShell>) -> Option<AnyElement> {
    if shell.rename.is_some() {
        return None;
    }
    let session = shell.current()?.clone();
    let places = shell.places().of(&session.id, shell);
    let may_archive = shell.may_archive(&session.id);
    let may_write = shell.may_write_out(&session.id);
    let view = cx.entity();
    Some(
        Button::new("chat-title-menu")
            .ghost()
            .small()
            .size(metrics::icon_button())
            .icon(icons::more())
            .tooltip(copy::MORE)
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
                                pin.update(cx, |shell, cx| shell.set_pinned(&pin_id, !pinned, cx))
                            }),
                    )
                    .item(
                        PopupMenuItem::new(copy::RENAME)
                            .id("chat-title-menu-rename")
                            .icon(icons::rename())
                            .on_click(move |_, window, cx| {
                                rename.update(cx, |shell, cx| shell.begin_rename(window, cx))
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
            })
            .into_any_element(),
    )
}
