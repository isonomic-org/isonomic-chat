// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Home (design 0.2 `HomeView/01_Home`): the greeting, the composer and,
//! under it, the footer with the model picker. A 720 column, centred, lifted
//! above true centre. No suggestion chips.

use ui::Role;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::empty::{
    Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyMedia, EmptyMediaVariant, EmptyTitle,
};
use ui::component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use ui::extra::model_picker::{ModelOption as PickerOption, ModelPicker};
use ui::prelude::*;
use ui::{AnyElement, App, Entity, SharedString, TestSupportExt as _, Window, div, px};

use crate::composer::Composer;
use crate::copy::{self, DayPart};
use crate::{ChatShell, demo, icons, metrics};
use conversation_model::{Availability, ModelCatalog};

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
/// the group sits where the design puts it whether or not there is a picker.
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
        .justify_end()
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

/// The footer's control: the picker once there are models, or a way to list
/// them again when that failed.
fn footer(shell: &ChatShell, cx: &mut Context<ChatShell>) -> Option<AnyElement> {
    if shell.models_failed() {
        return Some(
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
                .into_any_element(),
        );
    }
    let catalog = shell.catalog().filter(|c| !c.options().is_empty())?;
    Some(picker(catalog, shell.model_for_new_chat(), cx))
}

/// The model picker in the footer: the models on this computer, then the
/// hosted ones, each with one line on what it means to pick it. Picking one that is not
/// installed asks the window to install it.
fn picker(
    catalog: &ModelCatalog,
    selected: Option<String>,
    cx: &mut Context<ChatShell>,
) -> AnyElement {
    let recommended = catalog.recommended().map(|o| o.id.clone());
    // Design 0.2 model picker B: a "Model" header, the name alone on the
    // trigger, a trailing check and a filled chosen row, no footer.
    let mut picker = ModelPicker::new("model-picker")
        .align_end(true)
        .w(metrics::model_picker_width())
        .header(copy::MODEL)
        .tile(false)
        .caret(false)
        .trailing_check(true)
        .chosen_fill(true)
        .row_padding(metrics::picker_row_padding())
        .row_gap(metrics::picker_row_gap())
        .footer(false);
    // A provider can list hundreds, and the menu does not scroll (O35): typing
    // narrows it.
    if catalog.options().len() > metrics::PICKER_SEARCH_FROM {
        picker = picker.searchable(copy::MODEL_SEARCH);
    }
    // The menu starts a group wherever the name of the group changes.
    let (away, here): (Vec<_>, Vec<_>) = catalog.options().iter().partition(|o| o.remote);
    for option in here.into_iter().chain(away) {
        let note = match option.availability {
            Availability::NotInstalled => Some(copy::MODEL_NOT_INSTALLED),
            Availability::Downloading => Some(copy::MODEL_DOWNLOADING),
            Availability::Unavailable => Some(copy::MODEL_UNAVAILABLE),
            _ if recommended.as_deref() == Some(option.id.as_str()) => {
                Some(copy::MODEL_RECOMMENDED)
            }
            _ => None,
        };
        let (group, means) = match option.remote {
            true => (copy::HOSTED, copy::sent_to(option.provider()).into()),
            false => (copy::LOCAL, SharedString::from(copy::MODEL_LOCAL)),
        };
        // Where the message goes is said whatever else there is to say.
        let line = match note {
            Some(note) if option.remote => format!("{note} \u{b7} {means}").into(),
            Some(note) => note.into(),
            None => means,
        };
        let entry = PickerOption::new(option.id.clone(), option.name.clone());
        picker = picker.model(entry.provider(group).tagline(line));
    }
    if let Some(selected) = selected {
        picker = picker.value(selected);
    }
    let view = cx.entity();
    picker
        .on_change(move |id: &SharedString, _, cx| {
            view.update(cx, |shell, cx| shell.choose_model(id.to_string(), cx))
        })
        .into_any_element()
}

/// Home when no chat model can answer: in place of a composer that cannot
/// reply, the card that offers to install one.
pub(crate) fn render_install(
    model: &conversation_model::ModelOption,
    cx: &mut Context<ChatShell>,
) -> AnyElement {
    lifted("home-install", install_card(model, cx))
}

/// An empty state whose one button asks the window to install the
/// recommended model.
pub(crate) fn install_card(
    model: &conversation_model::ModelOption,
    cx: &mut Context<ChatShell>,
) -> impl IntoElement + use<> {
    let id = model.id.clone();
    // While the model downloads the button says so and stands still. Having
    // asked is not enough: the person may have said not now, which the
    // window doesn't tell, and asking it again is safe.
    let downloading = model.availability == Availability::Downloading;
    let label = if downloading {
        copy::MODEL_DOWNLOADING.to_owned()
    } else {
        copy::install_model(&model.name)
    };
    // Design 0.2 `EmptyState`: 360 wide, 28 / 24 padding, 8 gap.
    Empty::new()
        .w(metrics::empty_width())
        .gap_2()
        .py(metrics::empty_padding_y())
        .px_6()
        .header(
            EmptyHeader::new()
                .max_w(metrics::empty_text_width())
                .media(
                    EmptyMedia::new()
                        .with_variant(EmptyMediaVariant::Icon)
                        .size(metrics::empty_tile())
                        .child(Icon::new(icons::greeting()).size(metrics::empty_icon())),
                )
                .title(EmptyTitle::new().child(copy::NO_MODEL_TITLE))
                .description(EmptyDescription::new().child(copy::NO_MODEL)),
        )
        .content(
            EmptyContent::new()
                .gap_3()
                .child(
                    Button::new("install-model")
                        .primary()
                        .icon(icons::install())
                        .label(label)
                        .disabled(downloading)
                        .on_click(cx.listener(move |shell, _, _, cx| {
                            shell.install_model(&id, cx);
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .text_xs()
                        .text_center()
                        .text_color(cx.theme().muted_foreground)
                        .child(copy::LOCAL_MODEL),
                ),
        )
}
