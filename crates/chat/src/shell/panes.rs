// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The shell's frame: rounded panels on the window's ground, under the
//! window's top bar. The first panel joins the sidebar and the
//! conversation, each pane with its header; the second pane has its own
//! panel beside it, when open. The search palette opens over all.

use ui::component::empty::{Empty, EmptyDescription, EmptyHeader, EmptyTitle};
use ui::component::look::surface;
use ui::component::{ActiveTheme as _, h_flex, v_flex};
use ui::prelude::*;
use ui::{AnyElement, Div, Pixels, TestSupportExt as _, Window, div, px};

use super::{ChatShell, header, sidebar};
use crate::{KEY_CONTEXT, ToggleSecondPane, copy, metrics};

impl ChatShell {
    /// Whether the second pane is open.
    pub fn second_pane_open(&self) -> bool {
        self.second_pane
    }

    /// Opens or closes the second pane. It stays closed in a window too
    /// narrow for two panes.
    pub fn set_second_pane_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.second_pane = open && self.second_pane_fits();
        cx.notify();
    }

    fn toggle_second_pane(&mut self, _: &ToggleSecondPane, _: &mut Window, cx: &mut Context<Self>) {
        self.set_second_pane_open(!self.second_pane, cx);
    }

    /// The second pane's content when no detail is open.
    fn render_second_pane(&self) -> AnyElement {
        div()
            .id("second_pane")
            .test_support()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .px_6()
            .child(
                Empty::new().header(
                    EmptyHeader::new()
                        .title(EmptyTitle::new().child(copy::PANE_PLACEHOLDER))
                        .description(EmptyDescription::new().child(copy::PANE_PLACEHOLDER_NOTE)),
                ),
            )
            .into_any_element()
    }
}

/// A panel on the window's ground: the kit's resting surface, which has
/// no border.
fn panel(cx: &Context<ChatShell>) -> Div {
    let theme = cx.theme();
    div()
        .min_w_0()
        .h_full()
        .overflow_hidden()
        .rounded(theme.radius_tokens().xl)
        .shadow(surface::resting(cx))
        .bg(theme.background)
}

/// The panels share the width left after `fixed`, so the first, which
/// starts from its sidebar, gives the conversation as much as a detail in
/// the second pane gets.
fn shared(panel: Div, fixed: Pixels) -> Div {
    panel.flex_grow(1.).flex_shrink(1.).flex_basis(fixed)
}

impl Render for ChatShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.open_awaited(window, cx);
        self.wake(window, cx);
        self.fit_to(window);
        self.place_zones(cx);
        let body = self.render_body(window, cx);
        let sidebar_width = if self.sidebar_open() {
            metrics::sidebar_width()
        } else {
            px(0.)
        };
        let first = shared(panel(cx), sidebar_width)
            .id("chat_panel")
            .test_support()
            .flex()
            .flex_row()
            .when(self.sidebar_open(), |this| {
                this.child(sidebar::render(self, window, cx))
            })
            .child(
                v_flex()
                    .id("conversation_pane")
                    .test_support()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(header::conversation(self, cx))
                    .child(div().flex_1().min_h_0().child(body)),
            );
        let second = self.second_pane.then(|| match self.panel_detail(cx) {
            // A detail shares the width.
            Some((detail, true)) => shared(panel(cx), px(0.)).child(detail),
            Some((detail, false)) => shared(panel(cx), px(0.))
                .flex()
                .flex_col()
                .child(header::second_pane(Some(copy::DETAIL_TITLE)))
                .child(div().flex_1().min_h_0().child(detail)),
            None => panel(cx)
                .flex_none()
                .w(metrics::second_pane_width())
                .flex()
                .flex_col()
                .child(header::second_pane(None))
                .child(div().flex_1().min_h_0().child(self.render_second_pane())),
        });
        let sheet = self.render_sheet(window, cx);
        let theme = cx.theme();
        v_flex()
            .id("chat")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::on_new_chat))
            .on_action(cx.listener(Self::toggle_sidebar))
            .on_action(cx.listener(Self::toggle_second_pane))
            .on_action(cx.listener(Self::on_search))
            .on_action(cx.listener(Self::on_find))
            .on_action(cx.listener(Self::on_previous_chat))
            .on_action(cx.listener(Self::on_next_chat))
            .on_action(cx.listener(Self::on_go_back))
            .on_action(cx.listener(Self::on_go_forward))
            .size_full()
            .bg(theme.tokens.sidebar)
            .text_color(theme.foreground)
            .relative()
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .px(metrics::panel_gap())
                    .pb(metrics::panel_gap())
                    .gap(metrics::panel_gap())
                    .child(first)
                    .children(second),
            )
            .children(self.render_search(cx))
            .children(sheet)
    }
}
