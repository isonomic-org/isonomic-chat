// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rail at the window's left edge, under the bar: the window's shell
//! header at the top (the app's icon, or its app switcher) and Settings at
//! the foot. It stays when the sidebar closes.

use isonomic_app::Sidebar as WindowSidebar;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::{Icon, Selectable as _, Sizable as _, v_flex};
use ui::prelude::*;
use ui::{TestSupportExt as _, Window, div, px};

use super::{ChatShell, Route};
use crate::{copy, icons, metrics};

pub(super) fn render(
    shell: &ChatShell,
    window: &mut Window,
    cx: &mut Context<ChatShell>,
) -> impl IntoElement {
    let (top, inset) = match &shell.window_shell {
        // The window's header in its narrow form. The bar above already
        // leaves room for the window's controls; a taller ask adds to it.
        Some(app) => {
            app.set_sidebar(WindowSidebar::Collapsed);
            let room = app.shell_inset() - metrics::title_bar_height();
            (app.shell_header(window, cx), room.max(px(0.)))
        }
        // No window around Chat (the demo, tests, screenshots): the icon
        // the window would place.
        None => (
            Icon::default()
                .path(format!("icons/{}.svg", crate::APP_ICON))
                .with_size(metrics::rail_icon())
                .into_any_element(),
            px(0.),
        ),
    };
    let settings = Button::new("rail-settings")
        .ghost()
        .size(metrics::rail_button())
        .icon(Icon::new(icons::settings()).with_size(metrics::rail_icon()))
        .selected(shell.route() == &Route::Settings)
        .tooltip(copy::SETTINGS)
        .accessibility_label(copy::SETTINGS)
        .on_click(cx.listener(|shell, _, _, cx| shell.open_settings(cx)));
    v_flex()
        .id("chat_rail")
        .test_support()
        .w(metrics::rail_width())
        .h_full()
        .flex_shrink_0()
        .items_center()
        .justify_between()
        .pt(metrics::panel_inset() + inset)
        .child(
            div()
                .id("rail-app")
                .size(metrics::rail_button())
                .flex()
                .items_center()
                .justify_center()
                .child(top),
        )
        .child(settings)
}
