// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! `show_recommendation`: one suggested option and its reason, on Isonomic
//! UI's recommendation card. The person may accept it, once: the accept
//! goes to the session as their message, with the `accept` action.
//!
//! The card has no read-only state yet (isonomic-ui-kit #599): wherever it
//! cannot take the person's answer (the host cannot send one, it was
//! answered, or the view cannot send now) the suggestion shows as text,
//! with a quiet line once accepted.

use conversation_model::schema::Value;
use serde::Deserialize;
use ui::component::text::TextView;
use ui::component::{ActiveTheme as _, v_flex};
use ui::extra::recommendation_card::{RecommendationCard, RecommendationOption};
use ui::prelude::*;
use ui::{AnyElement, App, ElementId, div};

use crate::contained::Contained as _;
use crate::spoken::Spoken as _;

use super::{BindError, WidgetBinding, WidgetContext, WidgetProps, parse};

pub(super) struct Recommendation;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
struct Input {
    title: String,
    reason: String,
    points: Vec<String>,
}

/// The card's props.
#[derive(Clone, Debug, PartialEq)]
pub struct RecommendationProps {
    /// What it suggests.
    pub title: String,
    /// Why.
    pub reason: String,
    /// Up to four points in its favour.
    pub points: Vec<String>,
}

impl From<Input> for RecommendationProps {
    fn from(input: Input) -> Self {
        Self {
            title: input.title,
            reason: input.reason,
            points: input.points,
        }
    }
}

impl WidgetBinding for Recommendation {
    fn name(&self) -> &'static str {
        "show_recommendation"
    }

    fn props(&self, input: &Value) -> Result<WidgetProps, BindError> {
        let input: Input = parse(input)?;
        if input.title.trim().is_empty() || input.reason.trim().is_empty() {
            return Err(BindError(
                "a recommendation needs a title and a reason".into(),
            ));
        }
        Ok(WidgetProps::new(RecommendationProps::from(input)))
    }

    fn writing_props(&self, input: &Value) -> Option<WidgetProps> {
        let input: Input = parse(input).ok()?;
        Some(WidgetProps::new(RecommendationProps::from(input)))
    }

    fn render(&self, props: &WidgetProps, cx: &WidgetContext, app: &App) -> AnyElement {
        let Some(props) = props.get::<RecommendationProps>() else {
            return ui::Empty.into_any_element();
        };
        let on_accept = cx.on_action.clone().filter(|_| cx.taken.is_none());
        if !cx.writing && on_accept.is_none() {
            return as_text(props, cx, app);
        }
        let option =
            RecommendationOption::new("0", props.title.clone()).reason(props.reason.clone());
        let mut card = RecommendationCard::new(cx.id.clone())
            .title(cx.copy.suggestion.clone())
            .option(option)
            .writing(cx.writing);
        if let Some(on_accept) = on_accept.filter(|_| !cx.writing) {
            let text = cx.copy.accepted_message(props.title.trim());
            card = card.on_accept(move |_, window, app| {
                let values = Value::object(Vec::<(String, Value)>::new());
                on_accept("accept", values, text.clone(), window, app);
            });
        }
        v_flex()
            .w_full()
            .min_w_0()
            .gap_2()
            .child(card)
            .when(!props.points.is_empty(), |this| {
                this.child(
                    TextView::markdown(part(cx, "points"), bullets(&props.points)).contained(),
                )
            })
            .into_any_element()
    }
}

/// The suggestion as text: what it suggests, why, its points, and once
/// accepted, a quiet line saying so.
fn as_text(props: &RecommendationProps, cx: &WidgetContext, app: &App) -> AnyElement {
    let mut text = format!("**{}**\n\n{}", props.title.trim(), props.reason.trim());
    if !props.points.is_empty() {
        text.push_str("\n\n");
        text.push_str(&bullets(&props.points));
    }
    v_flex()
        .w_full()
        .min_w_0()
        .gap_1()
        .child(
            TextView::markdown(part(cx, "text"), text)
                .contained()
                .selectable(true),
        )
        .when(cx.taken.is_some(), |this| {
            this.child(
                div()
                    .id("accepted")
                    .text_sm()
                    .text_color(app.theme().muted_foreground)
                    .child(cx.copy.accepted.clone())
                    .note(cx.copy.accepted.clone()),
            )
        })
        .into_any_element()
}

fn bullets(points: &[String]) -> String {
    points
        .iter()
        .map(|point| format!("- {}", point.trim()))
        .collect::<Vec<_>>()
        .join("\n")
}

fn part(cx: &WidgetContext, name: &'static str) -> ElementId {
    ElementId::NamedChild(cx.id.clone().into(), name.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recommendation_needs_its_title_and_reason() {
        let input = |title: &str, reason: &str| {
            Value::object([
                ("title", Value::String(title.into())),
                ("reason", Value::String(reason.into())),
                ("fallback_text", Value::String("Take it.".into())),
            ])
        };
        assert!(Recommendation.props(&input("Kite 13", "Lightest.")).is_ok());
        assert!(Recommendation.props(&input("", "Lightest.")).is_err());
        assert!(Recommendation.writing_props(&input("Ki", "")).is_some());
    }
}
