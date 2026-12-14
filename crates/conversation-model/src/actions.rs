// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Actions on shown components: the person picks a card, or accepts a
//! suggestion. An action goes to the session as a new message, the
//! sentence the person would have typed and one `json` block naming the
//! component, its call, the action and its values, and the host takes it
//! only with a user-action token minted for that call. A component takes
//! one action: once a message carries one for its call, it is frozen.

use crate::schema::{Block, CallId, Value};

/// One action on a shown component.
#[derive(Clone, Debug, PartialEq)]
pub struct ComponentAction {
    /// The component's tool, such as `show_cards`.
    pub component: String,
    /// The display call that showed it.
    pub call: CallId,
    /// The action, as the component's spec names it, such as `pick`.
    pub action: String,
    /// Its values, as the action's schema has them.
    pub values: Value,
    /// The sentence the person would have typed, shown as their message.
    pub text: String,
}

impl ComponentAction {
    /// The message that carries it: the sentence, then the action.
    pub fn blocks(&self) -> Vec<Block> {
        let action = Value::object([
            ("component", Value::String(self.component.clone())),
            ("call", Value::String(self.call.as_str().to_owned())),
            ("action", Value::String(self.action.clone())),
            ("values", self.values.clone()),
        ]);
        let mut blocks = Vec::new();
        if !self.text.trim().is_empty() {
            blocks.push(Block::text(self.text.trim()));
        }
        blocks.push(Block::Json { value: action });
        blocks
    }

    /// The action a message carries: its one `json` block with an
    /// `action` key. A block without one is not an action, and a message
    /// with two carries none, as the host takes at most one a message.
    pub fn of(content: &[Block]) -> Option<ComponentAction> {
        let mut found = content.iter().filter_map(|block| match block {
            Block::Json { value } if value.get("action").is_some() => Some(value),
            _ => None,
        });
        let (value, None) = (found.next()?, found.next()) else {
            return None;
        };
        let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
        let sentence = content
            .iter()
            .filter_map(|block| match block {
                Block::Text { text } => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        Some(ComponentAction {
            component: text("component")?,
            call: CallId::new(text("call")?),
            action: text("action")?,
            values: value
                .get("values")
                .cloned()
                .unwrap_or_else(|| Value::object(Vec::<(String, Value)>::new())),
            text: sentence,
        })
    }
}

impl crate::Thread {
    /// The action taken on a shown component, by its call: the first
    /// message that carried one for it. A component with one is frozen.
    pub fn action_on(&self, call: &CallId) -> Option<&ComponentAction> {
        self.turns()
            .iter()
            .filter_map(|turn| turn.action.as_ref())
            .find(|action| &action.call == call)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick() -> ComponentAction {
        ComponentAction {
            component: "show_cards".into(),
            call: CallId::new("call_7"),
            action: "pick".into(),
            values: Value::object([("index", Value::from(1u64))]),
            text: "I'll take Kite 13.".into(),
        }
    }

    #[test]
    fn an_action_reads_back_from_the_message_that_carries_it() {
        let action = pick();
        let blocks = action.blocks();
        assert_eq!(blocks.len(), 2);
        assert_eq!(ComponentAction::of(&blocks), Some(action));
    }

    #[test]
    fn a_json_block_without_an_action_is_not_one() {
        let blocks = vec![Block::Json {
            value: Value::object([("call", Value::from("call_7"))]),
        }];
        assert_eq!(ComponentAction::of(&blocks), None);
        assert_eq!(ComponentAction::of(&[Block::text("Hi")]), None);
    }

    #[test]
    fn a_message_with_two_actions_carries_none() {
        let mut blocks = pick().blocks();
        blocks.extend(pick().blocks());
        assert_eq!(ComponentAction::of(&blocks), None);
    }
}
