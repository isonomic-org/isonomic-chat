// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A turn's prompt: its bubble with copy and edit, or the field that edits
//! it in place.

use super::{EditBox, Handler};
use crate::{ConversationCopy, metrics};
use conversation_model::Turn;
use ui::assets::IconName;
use ui::component::bubble::{Bubble, BubbleContent, BubbleVariant};
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::copy_button::CopyButton;
use ui::component::input::Textarea;
use ui::component::message::{Message, MessageAlignment, MessageContent};
use ui::component::{ActiveTheme as _, Sizable as _, Size, h_flex, v_flex};
use ui::prelude::*;
use ui::{App, ElementId, FocusHandle, KeyDownEvent, SharedString};

/// The prompt: the kit's muted bubble on the trailing side, with copy and
/// edit before it that show while the prompt is pointed at. They sit beside
/// the bubble, so the reply follows the bubble at the turn's own gap.
pub(super) fn prompt(
    index: usize,
    turn: &Turn,
    copy: &ConversationCopy,
    on_edit: Option<Handler>,
    focus: Option<FocusHandle>,
) -> impl IntoElement {
    let group = SharedString::from(format!("prompt-{index}"));
    h_flex()
        .id(ElementId::NamedInteger("prompt".into(), index as u64))
        .group(group.clone())
        .w_full()
        .justify_end()
        .items_center()
        .gap_1p5()
        .child(
            // Hidden until pointed at or focused, but still laid out and
            // painted, so its buttons are Tab stops.
            h_flex()
                .id(ElementId::NamedInteger(
                    "prompt-actions".into(),
                    index as u64,
                ))
                .flex_none()
                .gap_0p5()
                .opacity(0.)
                .group_hover(group, |this| this.opacity(1.))
                .when_some(focus, |this, focus| {
                    this.track_focus(&focus).in_focus(|this| this.opacity(1.))
                })
                .child(
                    CopyButton::new(ElementId::NamedInteger("prompt-copy".into(), index as u64))
                        .value(turn.prompt.clone())
                        .tooltip(copy.copy_prompt.clone())
                        .accessibility_label(copy.copy_prompt.clone())
                        .with_size(Size::Size(metrics::icon_button()))
                        .icon_size(Size::Size(metrics::icon_size())),
                )
                .children(on_edit.map(|on_edit| {
                    Button::new(ElementId::NamedInteger("prompt-edit".into(), index as u64))
                        .ghost()
                        .with_size(Size::Size(metrics::icon_button()))
                        .icon_size(Size::Size(metrics::icon_size()))
                        .icon(IconName::Edit)
                        .tooltip(copy.edit.clone())
                        .on_click(move |_, window, cx| on_edit(window, cx))
                })),
        )
        .child(
            Message::new().alignment(MessageAlignment::End).content(
                MessageContent::new().bubble(
                    Bubble::new()
                        .with_variant(BubbleVariant::Muted)
                        .content(BubbleContent::new().child(turn.prompt.clone())),
                ),
            ),
        )
}

/// The edit field in place of a prompt's bubble, with Cancel and Save.
pub(super) fn edit_box(
    index: usize,
    editing: EditBox,
    copy: &ConversationCopy,
    cx: &App,
) -> impl IntoElement {
    let EditBox {
        field,
        on_save,
        on_cancel,
    } = editing;
    h_flex().w_full().justify_end().child(
        v_flex()
            .id(ElementId::NamedInteger(
                "prompt-editing".into(),
                index as u64,
            ))
            .w_full()
            .max_w(metrics::edit_width())
            .gap_3()
            .px_3p5()
            .py_3()
            .border_2()
            .rounded_2xl()
            .border_color(cx.theme().foreground)
            .bg(cx.theme().background)
            .shadow_xs()
            // Escape cancels, as the Cancel button does.
            .on_key_down({
                let on_cancel = on_cancel.clone();
                move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        on_cancel(window, cx);
                    }
                }
            })
            .child(
                Textarea::new(&field)
                    .appearance(false)
                    .large()
                    .p_0()
                    .aria_label(copy.edit_field.clone()),
            )
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("prompt-edit-cancel")
                            .outline()
                            .label(copy.cancel.clone())
                            .on_click(move |_, window, cx| on_cancel(window, cx)),
                    )
                    .child(
                        Button::new("prompt-edit-save")
                            .primary()
                            .label(copy.save.clone())
                            .on_click(move |_, window, cx| on_save(window, cx)),
                    ),
            ),
    )
}
