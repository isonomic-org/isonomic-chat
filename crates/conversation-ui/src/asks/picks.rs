// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The asks drawn on each render from what the person picked so far:
//! quick decisions, a start time on one day, and a date or a range of
//! dates. What they pick stays on the card until they send it.

use super::{AnswerHandler, AskBinding, AskCard, AskContext, parse, send};
use conversation_model::schema::Value;
use conversation_model::{Ask, Reply};
use serde::Deserialize;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::{Disableable as _, v_flex};
use ui::extra::period_picker::{PeriodPicker, Ymd};
use ui::extra::quick_decision_list::{DecisionAnswer, QuickDecision, QuickDecisionList};
use ui::extra::time_slot_picker::TimeSlotPicker;
use ui::prelude::*;
use ui::{AnyElement, App, ElementId, Entity, SharedString, Window, div};

#[derive(Deserialize)]
struct DecisionsInput {
    decisions: Vec<Decision>,
}

#[derive(Deserialize)]
struct Decision {
    id: String,
    title: String,
    detail: Option<String>,
    primary: String,
    secondary: String,
}

#[derive(Deserialize)]
struct SlotInput {
    label: String,
    first_hour: u32,
    last_hour: u32,
    step_minutes: u32,
    length_minutes: u32,
    #[serde(default)]
    booked_minutes: Vec<u32>,
}

#[derive(Deserialize)]
struct PeriodInput {
    label: String,
    today: String,
}

/// A date written `YYYY-MM-DD`.
pub(crate) fn ymd(text: &str) -> Option<Ymd> {
    let mut parts = text.split('-');
    let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
    let ymd = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
    (parts.next().is_none() && (1..=12).contains(&ymd.1) && (1..=31).contains(&ymd.2))
        .then_some(ymd)
}

fn date((y, m, d): Ymd) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

/// Change what the person picked and draw the card again.
fn pick<T: 'static>(
    state: &Entity<T>,
    window: &mut Window,
    cx: &mut App,
    change: impl FnOnce(&mut T),
) {
    state.update(cx, |state, cx| {
        change(state);
        cx.notify();
    });
    window.refresh();
}

/// A picker with Send, which sends `answer` once there is one.
pub(super) fn with_send(
    body: AnyElement,
    id: ElementId,
    label: SharedString,
    answer: Option<Value>,
    on_answer: AnswerHandler,
) -> AnyElement {
    let ready = answer.is_some();
    let send_button = Button::new(id)
        .primary()
        .label(label)
        .disabled(!ready)
        .on_click(move |_, window, cx| {
            if let Some(values) = answer.clone() {
                send(&on_answer, Reply::Given(values), window, cx);
            }
        });
    v_flex()
        .w_full()
        .gap_3()
        .child(body)
        .child(div().flex().justify_end().child(send_button))
        .into_any_element()
}

/// `ask_decisions`: quick either-or decisions. Once every one is made, the
/// answer goes back.
pub(super) struct Decisions;

impl AskBinding for Decisions {
    fn name(&self) -> &'static str {
        "ask_decisions"
    }

    fn reads(&self, input: &Value) -> bool {
        parse::<DecisionsInput>(input).is_some()
    }

    fn open(&self, ask: &Ask, cx: &AskContext, _: &mut Window, app: &mut App) -> AskCard {
        let Some(input) = parse::<DecisionsInput>(&ask.input) else {
            return AskCard::new(|_, _| ui::Empty.into_any_element());
        };
        let state = app.new(|_| BTreeMap::<String, &'static str>::new());
        let (id, on_answer) = (AskContext::part_id(ask, "decisions"), cx.on_answer.clone());
        // The list marks what was decided on it: opened again, it is a new one.
        let opened = Rc::new(Cell::new(0u64));
        let shown = opened.clone();
        AskCard::new(move |_, cx| {
            let made = state.read(cx).clone();
            let open = input
                .decisions
                .iter()
                .filter(|d| !made.contains_key(&d.id))
                .map(|d| {
                    let mut one = QuickDecision::new(d.id.clone(), d.title.clone())
                        .answers(d.primary.clone(), d.secondary.clone());
                    if let Some(detail) = &d.detail {
                        one = one.detail(detail.clone());
                    }
                    one
                });
            let all: Vec<String> = input.decisions.iter().map(|d| d.id.clone()).collect();
            let (skip, decide, state) = (on_answer.clone(), on_answer.clone(), state.clone());
            QuickDecisionList::new((id.clone(), shown.get().to_string()))
                .decisions(open)
                // The answer is keyed by every decision, so skipping one
                // skips the ask.
                .on_skip(move |_, window, cx: &mut App| send(&skip, Reply::Skipped, window, cx))
                .on_decide(move |decision, answer, window, cx: &mut App| {
                    let picked = match answer {
                        DecisionAnswer::Primary => "primary",
                        DecisionAnswer::Secondary => "secondary",
                    };
                    let mut now = state.read(cx).clone();
                    now.insert(decision.to_string(), picked);
                    if !all.iter().all(|id| now.contains_key(id)) {
                        return pick(&state, window, cx, |made| *made = now);
                    }
                    // The last one is not kept on the card: were the answer
                    // refused, it is the one to decide again.
                    let values = now
                        .into_iter()
                        .map(|(id, picked)| (id, Value::String(picked.to_owned())))
                        .collect::<Vec<_>>();
                    send(&decide, Reply::Given(Value::object(values)), window, cx);
                })
                .into_any_element()
        })
        .reopens(move |_| {
            opened.set(opened.get() + 1);
            true
        })
    }
}

/// `ask_time_slot`: a start time on one day.
pub(super) struct Slot;

impl AskBinding for Slot {
    fn name(&self) -> &'static str {
        "ask_time_slot"
    }

    fn reads(&self, input: &Value) -> bool {
        parse::<SlotInput>(input).is_some_and(|s| s.first_hour <= s.last_hour && s.last_hour < 24)
    }

    fn open(&self, ask: &Ask, cx: &AskContext, _: &mut Window, app: &mut App) -> AskCard {
        let Some(input) = parse::<SlotInput>(&ask.input) else {
            return AskCard::new(|_, _| ui::Empty.into_any_element());
        };
        let state = app.new(|_| None::<u32>);
        let on_answer = cx.on_answer.clone();
        let label = cx.copy.send_answer.clone();
        let (id, send_id) = (
            AskContext::part_id(ask, "slot"),
            AskContext::part_id(ask, "send"),
        );
        AskCard::new(move |_, cx| {
            let picked = *state.read(cx);
            let (skip, picks) = (on_answer.clone(), state.clone());
            let picker = TimeSlotPicker::new(id.clone(), picked)
                .on_skip(move |window, cx| send(&skip, Reply::Skipped, window, cx))
                .hours(
                    input.first_hour * 60,
                    input.last_hour * 60,
                    input.step_minutes,
                )
                .length(input.length_minutes)
                .booked(input.booked_minutes.clone())
                .label(input.label.clone())
                .on_pick(move |start, window, cx| {
                    pick(&picks, window, cx, |picked| *picked = Some(start));
                });
            let answer = picked
                .map(|start| Value::object([("start_minutes", Value::from(u64::from(start)))]));
            with_send(
                picker.into_any_element(),
                send_id.clone(),
                label.clone(),
                answer,
                on_answer.clone(),
            )
        })
        .reopens(|_| true)
    }
}

/// What the person picked on a period: the span, and the month shown.
#[derive(Default)]
struct Span {
    span: (Option<Ymd>, Option<Ymd>),
    month: Option<(i32, u32)>,
}

/// `ask_period`: a date or a range of dates. One day is a range of one.
pub(super) struct Period;

impl AskBinding for Period {
    fn name(&self) -> &'static str {
        "ask_period"
    }

    fn reads(&self, input: &Value) -> bool {
        parse::<PeriodInput>(input).is_some_and(|p| ymd(&p.today).is_some())
    }

    fn open(&self, ask: &Ask, cx: &AskContext, _: &mut Window, app: &mut App) -> AskCard {
        let Some((input, today)) = parse::<PeriodInput>(&ask.input)
            .and_then(|p| Some((ymd(&p.today)?, p)).map(|(t, p)| (p, t)))
        else {
            return AskCard::new(|_, _| ui::Empty.into_any_element());
        };
        let state = app.new(|_| Span::default());
        let on_answer = cx.on_answer.clone();
        let label = cx.copy.send_answer.clone();
        let (id, send_id) = (
            AskContext::part_id(ask, "period"),
            AskContext::part_id(ask, "send"),
        );
        AskCard::new(move |_, cx| {
            let picked = state.read(cx);
            let (span, month) = (picked.span, picked.month);
            let shown = month.unwrap_or((today.0, today.1));
            let (skip, spans, months) = (on_answer.clone(), state.clone(), state.clone());
            let picker = PeriodPicker::new(id.clone(), today)
                .on_skip(move |window, cx| send(&skip, Reply::Skipped, window, cx))
                .span(span.0, span.1)
                .first_month(shown.0, shown.1)
                .on_span(move |start, end, window, cx| {
                    pick(&spans, window, cx, |picked| picked.span = (start, end));
                })
                .on_month(move |step, window, cx| {
                    pick(&months, window, cx, |picked| {
                        let (y, m) = picked.month.unwrap_or(shown);
                        let n = y * 12 + m as i32 - 1 + step;
                        picked.month = Some((n.div_euclid(12), n.rem_euclid(12) as u32 + 1));
                    });
                });
            let answer = span.0.map(|start| {
                let end = span.1.unwrap_or(start);
                Value::object([
                    ("start", Value::String(date(start))),
                    ("end", Value::String(date(end))),
                ])
            });
            let body = v_flex()
                .gap_2()
                .child(SharedString::from(input.label.clone()))
                .child(picker)
                .into_any_element();
            with_send(
                body,
                send_id.clone(),
                label.clone(),
                answer,
                on_answer.clone(),
            )
        })
        .reopens(|_| true)
    }
}

#[cfg(test)]
mod tests {
    use super::ymd;

    #[test]
    fn a_date_reads_only_when_whole() {
        assert_eq!(ymd("2026-12-19"), Some((2026, 12, 19)));
        assert_eq!(ymd("2026-13-01"), None);
        assert_eq!(ymd("2026-12"), None);
        assert_eq!(ymd("2026-12-19-1"), None);
        assert_eq!(ymd("soon"), None);
    }
}
