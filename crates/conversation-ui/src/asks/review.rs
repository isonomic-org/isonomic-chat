// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! `ask_review`: a draft the model wrote, which the person approves,
//! edits or rejects before it is used. The answer goes back only when
//! they press one: `{"decision": "approve" | "edit" | "reject", "text"?}`,
//! the edited text with an edit. Skip sends no answer.
//!
//! Isonomic UI has no review card for a draft that goes to no one yet
//! (isonomic-ui-kit #600): this is a plain placeholder of the kit's text
//! view, text field and buttons until it does.

use super::{AskBinding, AskCard, AskContext, parse, send};
use crate::contained::Contained as _;
use conversation_model::schema::Value;
use conversation_model::{Ask, Reply};
use serde::Deserialize;
use std::cell::Cell;
use std::rc::Rc;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::input::{Textarea, TextareaState};
use ui::component::text::TextView;
use ui::component::{ActiveTheme as _, h_flex, v_flex};
use ui::prelude::*;
use ui::{App, SharedString, Window, div};

#[derive(Deserialize)]
struct Input {
    title: String,
    draft: String,
    purpose: Option<String>,
}

/// The `ask_review` binding.
pub(super) struct Review;

fn read(input: &Value) -> Option<Input> {
    parse::<Input>(input).filter(|i| !i.title.trim().is_empty() && !i.draft.trim().is_empty())
}

/// The answer for a decision: an edit carries its text, and an edit that
/// changed nothing is an approval. Empty text is no answer.
pub(crate) fn decision(draft: &str, edited: Option<&str>, reject: bool) -> Option<Value> {
    let decide = |what: &str| Value::object([("decision", Value::String(what.into()))]);
    match (reject, edited.map(str::trim)) {
        (true, _) => Some(decide("reject")),
        (false, None) => Some(decide("approve")),
        (false, Some("")) => None,
        (false, Some(text)) if text == draft.trim() => Some(decide("approve")),
        (false, Some(text)) => Some(Value::object([
            ("decision", Value::String("edit".into())),
            ("text", Value::String(text.to_owned())),
        ])),
    }
}

impl AskBinding for Review {
    fn name(&self) -> &'static str {
        "ask_review"
    }

    fn reads(&self, input: &Value) -> bool {
        read(input).is_some()
    }

    fn open(&self, ask: &Ask, cx: &AskContext, window: &mut Window, app: &mut App) -> AskCard {
        let Some(input) = read(&ask.input) else {
            return AskCard::new(|_, _| ui::Empty.into_any_element());
        };
        let draft = input.draft.clone();
        let field = app.new(|cx| {
            let mut field = TextareaState::new(window, cx).auto_grow(3, 12);
            field.set_value(draft.clone(), window, cx);
            field
        });
        let editing = Rc::new(Cell::new(false));
        let (on_answer, copy) = (cx.on_answer.clone(), cx.copy.clone());
        let id = |part: &str| AskContext::part_id(ask, part);
        let ids = [
            id("draft"),
            id("approve"),
            id("edit"),
            id("reject"),
            id("skip"),
        ];
        let (title, purpose) = (SharedString::from(input.title), input.purpose);
        AskCard::new(move |_, app| {
            let [draft_id, approve_id, edit_id, reject_id, skip_id] = ids.clone();
            let open = editing.get();
            let answer = |reject: bool| {
                let (on_answer, field, draft) = (on_answer.clone(), field.clone(), draft.clone());
                move |_: &ui::ClickEvent, window: &mut Window, cx: &mut App| {
                    let text = field.read(cx).value().to_string();
                    let edited = open.then_some(text.as_str());
                    if let Some(values) = decision(&draft, edited, reject) {
                        send(&on_answer, Reply::Given(values), window, cx);
                    }
                }
            };
            let toggle = editing.clone();
            let body = match open {
                true => Textarea::new(&field).into_any_element(),
                false => TextView::markdown(draft_id, draft.clone())
                    .contained()
                    .selectable(true)
                    .into_any_element(),
            };
            let skip = on_answer.clone();
            v_flex()
                .w_full()
                .gap_3()
                .child(
                    div()
                        .font_weight(ui::FontWeight::MEDIUM)
                        .child(title.clone()),
                )
                .children(purpose.clone().map(|purpose| {
                    div()
                        .text_sm()
                        .text_color(app.theme().muted_foreground)
                        .child(purpose)
                }))
                .child(body)
                .child(
                    h_flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new(skip_id)
                                .ghost()
                                .label(copy.skip_answer.clone())
                                .on_click(move |_, w, cx| send(&skip, Reply::Skipped, w, cx)),
                        )
                        .child(
                            Button::new(reject_id)
                                .outline()
                                .label(copy.review_reject.clone())
                                .on_click(answer(true)),
                        )
                        .when(!open, |row| {
                            row.child(
                                Button::new(edit_id)
                                    .outline()
                                    .label(copy.review_edit.clone())
                                    .on_click(move |_, window, _| {
                                        toggle.set(true);
                                        window.refresh();
                                    }),
                            )
                        })
                        .child(
                            Button::new(approve_id)
                                .primary()
                                .label(match open {
                                    true => copy.review_send_edit.clone(),
                                    false => copy.review_approve.clone(),
                                })
                                .on_click(answer(false)),
                        ),
                )
                .into_any_element()
        })
        .reopens(|_| true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decided(value: Option<Value>) -> Option<String> {
        value.map(|v| serde_json::to_string(&v).unwrap())
    }

    #[test]
    fn each_decision_has_its_answer() {
        let draft = "Thanks for the order.";
        assert_eq!(
            decided(decision(draft, None, false)).as_deref(),
            Some(r#"{"decision":"approve"}"#)
        );
        assert_eq!(
            decided(decision(draft, None, true)).as_deref(),
            Some(r#"{"decision":"reject"}"#)
        );
        assert_eq!(
            decided(decision(draft, Some("Thanks a lot."), false)).as_deref(),
            Some(r#"{"decision":"edit","text":"Thanks a lot."}"#)
        );
    }

    #[test]
    fn an_unchanged_edit_approves_and_an_emptied_one_is_no_answer() {
        let draft = "Thanks for the order.";
        assert_eq!(
            decided(decision(draft, Some(" Thanks for the order. "), false)).as_deref(),
            Some(r#"{"decision":"approve"}"#)
        );
        assert_eq!(decision(draft, Some("  "), false), None);
    }

    #[test]
    fn only_a_titled_draft_reads() {
        let input = |title: &str, draft: &str| {
            Value::object([
                ("title", Value::String(title.into())),
                ("draft", Value::String(draft.into())),
            ])
        };
        assert!(read(&input("Reply", "Hi")).is_some());
        assert!(read(&input("", "Hi")).is_none());
        assert!(read(&input("Reply", " ")).is_none());
    }
}
