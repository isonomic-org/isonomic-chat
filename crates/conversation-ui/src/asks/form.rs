// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! `ask_form`: a short form, through Isonomic UI's form card.

use super::{AskBinding, AskCard, AskContext, parse, send};
use conversation_model::schema::Value;
use conversation_model::{Ask, Reply};
use serde::Deserialize;
use ui::extra::form_card::{FieldKind, FormCard, FormCardEvent, FormField, FormStatus, FormValue};
use ui::prelude::*;
use ui::{App, SharedString, Window};

#[derive(Deserialize)]
struct Input {
    title: String,
    description: Option<String>,
    fields: Vec<Field>,
    submit_label: Option<String>,
}

#[derive(Deserialize)]
struct Field {
    name: String,
    label: String,
    kind: String,
    #[serde(default)]
    options: Vec<String>,
    #[serde(default)]
    required: bool,
    placeholder: Option<String>,
}

fn kind(field: &Field) -> Option<FieldKind> {
    let options = || {
        field
            .options
            .iter()
            .cloned()
            .map(SharedString::from)
            .collect()
    };
    Some(match field.kind.as_str() {
        "text" => FieldKind::Text,
        "email" => FieldKind::Email,
        "number" => FieldKind::Number {
            min: None,
            max: None,
        },
        "note" => FieldKind::Note,
        "select" if !field.options.is_empty() => FieldKind::Select(options()),
        "choice" if !field.options.is_empty() => FieldKind::Choice(options()),
        "checkbox" => FieldKind::Checkbox,
        _ => return None,
    })
}

/// The `ask_form` binding.
pub(super) struct Form;

impl AskBinding for Form {
    fn name(&self) -> &'static str {
        "ask_form"
    }

    fn reads(&self, input: &Value) -> bool {
        parse::<Input>(input).is_some_and(|form| form.fields.iter().all(|f| kind(f).is_some()))
    }

    fn open(&self, ask: &Ask, cx: &AskContext, window: &mut Window, app: &mut App) -> AskCard {
        let Some(input) = parse::<Input>(&ask.input) else {
            return AskCard::new(|_, _| ui::Empty.into_any_element());
        };
        let fields = input
            .fields
            .iter()
            .filter_map(|field| {
                let mut one = FormField::new(field.name.clone(), field.label.clone(), kind(field)?);
                if field.required {
                    one = one.required();
                }
                if let Some(placeholder) = &field.placeholder {
                    one = one.placeholder(placeholder.clone());
                }
                Some(one)
            })
            .collect::<Vec<_>>();
        let card = app.new(|cx| {
            let mut card = FormCard::new(input.title.clone(), fields, window, cx).skippable(true);
            if let Some(description) = &input.description {
                card = card.description(description.clone());
            }
            if let Some(label) = &input.submit_label {
                card = card.submit_label(label.clone());
            }
            card
        });
        let on_answer = cx.on_answer.clone();
        let events = window.subscribe(&card, app, move |_, event, window, cx| {
            let values = match event {
                FormCardEvent::Submit(values) => values,
                FormCardEvent::Skipped => return send(&on_answer, Reply::Skipped, window, cx),
            };
            let values = values
                .iter()
                .map(|(name, value)| {
                    let value = match value {
                        FormValue::Text(text) => Value::String(text.to_string()),
                        FormValue::Flag(on) => Value::Bool(*on),
                    };
                    (name.to_string(), value)
                })
                .collect::<Vec<_>>();
            send(&on_answer, Reply::Given(Value::object(values)), window, cx);
        });
        let form = card.clone();
        AskCard::new(move |_, _| card.clone().into_any_element())
            .keep(events)
            .reopens(move |cx| {
                form.update(cx, |form, cx| {
                    form.set_status(FormStatus::Editing, cx);
                    // A skipped form cannot be opened again.
                    !form.frozen()
                })
            })
    }
}
