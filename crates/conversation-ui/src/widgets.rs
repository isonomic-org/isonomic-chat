// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Display widgets: components the model chooses to show, by calling a
//! display tool with JSON. The host validates and records the call; the
//! [`WidgetRegistry`] maps the tool's name to a [`WidgetBinding`], which
//! turns the input into a component's props and renders it.
//!
//! A widget never shows broken. Bad data, a fallback the host chose, or a
//! name the registry does not know show the input's `fallback_text` as
//! Markdown; with no usable text, the generic block that unknown content
//! gets. A call the model is retrying shows nothing.

mod cards;
mod chart;
mod metrics;
mod recommendation;
mod steps;
mod table;
pub(crate) use table::one_order;

use conversation_model::schema::{CallId, DisplayOutcome, Value};
use conversation_model::{ComponentAction, DISPLAY_LIMIT, ToolUse, Turn, Writing};
use serde::de::DeserializeOwned;
use std::any::Any;
use std::collections::HashMap;
use std::rc::Rc;
use ui::component::text::TextView;
use ui::component::{ActiveTheme as _, v_flex};
use ui::prelude::*;
use ui::{AnyElement, App, ElementId, SharedString, TestSupportExt as _, Window, div};

use crate::ConversationCopy;
use crate::contained::Contained as _;
use crate::spoken::Spoken as _;

/// A handler for a sort the person asks of a widget: the column, counted
/// from zero.
pub type SortHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A handler for the person's action on one shown component: the
/// action's name, its values, and the sentence that goes as their message.
pub type ActionHandler = Rc<dyn Fn(&str, Value, String, &mut Window, &mut App)>;

/// A component's props, as a binding made them.
pub struct WidgetProps(Box<dyn Any>);

impl WidgetProps {
    /// Wrap a binding's own props.
    pub fn new<T: Any>(props: T) -> Self {
        Self(Box::new(props))
    }

    /// The props as the binding's own type.
    pub fn get<T: Any>(&self) -> Option<&T> {
        self.0.downcast_ref()
    }
}

/// Why a binding could not make props from an input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BindError(pub String);

/// What a binding is given to render besides its props.
pub struct WidgetContext<'a> {
    /// A stable id for this call's component.
    pub id: ElementId,
    /// The column the person sorted by, and whether ascending.
    pub sort: Option<(usize, bool)>,
    /// Sort by another column.
    pub on_sort: Option<SortHandler>,
    /// Whether the widget was drawn before: replayed from history, it
    /// appears without its entrance motion.
    pub replayed: bool,
    /// The app's words.
    pub copy: &'a ConversationCopy,
    /// Whether its input is still arriving: drawn at its final size,
    /// taking no input.
    pub writing: bool,
    /// Send the person's action on it. `None` when it takes none: the
    /// host cannot send one, it took one already, one is on its way, or
    /// the view cannot send now.
    pub on_action: Option<ActionHandler>,
    /// The action it took, if any: drawn frozen, the choice marked.
    pub taken: Option<&'a ComponentAction>,
}

/// One display widget: its tool's name, and how its input becomes a
/// component.
pub trait WidgetBinding {
    /// The display tool's name, such as `show_table`.
    fn name(&self) -> &'static str;
    /// Validated JSON in, the component's props out. `Err` means bad data.
    fn props(&self, input: &Value) -> Result<WidgetProps, BindError>;
    /// The component for its props.
    fn render(&self, props: &WidgetProps, cx: &WidgetContext, app: &App) -> AnyElement;
    /// Props from input still arriving, as far as it reads, to draw the
    /// component writing. `None`, the default, draws nothing until the
    /// call is recorded.
    fn writing_props(&self, input: &Value) -> Option<WidgetProps> {
        let _ = input;
        None
    }
}

/// The display widgets a view knows, by tool name.
#[derive(Clone, Default)]
pub struct WidgetRegistry {
    bindings: HashMap<&'static str, Rc<dyn WidgetBinding>>,
}

impl WidgetRegistry {
    /// No widgets: every call shows its fallback text.
    pub fn empty() -> Self {
        Self::default()
    }

    /// The starter set: `show_table`, `show_steps`, `show_metrics` and
    /// `show_chart`, and from the widget tier `show_cards` and
    /// `show_recommendation`.
    pub fn standard() -> Self {
        Self::empty()
            .with(table::Table)
            .with(steps::Steps)
            .with(metrics::Metrics)
            .with(chart::Chart)
            .with(cards::Cards)
            .with(recommendation::Recommendation)
    }

    /// Add a binding, or replace the one with its name.
    pub fn with(mut self, binding: impl WidgetBinding + 'static) -> Self {
        self.bindings.insert(binding.name(), Rc::new(binding));
        self
    }

    /// The names it knows, sorted.
    pub fn names(&self) -> Vec<&'static str> {
        let mut names: Vec<_> = self.bindings.keys().copied().collect();
        names.sort_unstable();
        names
    }

    /// What a display call shows, decided without drawing.
    pub fn resolve(&self, call: &ToolUse) -> Shown {
        if call.outcome.is_none() || call.display == Some(DisplayOutcome::Retry) {
            return Shown::Nothing;
        }
        // A call over the limit leaves the reply's own words to say what
        // matters: without words of its own it draws nothing, and stays in
        // the log.
        let refused = call.error_code.as_deref() == Some(DISPLAY_LIMIT);
        let fallback = || match fallback_text(&call.input) {
            Some(text) => Shown::Fallback(text),
            None if refused => Shown::Nothing,
            None => Shown::Generic(call.tool.clone()),
        };
        // Anything but a clear "shown" falls back: the host's fallback, a
        // value from a newer revision, or no verdict at all.
        if call.display != Some(DisplayOutcome::Shown) {
            return fallback();
        }
        match self.bindings.get(call.tool.as_str()) {
            Some(binding) => match binding.props(&call.input) {
                Ok(_) => Shown::Widget(call.tool.clone()),
                Err(_) => fallback(),
            },
            None => fallback(),
        }
    }

    /// Draw a display call: its component, its fallback text or the
    /// generic block. A call still running, or being retried, draws
    /// nothing.
    pub fn render(&self, call: &ToolUse, cx: &WidgetContext, app: &App) -> Option<AnyElement> {
        let element = match self.resolve(call) {
            Shown::Nothing => return None,
            Shown::Widget(name) => {
                let binding = self.bindings.get(name.as_str())?;
                let props = binding.props(&call.input).ok()?;
                binding.render(&props, cx, app)
            }
            Shown::Fallback(text) => TextView::markdown(cx.id.clone(), text)
                .contained()
                .selectable(true)
                .into_any_element(),
            Shown::Generic(name) => {
                let words = SharedString::from(format!("{} ({name})", cx.copy.unknown));
                div()
                    .id("generic")
                    .text_sm()
                    .text_color(app.theme().muted_foreground)
                    .child(words.clone())
                    .note(words)
                    .into_any_element()
            }
        };
        Some(
            v_flex()
                .id(cx.id.clone())
                .w_full()
                .min_w_0()
                .child(element)
                .test_support()
                .into_any_element(),
        )
    }
}

impl WidgetRegistry {
    /// Draw a call the model is still writing, at its final size, from
    /// what of its input reads so far. Nothing when its binding draws
    /// nothing while writing, or no binding knows it.
    pub fn render_writing(
        &self,
        writing: &Writing,
        cx: &WidgetContext,
        app: &App,
    ) -> Option<AnyElement> {
        let binding = self.bindings.get(writing.tool.as_str())?;
        let props = binding.writing_props(&writing.input)?;
        let element = binding.render(&props, cx, app);
        Some(
            v_flex()
                .id(cx.id.clone())
                .w_full()
                .min_w_0()
                .child(element)
                .test_support()
                .into_any_element(),
        )
    }
}

/// What a display call shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    /// Nothing: still running, being retried, or over the limit with no
    /// words of its own.
    Nothing,
    /// The named widget's component.
    Widget(String),
    /// The input's fallback text, as Markdown.
    Fallback(String),
    /// The generic block, naming the widget.
    Generic(String),
}

/// The input's `fallback_text`, when it is usable text.
fn fallback_text(input: &Value) -> Option<String> {
    input
        .get("fallback_text")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

/// An incidental match inside a word or number (such as 6 in 60%) does
/// not mean the reply already gave the person the missing card's text.
fn repeats_fallback(reply: &str, text: &str) -> bool {
    reply.match_indices(text).any(|(start, matched)| {
        let end = start + matched.len();
        !inside_value(&reply[..start], &reply[start..])
            && !inside_value(&reply[..end], &reply[end..])
    })
}

/// A decimal or grouping separator between digits belongs to the number.
fn inside_value(before: &str, after: &str) -> bool {
    let mut left = before.chars().rev();
    let mut right = after.chars();
    let (Some(last), Some(first)) = (left.next(), right.next()) else {
        return false;
    };
    let continues_number = |digit: char, separator, next: Option<char>| {
        digit.is_numeric()
            && matches!(
                separator,
                '.' | ',' | '\u{066b}' | '\u{066c}' | '\u{00a0}' | '\u{202f}'
            )
            && next.is_some_and(char::is_numeric)
    };
    (last.is_alphanumeric() && first.is_alphanumeric())
        || continues_number(last, first, right.next())
        || continues_number(first, last, left.next())
}

/// Read an input into a binding's own type.
pub(crate) fn parse<T: DeserializeOwned>(input: &Value) -> Result<T, BindError> {
    serde_json::to_value(input)
        .and_then(serde_json::from_value)
        .map_err(|error| BindError(error.to_string()))
}

/// A widget's title, above it, when it has one.
pub(crate) fn titled(title: Option<&str>, body: AnyElement, app: &App) -> AnyElement {
    let Some(title) = title.map(str::trim).filter(|t| !t.is_empty()) else {
        return body;
    };
    v_flex()
        .w_full()
        .min_w_0()
        .gap_2()
        .child(
            div()
                .text_sm()
                .font_weight(ui::FontWeight::MEDIUM)
                .text_color(app.theme().foreground)
                .child(SharedString::from(title.to_owned())),
        )
        .child(body)
        .into_any_element()
}

/// The element id of a display call's component.
pub fn widget_id(call: &CallId) -> ElementId {
    ElementId::Name(format!("widget-{}", call.as_str()).into())
}

/// A handler for a sort the person asks of one call's widget.
pub(crate) type CallSortHandler = Rc<dyn Fn(CallId, usize, &mut Window, &mut App)>;

/// A handler for the person's action on a shown component.
pub(crate) type CallActionHandler = Rc<dyn Fn(ComponentAction, &mut Window, &mut App)>;

/// What a reply needs to draw its widgets: the registry, each widget's
/// sort, and where a new sort goes; the actions taken, and where a new
/// one goes.
#[derive(Clone)]
pub(crate) struct Shelf {
    pub(crate) registry: Rc<WidgetRegistry>,
    pub(crate) sorts: Rc<HashMap<CallId, (usize, bool)>>,
    pub(crate) on_sort: Option<CallSortHandler>,
    /// The action each component took, by its call.
    pub(crate) taken: Rc<HashMap<CallId, ComponentAction>>,
    /// Where a new action goes; `None` when none can be sent now.
    pub(crate) on_action: Option<CallActionHandler>,
    /// Calls whose action is on its way.
    pub(crate) acting: Rc<Vec<CallId>>,
}

impl Shelf {
    /// The widgets of the turn at `index`, in call order. Only the newest
    /// turn's widgets make their entrance.
    pub(crate) fn render(
        &self,
        turn: &Turn,
        last: bool,
        copy: &ConversationCopy,
        app: &App,
    ) -> Vec<AnyElement> {
        let uncorrected = turn.tools.iter().enumerate().filter_map(|(index, call)| {
            if turn.state.is_open()
                || !call.is_display()
                || call.display != Some(DisplayOutcome::Retry)
                || call.outcome.is_none()
            {
                return None;
            }
            let text = fallback_text(&call.input)?;
            // The tool name alone cannot identify a correction. Suppress
            // only content that a later completed card already represents.
            if repeats_fallback(&turn.reply(), &text)
                || turn.tools[index + 1..].iter().any(|next| {
                    next.tool == call.tool
                        && next.is_display()
                        && matches!(
                            next.outcome,
                            Some(conversation_model::schema::ToolOutcome::Ok)
                        )
                        && fallback_text(&next.input).as_deref() == Some(text.as_str())
                        && matches!(
                            self.registry.resolve(next),
                            Shown::Widget(_) | Shown::Fallback(_)
                        )
                })
            {
                return None;
            }
            Some(
                div()
                    .id(ElementId::Name(
                        format!("fallback-{}", call.call.as_str()).into(),
                    ))
                    .child(
                        TextView::markdown(
                            ElementId::Name(format!("alternative-{}", call.call.as_str()).into()),
                            text,
                        )
                        .contained()
                        .selectable(true),
                    )
                    .test_support()
                    .into_any_element(),
            )
        });
        turn.widgets()
            .filter_map(|call| {
                let on_sort = self.on_sort.clone().map(|on_sort| {
                    let id = call.call.clone();
                    Rc::new(move |column, window: &mut Window, app: &mut App| {
                        on_sort(id.clone(), column, window, app)
                    }) as SortHandler
                });
                let taken = self.taken.get(&call.call);
                let cx = WidgetContext {
                    id: widget_id(&call.call),
                    sort: self.sorts.get(&call.call).copied(),
                    on_sort,
                    replayed: !last,
                    copy,
                    writing: false,
                    on_action: self.action_for(call, taken.is_some()),
                    taken,
                };
                self.registry.render(call, &cx, app)
            })
            .chain(uncorrected)
            .chain(turn.writing().filter_map(|writing| {
                let cx = WidgetContext {
                    id: widget_id(&writing.call),
                    sort: None,
                    on_sort: None,
                    replayed: false,
                    copy,
                    writing: true,
                    on_action: None,
                    taken: None,
                };
                self.registry.render_writing(writing, &cx, app)
            }))
            .collect()
    }

    /// Where the person's action on a shown call goes: only for a call
    /// shown as its component, that took no action and has none on its
    /// way.
    fn action_for(&self, call: &ToolUse, taken: bool) -> Option<ActionHandler> {
        let on_action = self.on_action.clone()?;
        let shown = call.display == Some(DisplayOutcome::Shown);
        if !shown || taken || self.acting.contains(&call.call) {
            return None;
        }
        let (id, component) = (call.call.clone(), call.tool.clone());
        Some(Rc::new(
            move |action: &str, values, text, window: &mut Window, cx: &mut App| {
                let action = ComponentAction {
                    component: component.clone(),
                    call: id.clone(),
                    action: action.to_owned(),
                    values,
                    text,
                };
                on_action(action, window, cx)
            },
        ))
    }
}

/// The sort after the person clicks `column`: the same column flips, a new
/// one sorts ascending.
pub(crate) fn next_sort(current: Option<(usize, bool)>, column: usize) -> (usize, bool) {
    match current {
        Some((at, ascending)) if at == column => (column, !ascending),
        _ => (column, true),
    }
}
