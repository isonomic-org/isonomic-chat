// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How the panel draws: a header with its title, new conversation and
//! close, in Isonomic UI's ghost icon buttons, over the conversation view.

use super::AssistantPanel;
use ui::assets::IconName;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use ui::prelude::*;
use ui::{ElementId, Window, div};

/// Element id of the panel.
pub const ASSISTANT_ID: &str = "assistant-panel";

/// Element id of a part of the panel: `new` or `close`.
pub fn assistant_part_id(part: &str) -> ElementId {
    (ElementId::from(ASSISTANT_ID), part.to_string()).into()
}

impl Render for AssistantPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let new = Button::new(assistant_part_id("new"))
            .small()
            .ghost()
            .icon(IconName::Plus)
            .tooltip(self.copy.new_conversation.clone())
            .accessibility_label(self.copy.new_conversation.clone())
            .on_click(cx.listener(|this, _, window, cx| this.new_conversation(window, cx)));
        let close = Button::new(assistant_part_id("close"))
            .small()
            .ghost()
            .icon(IconName::Close)
            .tooltip(self.copy.close.clone())
            .accessibility_label(self.copy.close.clone())
            .on_click(cx.listener(|this, _, _, cx| this.close(cx)));
        let header = h_flex()
            .id(assistant_part_id("header"))
            .w_full()
            .flex_none()
            .justify_between()
            .gap_2()
            .pl_4()
            .pr_2()
            .py_2()
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .text_sm()
                    .font_weight(ui::FontWeight::SEMIBOLD)
                    .text_color(theme.foreground)
                    .child(self.copy.title.clone()),
            )
            .child(h_flex().gap_1().child(new).child(close));
        v_flex()
            .id(ASSISTANT_ID)
            .track_focus(&self.focus)
            .size_full()
            .bg(theme.background)
            .child(header)
            .child(div().flex_1().min_h_0().child(self.view.clone()))
    }
}
