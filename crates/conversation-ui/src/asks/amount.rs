// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! `ask_amount`: one number within a range, through Isonomic UI's amount
//! stepper. The number shown goes back only when the person sends it;
//! Skip, or Escape in the field, skips.

use super::{AskBinding, AskCard, AskContext, parse, send};
use conversation_model::schema::Value;
use conversation_model::{Ask, Reply};
use serde::Deserialize;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::{h_flex, v_flex};
use ui::extra::amount_stepper::{AmountEvent, AmountStepper};
use ui::prelude::*;
use ui::{App, SharedString, Window};

#[derive(Deserialize)]
struct Input {
    label: String,
    min: f64,
    max: f64,
    step: f64,
    decimals: u8,
    unit: String,
    unit_position: String,
}

/// The `ask_amount` binding.
pub(super) struct Amount;

fn read(input: &Value) -> Option<Input> {
    parse::<Input>(input).filter(|a| {
        a.min.is_finite()
            && a.max.is_finite()
            && a.min <= a.max
            && a.step > 0.0
            && a.decimals <= 4
            && matches!(a.unit_position.as_str(), "before" | "after")
    })
}

impl AskBinding for Amount {
    fn name(&self) -> &'static str {
        "ask_amount"
    }

    fn reads(&self, input: &Value) -> bool {
        read(input).is_some()
    }

    fn open(&self, ask: &Ask, cx: &AskContext, window: &mut Window, app: &mut App) -> AskCard {
        let Some(input) = read(&ask.input) else {
            return AskCard::new(|_, _| ui::Empty.into_any_element());
        };
        let stepper = app.new(|cx| {
            let mut stepper = AmountStepper::new(input.label.clone(), input.min, window, cx)
                .range(input.min, input.max, window, cx)
                .step(input.step)
                .decimals(usize::from(input.decimals), window, cx)
                .skippable(true);
            let unit = input.unit.trim();
            if !unit.is_empty() {
                stepper = match input.unit_position.as_str() {
                    "before" => stepper.prefix_unit(unit.to_owned()),
                    _ => stepper.suffix_unit(unit.to_owned()),
                };
            }
            stepper
        });
        let skipped = cx.on_answer.clone();
        let events = window.subscribe(&stepper, app, move |_, event, window, cx| {
            if *event == AmountEvent::Skipped {
                send(&skipped, Reply::Skipped, window, cx);
            }
        });
        let (on_answer, copy) = (cx.on_answer.clone(), cx.copy.clone());
        let (send_id, skip_id) = (
            AskContext::part_id(ask, "send"),
            AskContext::part_id(ask, "skip"),
        );
        let label = SharedString::from(input.label.clone());
        let again = stepper.clone();
        let decimals = input.decimals;
        AskCard::new(move |_, _| {
            let (sent, skip, value) = (on_answer.clone(), on_answer.clone(), stepper.clone());
            let send_button = Button::new(send_id.clone())
                .primary()
                .label(copy.send_answer.clone())
                .on_click(move |_, window, cx| {
                    let amount = value.read(cx).value();
                    let values = Value::object([("value", number(amount, decimals))]);
                    send(&sent, Reply::Given(values), window, cx);
                });
            let skip_button = Button::new(skip_id.clone())
                .ghost()
                .label(copy.skip_answer.clone())
                .on_click(move |_, window, cx| send(&skip, Reply::Skipped, window, cx));
            v_flex()
                .w_full()
                .gap_3()
                .child(label.clone())
                .child(stepper.clone())
                .child(
                    h_flex()
                        .justify_end()
                        .gap_2()
                        .child(skip_button)
                        .child(send_button),
                )
                .into_any_element()
        })
        .keep(events)
        .reopens(move |cx| {
            // Escape froze it as skipped; the amount stays.
            again.update(cx, |stepper, cx| stepper.set_unanswered(None, cx));
            true
        })
    }
}

/// The amount as it goes back: a whole number when the ask takes no
/// decimals, so `{"value":100}` and not `{"value":100.0}`.
fn number(amount: f64, decimals: u8) -> Value {
    if decimals == 0 && amount.fract() == 0.0 && amount.abs() < 2f64.powi(53) {
        // Exact: a whole number this small fits an i64 without loss.
        Value::from(amount as i64)
    } else {
        Value::from(amount)
    }
}

#[cfg(test)]
mod tests {
    use super::{number, read};
    use conversation_model::schema::Value;

    fn input(min: f64, max: f64, step: f64) -> Value {
        Value::object([
            ("label", Value::String("Budget".into())),
            ("min", Value::from(min)),
            ("max", Value::from(max)),
            ("step", Value::from(step)),
            ("decimals", Value::from(0u64)),
            ("unit", Value::String("$".into())),
            ("unit_position", Value::String("before".into())),
        ])
    }

    #[test]
    fn only_a_range_in_order_with_a_forward_step_reads() {
        assert!(read(&input(0.0, 500.0, 25.0)).is_some());
        assert!(read(&input(10.0, 5.0, 1.0)).is_none());
        assert!(read(&input(0.0, 5.0, 0.0)).is_none());
        assert!(read(&Value::Null).is_none());
    }

    #[test]
    fn no_decimals_sends_a_whole_number() {
        assert_eq!(number(100.0, 0), Value::from(100i64));
        assert_eq!(number(-25.0, 0), Value::from(-25i64));
        assert_eq!(number(12.5, 0), Value::from(12.5));
        assert_eq!(number(12.5, 1), Value::from(12.5));
        let limit = 2f64.powi(53);
        assert_eq!(number(limit, 0), Value::from(limit));
        assert_eq!(number(100.0, 2), Value::from(100.0));
    }
}
