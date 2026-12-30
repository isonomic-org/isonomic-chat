// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Home (design 0.2 `HomeView/01_Home`): the greeting, the composer with
//! the model picker in it and, under it, the footer with where a hosted
//! model sends what is written. A 720 column, centred, lifted above true
//! centre. No suggestion chips.

use ui::Role;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use ui::extra::empty_state_panel::{EmptyReason, EmptyStatePanel};
use ui::prelude::*;
use ui::{AnyElement, App, Entity, TestSupportExt as _, Window, div, px};

use crate::composer::Composer;
use crate::copy::{self, DayPart};
use crate::{ChatShell, Route, demo, icons, metrics};
use conversation_model::Availability;

/// The greeting row: the sparkle and a time-of-day greeting.
pub(crate) fn greeting(part: DayPart, examples: bool, cx: &App) -> impl IntoElement {
    let words = copy::greeting(part, examples.then_some(demo::FIRST_NAME));
    h_flex()
        .id("greeting")
        .role(Role::Heading)
        .aria_label(words.clone())
        .test_support()
        .gap_3()
        .items_center()
        .child(
            Icon::new(icons::greeting())
                .size(metrics::greeting_icon())
                .text_color(cx.theme().muted_foreground),
        )
        .child(
            // The theme's sans at the design's 34 / 42, regular: the serif is
            // for long-form reading only (the brand rule).
            div()
                .text_size(metrics::greeting_size())
                .line_height(metrics::greeting_line())
                .text_color(cx.theme().foreground)
                .child(words),
        )
}

/// Home, in the panel below the header.
pub(crate) fn render(
    shell: &ChatShell,
    part: DayPart,
    composer: &Entity<Composer>,
    _: &mut Window,
    cx: &mut Context<ChatShell>,
) -> AnyElement {
    let column = v_flex()
        .w_full()
        .items_center()
        .gap(metrics::greeting_gap())
        .child(greeting(part, !shell.is_live(), cx))
        .child(
            v_flex()
                .w_full()
                .items_center()
                .gap(metrics::under_composer_gap())
                .child(
                    div()
                        .w_full()
                        .max_w(metrics::content_max_width())
                        .child(composer.clone()),
                )
                .child(composer_footer(shell, cx)),
        );
    lifted("home", column)
}

/// Home's column, in the pane where the design puts it: as far down the
/// space it leaves as Chat Figma 0.1 has it, at any height.
fn lifted(id: &'static str, column: impl IntoElement) -> AnyElement {
    let room = |share: f32| div().flex_basis(px(0.)).flex_grow(share).flex_shrink_0();
    v_flex()
        .id(id)
        .size_full()
        .items_center()
        .px(conversation_ui::column_inset())
        .child(room(metrics::HOME_ABOVE))
        .child(column)
        .child(room(1. - metrics::HOME_ABOVE))
        .test_support()
        .into_any_element()
}

/// The row under a composer that starts a chat. Always its full height, so
/// the group sits where the design puts it whether or not it has a note.
pub(crate) fn composer_footer(
    shell: &ChatShell,
    cx: &mut Context<ChatShell>,
) -> impl IntoElement + use<> {
    h_flex()
        .id("composer-footer")
        .test_support()
        .w_full()
        .max_w(metrics::content_max_width())
        .h(metrics::footer_height())
        .px_2()
        .gap_3()
        .when(matches!(shell.route(), Route::Home), |row| {
            row.child(
                Button::new("home-project")
                    .ghost()
                    .small()
                    .icon(icons::project())
                    .label(copy::PROJECT)
                    .accessibility_label(copy::PROJECTS)
                    .on_click(cx.listener(|shell, _, _, cx| shell.open_projects(cx))),
            )
        })
        .child(div().flex_1())
        .children(hosted_note(shell, cx))
        .children(footer(shell, cx))
}

/// That the model picked runs at a provider, and which.
fn hosted_note(shell: &ChatShell, cx: &App) -> Option<impl IntoElement + use<>> {
    let model = shell.model_for_new_chat()?;
    let note = shell.hosted_note(&model)?;
    Some(
        div()
            .id("hosted-note")
            .role(Role::Label)
            .aria_label(note.clone())
            .test_support()
            .min_w_0()
            .truncate()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(note),
    )
}

/// A way to list the models again when that failed. Once there are models,
/// the picker is in the composer.
fn footer(shell: &ChatShell, cx: &mut Context<ChatShell>) -> Option<AnyElement> {
    shell.models_failed().then(|| {
        h_flex()
            .gap_2()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(copy::MODELS_FAILED)
            .child(
                Button::new("models-retry")
                    .ghost()
                    .small()
                    .label(copy::TRY_AGAIN)
                    .on_click(cx.listener(|shell, _, _, cx| shell.reload_models(cx))),
            )
            .into_any_element()
    })
}

/// Home when no chat model can answer: the greeting, and in place of a
/// composer that cannot reply, the card that offers to install one (CH-12).
pub(crate) fn render_install(
    shell: &ChatShell,
    model: &conversation_model::ModelOption,
    cx: &mut Context<ChatShell>,
) -> AnyElement {
    let column = v_flex()
        .w_full()
        .items_center()
        .gap(metrics::greeting_gap())
        .child(greeting(shell.part_of_day(cx), !shell.is_live(), cx))
        .child(install_card(model, cx));
    lifted("home-install", column)
}

/// The kit's filled empty state panel at the column's width, whose one
/// button asks the window to install the recommended model, and under it
/// where that model runs (CH-12).
pub(crate) fn install_card(
    model: &conversation_model::ModelOption,
    cx: &mut Context<ChatShell>,
) -> impl IntoElement + use<> {
    let id = model.id.clone();
    // While the model downloads the card says so, with no button. Having
    // asked is not enough: the person may have said not now, which the
    // window doesn't tell, and asking it again is safe.
    let panel = if model.availability == Availability::Downloading {
        let body = copy::model_downloading(&model.name);
        EmptyStatePanel::new(
            "install-model",
            EmptyReason::Fresh,
            copy::NO_MODEL_TITLE,
            body,
        )
    } else {
        let shell = cx.entity().downgrade();
        let panel = EmptyStatePanel::new(
            "install-model",
            EmptyReason::Fresh,
            copy::NO_MODEL_TITLE,
            copy::NO_MODEL,
        );
        panel.primary(copy::install_model(&model.name), move |_, cx| {
            let _ = shell.update(cx, |shell, cx| {
                shell.install_model(&id, cx);
                cx.notify();
            });
        })
    }
    .icon(icons::no_model())
    .filled(true);
    v_flex()
        .id("install-card")
        .w_full()
        .max_w(metrics::content_max_width())
        .items_center()
        .gap(metrics::under_composer_gap())
        .child(panel)
        .child(
            div()
                .text_xs()
                .text_center()
                .text_color(cx.theme().muted_foreground)
                .child(copy::LOCAL_MODEL),
        )
}
