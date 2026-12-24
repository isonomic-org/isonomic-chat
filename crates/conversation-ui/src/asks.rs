// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Ask bindings: the card an ask tool's call shows while it waits for the
//! person. The [`AskRegistry`] maps the tool's name to an [`AskBinding`],
//! which says where its card goes, whether it can read the call's input,
//! and makes the card when the ask opens. The card turns what the person
//! does into a [`Reply`]; nothing goes back without their input.
//!
//! An ask the registry has no binding for, or whose input its binding
//! cannot read, shows the plain question card, which takes their words.

mod amount;
mod form;
mod picks;
mod review;

use conversation_model::schema::{ToolSpec, Value};
use conversation_model::{Ask, Placement, Reply};
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::rc::Rc;
use ui::{AnyElement, App, ElementId, Subscription, Window};

use crate::ConversationCopy;

/// Where the person's reply to an open ask goes.
pub type AnswerHandler = Rc<dyn Fn(Reply, &mut Window, &mut App)>;

/// What a binding is given to make an open ask's card.
pub struct AskContext {
    /// Send the person's reply. Only ever with their input.
    pub on_answer: AnswerHandler,
    /// The app's words.
    pub copy: Rc<ConversationCopy>,
}

impl AskContext {
    /// The element id of a part of this ask's card.
    pub fn part_id(ask: &Ask, part: &str) -> ElementId {
        ElementId::Name(format!("ask-{part}-{}", ask.id.as_str()).into())
    }
}

/// A function that draws an open ask's card on each render.
pub type DrawCard = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// Let the person answer again on the same card; whether it now does.
type Reopen = Box<dyn Fn(&mut App) -> bool>;

/// An open ask's card: how it draws, and what it holds on to while open.
pub struct AskCard {
    draw: DrawCard,
    reopen: Option<Reopen>,
    _keep: Vec<Subscription>,
}

impl AskCard {
    /// A card drawn by `draw` on each render.
    pub fn new(draw: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self {
        Self {
            draw: Box::new(draw),
            reopen: None,
            _keep: Vec::new(),
        }
    }

    /// Hold `subscription` for as long as the card is open.
    pub fn keep(mut self, subscription: Subscription) -> Self {
        self._keep.push(subscription);
        self
    }

    /// After an answer that was refused, keep this card, with what the
    /// person put in it, if `reopen` says it takes an answer again. Without
    /// this, or when it says no, a new card is made.
    pub fn reopens(mut self, reopen: impl Fn(&mut App) -> bool + 'static) -> Self {
        self.reopen = Some(Box::new(reopen));
        self
    }

    /// Whether the card takes an answer again, after one was refused.
    pub(crate) fn reopen(&self, cx: &mut App) -> bool {
        self.reopen.as_ref().is_some_and(|reopen| reopen(cx))
    }

    /// Draw it.
    pub fn draw(&self, window: &mut Window, cx: &mut App) -> AnyElement {
        (self.draw)(window, cx)
    }
}

/// One ask tool's card.
pub trait AskBinding {
    /// The ask tool's name, such as `ask_form`.
    fn name(&self) -> &'static str;
    /// Where its card goes. Above the composer unless it says otherwise.
    fn placement(&self) -> Placement {
        Placement::DOCK
    }
    /// Whether it can read this input. One it cannot read shows the plain
    /// question card instead.
    fn reads(&self, input: &Value) -> bool;
    /// The card for an ask that has just opened.
    fn open(&self, ask: &Ask, cx: &AskContext, window: &mut Window, app: &mut App) -> AskCard;
}

/// The ask tools a view draws, by name.
#[derive(Clone, Default)]
pub struct AskRegistry {
    bindings: HashMap<&'static str, Rc<dyn AskBinding>>,
}

impl AskRegistry {
    /// No bindings: every ask shows the plain question card.
    pub fn empty() -> Self {
        Self::default()
    }

    /// The ask tools the kit draws: a short form, quick decisions, a time
    /// slot, a period, an amount and, from the widget tier, a draft to
    /// review.
    pub fn standard() -> Self {
        Self::empty()
            .with(form::Form)
            .with(picks::Decisions)
            .with(picks::Slot)
            .with(picks::Period)
            .with(amount::Amount)
            .with(review::Review)
    }

    /// Add a binding, or replace the one with its name.
    pub fn with(mut self, binding: impl AskBinding + 'static) -> Self {
        self.bindings.insert(binding.name(), Rc::new(binding));
        self
    }

    /// The names it knows, sorted.
    pub fn names(&self) -> Vec<&'static str> {
        let mut names: Vec<_> = self.bindings.keys().copied().collect();
        names.sort_unstable();
        names
    }

    /// The binding that draws this ask, if one can read its input.
    pub fn binding(&self, ask: &Ask) -> Option<Rc<dyn AskBinding>> {
        let binding = self.bindings.get(ask.tool.as_deref()?)?;
        binding.reads(&ask.input).then(|| binding.clone())
    }

    /// Where this ask's card goes: its binding's placement, or the
    /// question card's, above the composer.
    pub fn placement(&self, ask: &Ask) -> Placement {
        self.binding(ask)
            .map_or(Placement::DOCK, |binding| binding.placement())
    }

    /// The specs of the ask tools it draws, as the engine defines them, to
    /// offer a session. A name the engine does not define is left out.
    pub fn specs(&self) -> Vec<ToolSpec> {
        use conversation_model::schema::ask::{ASK_SPECS, ask_tool_spec};
        ASK_SPECS
            .iter()
            .filter(|spec| self.bindings.contains_key(spec.name))
            .map(ask_tool_spec)
            .collect()
    }
}

/// Read an input into a binding's own type.
pub(crate) fn parse<T: DeserializeOwned>(input: &Value) -> Option<T> {
    serde_json::to_value(input)
        .ok()
        .and_then(|value| serde_json::from_value(value).ok())
}

/// Send `reply` through `cx`.
pub(crate) fn send(on_answer: &AnswerHandler, reply: Reply, window: &mut Window, cx: &mut App) {
    on_answer(reply, window, cx)
}
