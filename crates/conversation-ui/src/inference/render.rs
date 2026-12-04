// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How the inference section draws: Isonomic UI's cards, labelled fields,
//! inputs, buttons, tags and status badges, on theme tokens.

use super::{Check, Form, InferenceSettings, fill};
use conversation_host::inference::{BASE_URL, CheckOutcome, Endpoint, EndpointKind};
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::empty::{Empty, EmptyDescription, EmptyHeader};
use ui::component::input::Input;
use ui::component::tag::Tag;
use ui::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use ui::extra::card::{Card, CardFooter, CardHeader};
use ui::extra::common::Tone;
use ui::extra::labelled_field::LabelledField;
use ui::extra::status_badge::StatusBadge;
use ui::prelude::*;
use ui::{AnyElement, ElementId, SharedString, Window, div};

use crate::metrics;

/// Element id of the section.
pub const INFERENCE_ID: &str = "inference-settings";

fn id(parts: &str) -> ElementId {
    (ElementId::from(INFERENCE_ID), parts.to_string()).into()
}

impl InferenceSettings {
    fn check_badge(&self, key: &str, check: &Check) -> StatusBadge {
        match check {
            Check::Testing => {
                StatusBadge::new(id(&format!("check-{key}")), self.copy.testing.clone())
                    .tone(Tone::Info)
                    .live(true)
            }
            Check::Done(CheckOutcome::Reachable { models }) => StatusBadge::new(
                id(&format!("check-{key}")),
                fill(&self.copy.reachable, "n", &models.len().to_string()),
            )
            .tone(Tone::Success),
            Check::Done(CheckOutcome::Failed(_)) => {
                StatusBadge::new(id(&format!("check-{key}")), self.copy.unreachable.clone())
                    .tone(Tone::Danger)
            }
        }
    }

    /// The words of a failed check, to show as given.
    fn check_words(check: Option<&Check>) -> Option<SharedString> {
        match check {
            Some(Check::Done(CheckOutcome::Failed(words))) => Some(words.clone().into()),
            _ => None,
        }
    }

    fn render_adders(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let compatible = Button::new(id("add-compatible"))
            .outline()
            .small()
            .label(self.copy.add_compatible.clone())
            .on_click(
                cx.listener(|this, _, window, cx| this.add(EndpointKind::Compatible, window, cx)),
            );
        let platforms = self.platforms.iter().map(|platform| {
            let kind = EndpointKind::Platform(platform.id.clone());
            Button::new(id(&format!("add-{}", platform.id)))
                .outline()
                .small()
                .label(fill(&self.copy.add_platform, "label", &platform.label))
                .on_click(
                    cx.listener(move |this, _, window, cx| this.add(kind.clone(), window, cx)),
                )
        });
        h_flex()
            .flex_wrap()
            .gap_2()
            .child(compatible)
            .children(platforms)
    }

    fn render_endpoint(&self, endpoint: &Endpoint, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let key = endpoint.id.clone();
        let mut summary = vec![self.kind_label(&endpoint.kind)];
        if let Some(url) = endpoint.values.get(BASE_URL) {
            summary.push(url.clone().into());
        }
        summary.push(fill(
            &self.copy.model_count,
            "n",
            &endpoint.models.len().to_string(),
        ));
        let summary = summary.join(" · ");
        let key_badge = if endpoint.secrets_set.is_empty() {
            StatusBadge::new(id(&format!("key-{key}")), self.copy.no_key.clone())
        } else {
            StatusBadge::new(id(&format!("key-{key}")), self.copy.key_set.clone())
                .tone(Tone::Success)
        };
        let check = self.checks.get(&key);
        let (test_key, edit_key, remove_key) = (key.clone(), key.clone(), key.clone());
        let actions = h_flex()
            .gap_1()
            .child(
                Button::new(id(&format!("test-{key}")))
                    .ghost()
                    .small()
                    .label(self.copy.test.clone())
                    .loading(matches!(check, Some(Check::Testing)))
                    .on_click(cx.listener(move |this, _, _, cx| this.test_saved(&test_key, cx))),
            )
            .child(
                Button::new(id(&format!("edit-{key}")))
                    .ghost()
                    .small()
                    .label(self.copy.edit.clone())
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.edit(&edit_key, window, cx)),
                    ),
            )
            .child(
                Button::new(id(&format!("remove-{key}")))
                    .ghost()
                    .small()
                    .danger()
                    .label(self.copy.remove.clone())
                    .on_click(cx.listener(move |this, _, _, cx| this.remove(&remove_key, cx))),
            );
        let models = endpoint
            .models
            .iter()
            .map(|model| Tag::secondary().small().child(model.clone()));
        Card::new(id(&format!("endpoint-{key}")))
            .w_full()
            .header(
                CardHeader::new()
                    .title(endpoint.name.clone())
                    .description(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(summary),
                    )
                    .action(actions),
            )
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(key_badge)
                            .children(check.map(|check| self.check_badge(&key, check))),
                    )
                    .children(
                        Self::check_words(check)
                            .map(|words| div().text_sm().text_color(theme.danger).child(words)),
                    )
                    .child(h_flex().flex_wrap().gap_1().children(models)),
            )
            .into_any_element()
    }

    fn render_form(&self, form: &Form, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let missing = |field: &str| {
            (form.missing.as_deref() == Some(field)).then(|| self.copy.required.clone())
        };
        let title = match form.editing {
            Some(_) => self.copy.edit_title.clone(),
            None => self.copy.new_title.clone(),
        };
        let fields = form.fields.iter().map(|f| {
            let mut input = Input::new(&f.input);
            if f.field.secret {
                input = input.mask_toggle();
            }
            let mut labelled =
                LabelledField::new(id(&format!("field-{}", f.field.id)), f.field.label.clone())
                    .required(f.field.required)
                    .error(missing(&f.field.id));
            if let Some(hint) = &f.field.hint {
                labelled = labelled.hint(hint.clone());
            }
            labelled.child(input)
        });
        let check = form.check.as_ref();
        let footer = CardFooter::new().end(
            h_flex()
                .gap_2()
                .children(check.map(|check| self.check_badge("form", check)))
                .child(
                    Button::new(id("form-test"))
                        .outline()
                        .label(self.copy.test.clone())
                        .loading(matches!(check, Some(Check::Testing)))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.test_connection(window, cx)),
                        ),
                )
                .child(
                    Button::new(id("form-cancel"))
                        .ghost()
                        .label(self.copy.cancel.clone())
                        .on_click(cx.listener(|this, _, _, cx| this.cancel(cx))),
                )
                .child(
                    Button::new(id("form-save"))
                        .primary()
                        .label(self.copy.save.clone())
                        .loading(form.saving)
                        .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
                ),
        );
        let gateway =
            matches!(form.kind, EndpointKind::Platform(_)).then(|| self.copy.gateway_hint.clone());
        let problem = form.error.clone().or_else(|| Self::check_words(check));
        Card::new(id("form"))
            .w_full()
            .header(
                CardHeader::new().title(title).description(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(self.kind_label(&form.kind)),
                ),
            )
            .child(
                v_flex()
                    .gap_4()
                    .child(
                        LabelledField::new(id("field-name"), self.copy.name.clone())
                            .required(true)
                            .hint(self.copy.name_hint.clone())
                            .error(missing(super::NAME_FIELD))
                            .child(Input::new(&form.name)),
                    )
                    .children(fields)
                    .child(
                        LabelledField::new(id("field-models"), self.copy.models.clone())
                            .required(false)
                            .hint(self.copy.models_hint.clone())
                            .child(Input::new(&form.models)),
                    )
                    .children(gateway.map(|hint| {
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(hint)
                    }))
                    .children(
                        problem.map(|words| div().text_sm().text_color(theme.danger).child(words)),
                    ),
            )
            .footer(footer)
            .into_any_element()
    }
}

impl Render for InferenceSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let description = div()
            .text_sm()
            .text_color(theme.muted_foreground)
            .child(self.copy.description.clone());
        let error = self
            .error
            .clone()
            .map(|words| div().text_sm().text_color(theme.danger).child(words));
        let notice = self
            .notice
            .clone()
            .map(|words| div().text_sm().text_color(theme.danger).child(words));
        let form = self.form.as_ref().map(|form| self.render_form(form, cx));
        let editing = self.form.as_ref().and_then(|f| f.editing.clone());
        let endpoints: Vec<AnyElement> = self
            .endpoints
            .iter()
            .filter(|e| Some(&e.id) != editing.as_ref())
            .map(|endpoint| self.render_endpoint(endpoint, cx))
            .collect();
        let empty = (self.loaded && self.endpoints.is_empty() && self.form.is_none()).then(|| {
            Empty::new().header(
                EmptyHeader::new()
                    .description(EmptyDescription::new().child(self.copy.empty.clone())),
            )
        });
        let adders = self.form.is_none().then(|| self.render_adders(cx));
        v_flex()
            .id(INFERENCE_ID)
            .w_full()
            .max_w(metrics::column_width())
            .gap_4()
            .child(description)
            .children(error)
            .children(notice)
            .children(adders)
            .children(form)
            .children(empty)
            .children(endpoints)
    }
}
