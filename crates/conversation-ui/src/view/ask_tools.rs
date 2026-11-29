// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The app's ask tools, each through its Isonomic UI component: a short
//! form, quick either-or decisions, a start time on one day, and a date or
//! range of dates. What the person picks stays in the view until they send
//! it; nothing goes back without their input. An input the binding cannot
//! read falls back to the question card, which takes their words.

use super::ConversationView;
use conversation_model::schema::Value;
use conversation_model::{Ask, Reply};
use serde::Deserialize;
use std::collections::BTreeMap;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::{Disableable as _, v_flex};
use ui::extra::form_card::{FieldKind, FormCard, FormCardEvent, FormField, FormValue};
use ui::extra::period_picker::{PeriodPicker, Ymd};
use ui::extra::quick_decision_list::{DecisionAnswer, QuickDecision, QuickDecisionList};
use ui::extra::time_slot_picker::TimeSlotPicker;
use ui::prelude::*;
use ui::{AnyElement, App, ElementId, Entity, SharedString, Subscription, Window, div};

/// The ask tools the kit draws with their own components. `ask_amount`
/// is not among them: it would show as the plain question card.
pub const ASK_TOOLS_DRAWN: [&str; 4] = ["ask_form", "ask_decisions", "ask_time_slot", "ask_period"];

/// The specs of the ask tools the kit draws, as the engine defines them,
/// for [`ConversationView::set_ask_tools`].
pub fn ask_tool_specs() -> Vec<conversation_model::schema::ToolSpec> {
    use conversation_model::schema::ask::{ASK_SPECS, ask_tool_spec};
    ASK_SPECS
        .iter()
        .filter(|spec| ASK_TOOLS_DRAWN.contains(&spec.name))
        .map(ask_tool_spec)
        .collect()
}

/// What the person has picked on an open ask, before sending.
#[derive(Clone, Debug, Default)]
pub(crate) struct Picks {
    decisions: BTreeMap<String, &'static str>,
    slot: Option<u32>,
    span: (Option<Ymd>, Option<Ymd>),
    month: Option<(i32, u32)>,
}

#[derive(Deserialize)]
struct Form {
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

#[derive(Deserialize)]
struct Decisions {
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
struct Slot {
    label: String,
    first_hour: u32,
    last_hour: u32,
    step_minutes: u32,
    length_minutes: u32,
    #[serde(default)]
    booked_minutes: Vec<u32>,
}

#[derive(Deserialize)]
struct Period {
    label: String,
    today: String,
}

fn parse<T: for<'de> Deserialize<'de>>(input: &Value) -> Option<T> {
    serde_json::to_value(input)
        .ok()
        .and_then(|value| serde_json::from_value(value).ok())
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

/// Whether the view draws this ask itself from its picks (decisions, a
/// time slot, a period) and can read its input.
pub(super) fn drawn_inline(ask: &Ask) -> bool {
    match ask.tool.as_deref() {
        Some("ask_decisions") => parse::<Decisions>(&ask.input).is_some(),
        Some("ask_time_slot") => parse::<Slot>(&ask.input)
            .is_some_and(|s| s.first_hour <= s.last_hour && s.last_hour < 24),
        Some("ask_period") => parse::<Period>(&ask.input).is_some_and(|p| ymd(&p.today).is_some()),
        _ => false,
    }
}

/// The person skipped the open ask.
fn skipped(view: &ui::WeakEntity<ConversationView>, cx: &mut App) {
    let _ = view.update(cx, |view, cx| view.answer(Reply::Skipped, cx));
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

/// The form for an `ask_form` call it can read, with the subscription that
/// sends its answer.
pub(super) fn form(
    ask: &Ask,
    window: &mut Window,
    cx: &mut Context<ConversationView>,
) -> Option<(Entity<FormCard>, Subscription)> {
    if ask.tool.as_deref() != Some("ask_form") {
        return None;
    }
    let input: Form = parse(&ask.input)?;
    let mut fields = Vec::new();
    for field in &input.fields {
        let mut one = FormField::new(field.name.clone(), field.label.clone(), kind(field)?);
        if field.required {
            one = one.required();
        }
        if let Some(placeholder) = &field.placeholder {
            one = one.placeholder(placeholder.clone());
        }
        fields.push(one);
    }
    let card = cx.new(|cx| {
        let mut card = FormCard::new(input.title.clone(), fields, window, cx).skippable(true);
        if let Some(description) = &input.description {
            card = card.description(description.clone());
        }
        if let Some(label) = &input.submit_label {
            card = card.submit_label(label.clone());
        }
        card
    });
    let events = cx.subscribe_in(&card, window, |this, _, event, _, cx| {
        let values = match event {
            FormCardEvent::Submit(values) => values,
            FormCardEvent::Skipped => return this.answer(Reply::Skipped, cx),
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
        this.answer(Reply::Given(Value::object(values)), cx);
    });
    Some((card, events))
}

impl ConversationView {
    /// The app's ask tools (from the SDK's ask specs), offered to every
    /// session this view follows. Without them the model can only ask in
    /// words.
    pub fn set_ask_tools(
        &mut self,
        specs: Vec<conversation_model::schema::ToolSpec>,
        cx: &mut Context<Self>,
    ) {
        self.ask_tools = specs;
        if let Some(session) = self.session() {
            self.register_ask_tools(&session, cx);
        }
    }

    pub(super) fn register_ask_tools(
        &mut self,
        session: &conversation_model::schema::SessionId,
        cx: &mut Context<Self>,
    ) {
        if self.ask_tools.is_empty() {
            return;
        }
        let request = self.host.register_tools(session, self.ask_tools.clone());
        // A host that does not take them (a profile without ask widgets,
        // say) leaves the model asking in words: nothing for the person
        // to act on, so nothing is shown.
        self.spawn_request(cx, async move |_, _| {
            let _ = request.await;
        });
    }

    /// The card for an ask the view draws from its picks.
    pub(super) fn picks_card(&mut self, ask: &Ask, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.weak_entity();
        let picks = self.picks.clone();
        let id = |part: &str| ElementId::Name(format!("ask-{part}-{}", ask.id.as_str()).into());
        let send_label = self.copy.send_answer.clone();
        match ask.tool.as_deref() {
            Some("ask_decisions") => {
                let Some(input) = parse::<Decisions>(&ask.input) else {
                    return ui::Empty.into_any_element();
                };
                let open = input
                    .decisions
                    .iter()
                    .filter(|d| !picks.decisions.contains_key(&d.id))
                    .map(|d| {
                        let mut one = QuickDecision::new(d.id.clone(), d.title.clone())
                            .answers(d.primary.clone(), d.secondary.clone());
                        if let Some(detail) = &d.detail {
                            one = one.detail(detail.clone());
                        }
                        one
                    });
                let all: Vec<String> = input.decisions.iter().map(|d| d.id.clone()).collect();
                let skip = view.clone();
                QuickDecisionList::new(id("decisions"))
                    .decisions(open)
                    // The answer is keyed by every decision, so skipping
                    // one skips the ask.
                    .on_skip(move |_, _, cx: &mut App| skipped(&skip, cx))
                    .on_decide(move |decision, answer, _, cx: &mut App| {
                        let (decision, all) = (decision.to_string(), all.clone());
                        let _ = view.update(cx, |view, cx| {
                            view.pick_decision(decision, answer, &all, cx)
                        });
                    })
                    .into_any_element()
            }
            Some("ask_time_slot") => {
                let Some(input) = parse::<Slot>(&ask.input) else {
                    return ui::Empty.into_any_element();
                };
                let (pick, skip) = (view.clone(), view.clone());
                let picker = TimeSlotPicker::new(id("slot"), picks.slot)
                    .on_skip(move |_, cx| skipped(&skip, cx))
                    .hours(input.first_hour, input.last_hour, input.step_minutes)
                    .length(input.length_minutes)
                    .booked(input.booked_minutes.clone())
                    .label(input.label.clone())
                    .on_pick(move |start, _, cx| {
                        let _ = pick.update(cx, |view, cx| {
                            view.picks.slot = Some(start);
                            cx.notify();
                        });
                    });
                let answer = picks
                    .slot
                    .map(|start| Value::object([("start_minutes", Value::from(u64::from(start)))]));
                self.with_send(
                    picker.into_any_element(),
                    id("send"),
                    send_label,
                    answer,
                    view,
                )
            }
            Some("ask_period") => {
                let Some((input, today)) = parse::<Period>(&ask.input)
                    .and_then(|p| Some((ymd(&p.today)?, p)).map(|(t, p)| (p, t)))
                else {
                    return ui::Empty.into_any_element();
                };
                let (span, month, skip) = (view.clone(), view.clone(), view.clone());
                let (first, _) = picks.span;
                let shown = picks.month.unwrap_or((today.0, today.1));
                let picker = PeriodPicker::new(id("period"), today)
                    .on_skip(move |_, cx| skipped(&skip, cx))
                    .span(picks.span.0, picks.span.1)
                    .first_month(shown.0, shown.1)
                    .on_span(move |start, end, _, cx| {
                        let _ = span.update(cx, |view, cx| {
                            view.picks.span = (start, end);
                            cx.notify();
                        });
                    })
                    .on_month(move |step, _, cx| {
                        let _ = month.update(cx, |view, cx| {
                            let (y, m) = view.picks.month.unwrap_or((shown.0, shown.1));
                            let n = y * 12 + m as i32 - 1 + step;
                            view.picks.month =
                                Some((n.div_euclid(12), n.rem_euclid(12) as u32 + 1));
                            cx.notify();
                        });
                    });
                // One day is a range of one.
                let answer = first.map(|start| {
                    let end = picks.span.1.unwrap_or(start);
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
                self.with_send(body, id("send"), send_label, answer, view)
            }
            _ => ui::Empty.into_any_element(),
        }
    }

    /// A picker with Send, which sends `answer` once there is one.
    fn with_send(
        &self,
        body: AnyElement,
        id: ElementId,
        label: SharedString,
        answer: Option<Value>,
        view: ui::WeakEntity<Self>,
    ) -> AnyElement {
        let ready = answer.is_some();
        let send = Button::new(id)
            .primary()
            .label(label)
            .disabled(!ready)
            .on_click(move |_, _, cx| {
                if let Some(values) = answer.clone() {
                    let _ = view.update(cx, |view, cx| view.answer(Reply::Given(values), cx));
                }
            });
        v_flex()
            .w_full()
            .gap_3()
            .child(body)
            .child(div().flex().justify_end().child(send))
            .into_any_element()
    }

    /// One decision made; once every decision is, the answer goes back.
    fn pick_decision(
        &mut self,
        decision: String,
        answer: DecisionAnswer,
        all: &[String],
        cx: &mut Context<Self>,
    ) {
        let picked = match answer {
            DecisionAnswer::Primary => "primary",
            DecisionAnswer::Secondary => "secondary",
        };
        self.picks.decisions.insert(decision, picked);
        if all.iter().all(|id| self.picks.decisions.contains_key(id)) {
            let values = self
                .picks
                .decisions
                .iter()
                .map(|(id, picked)| (id.clone(), Value::String((*picked).to_owned())))
                .collect::<Vec<_>>();
            self.answer(Reply::Given(Value::object(values)), cx);
        } else {
            cx.notify();
        }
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
