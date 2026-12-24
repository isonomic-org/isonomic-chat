// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! `show_cards`: 3 to 8 similar items as cards in a row, on Isonomic UI's
//! result carousel. The person may pick one, once: the pick goes to the
//! session as their message, with the `pick` action, and the card is
//! marked chosen from then on.

use conversation_model::schema::Value;
use serde::Deserialize;
use ui::extra::result_carousel::{ResultCarousel, ResultItem};
use ui::prelude::*;
use ui::{AnyElement, App, SharedString};

use super::{BindError, WidgetBinding, WidgetContext, WidgetProps, parse};

pub(super) struct Cards;

/// The fewest and most cards a call may show.
const CARDS: std::ops::RangeInclusive<usize> = 3..=8;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
struct Input {
    title: Option<String>,
    cards: Vec<Card>,
}

/// One card, as the model wrote it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Card {
    /// Its title.
    pub title: String,
    /// A line under the title.
    pub subtitle: Option<String>,
    /// A short description.
    pub body: Option<String>,
    /// A short fact, such as a price or a date.
    pub meta: Option<String>,
}

/// The carousel's props.
#[derive(Clone, Debug, PartialEq)]
pub struct CardsProps {
    /// Its title.
    pub title: Option<String>,
    /// Its cards, in order.
    pub cards: Vec<Card>,
}

impl WidgetBinding for Cards {
    fn name(&self) -> &'static str {
        "show_cards"
    }

    fn props(&self, input: &Value) -> Result<WidgetProps, BindError> {
        let input: Input = parse(input)?;
        if !CARDS.contains(&input.cards.len()) {
            return Err(BindError(format!("{} cards", input.cards.len())));
        }
        if input.cards.iter().any(|card| card.title.trim().is_empty()) {
            return Err(BindError("a card has no title".into()));
        }
        Ok(WidgetProps::new(CardsProps {
            title: input.title,
            cards: input.cards,
        }))
    }

    fn writing_props(&self, input: &Value) -> Option<WidgetProps> {
        let input: Input = parse(input).ok()?;
        Some(WidgetProps::new(CardsProps {
            title: input.title,
            cards: input.cards.into_iter().take(*CARDS.end()).collect(),
        }))
    }

    fn render(&self, props: &WidgetProps, cx: &WidgetContext, _: &App) -> AnyElement {
        let Some(props) = props.get::<CardsProps>() else {
            return ui::Empty.into_any_element();
        };
        // The card the person picked, by its place.
        let picked = cx
            .taken
            .filter(|taken| taken.action == "pick")
            .and_then(|taken| taken.values.get("index"))
            .and_then(|index| serde_json::to_value(index).ok())
            .and_then(|index| index.as_u64());
        let items = props
            .cards
            .iter()
            .enumerate()
            .map(|(index, card)| {
                let mut item = ResultItem::new(index.to_string(), card.title.clone())
                    .action(cx.copy.pick.clone());
                // The carousel has one quieter line: the subtitle, else the
                // description (docs/design-diffs-widgets.md).
                if let Some(line) = card.subtitle.as_ref().or(card.body.as_ref()) {
                    item = item.meta(line.clone());
                }
                if let Some(meta) = &card.meta {
                    item = item.price(meta.clone());
                }
                if picked == Some(index as u64) {
                    item = item.badge(cx.copy.picked.clone());
                }
                item
            })
            .collect();
        let title = props.title.clone().unwrap_or_default();
        let mut carousel = ResultCarousel::new(cx.id.clone(), title, items).writing(cx.writing);
        if let Some(on_action) = cx.on_action.clone().filter(|_| !cx.writing) {
            let (titles, copy) = (props.cards.clone(), cx.copy.picked_message.clone());
            carousel = carousel.on_action(move |id: &SharedString, window, app| {
                let Some((index, card)) = id
                    .parse::<usize>()
                    .ok()
                    .and_then(|index| titles.get(index).map(|card| (index, card)))
                else {
                    return;
                };
                let values = Value::object([("index", Value::from(index as u64))]);
                let text = copy.replace("{title}", card.title.trim());
                on_action("pick", values, text, window, app);
            });
        }
        carousel.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(count: usize) -> Value {
        let cards = (0..count)
            .map(|i| Value::object([("title", Value::String(format!("Card {i}")))]))
            .collect();
        Value::object([
            ("cards", Value::Array(cards)),
            ("fallback_text", Value::String("Cards.".into())),
        ])
    }

    #[test]
    fn three_to_eight_titled_cards_read() {
        assert!(Cards.props(&input(3)).is_ok());
        assert!(Cards.props(&input(8)).is_ok());
        assert!(Cards.props(&input(2)).is_err());
        assert!(Cards.props(&input(9)).is_err());
    }

    #[test]
    fn cards_still_arriving_read_as_far_as_they_go() {
        let props = Cards.writing_props(&input(1)).expect("reads");
        assert_eq!(props.get::<CardsProps>().unwrap().cards.len(), 1);
        assert!(Cards.writing_props(&Value::Null).is_none());
    }
}
