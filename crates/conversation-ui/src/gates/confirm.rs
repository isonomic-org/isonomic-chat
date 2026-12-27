// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The two stricter gates. A call that cannot be undone, which the host
//! asks the person to confirm by typing, gets Isonomic UI's typed confirm
//! dialog: the allow stays off until the word is typed, and Cancel or
//! Escape denies. One decision over several calls gets one approval card
//! that lists every call it covers. Read-only, or while the answer is on
//! its way, both show the approval card without its buttons.

use super::{GateBinding, GateContext, GateShape};
use conversation_model::{Approval, ToolUse, summary_lines};
use ui::prelude::*;
use ui::{AnyElement, App, SharedString};

use crate::ConversationCopy;

/// The typed confirm dialog, for a call that cannot be undone.
pub struct TypedGate;

impl GateBinding for TypedGate {
    fn shape(&self) -> GateShape {
        GateShape::Typed
    }

    fn render(
        &self,
        call: Option<&ToolUse>,
        approval: &Approval,
        cx: &GateContext,
        _: &App,
    ) -> AnyElement {
        match cx.typed.filter(|_| cx.on_decide.is_some() && !cx.busy) {
            Some(dialog) => dialog.clone().into_any_element(),
            // Nothing here allows: the card shows without its buttons.
            None => read_only(call, approval, cx),
        }
    }
}

/// One approval card for a batch: the host's words, and one line for each
/// call it covers.
pub struct BatchGate;

impl GateBinding for BatchGate {
    fn shape(&self) -> GateShape {
        GateShape::Batch
    }

    fn render(
        &self,
        call: Option<&ToolUse>,
        approval: &Approval,
        cx: &GateContext,
        _: &App,
    ) -> AnyElement {
        let name = call.map_or_else(|| approval.summary.clone(), plain_name);
        crate::tools::batch_card(approval, &name, &cx.batch, cx.copy, cx.on_decide, cx.busy)
            .into_any_element()
    }
}

/// A call's name inside a sentence.
fn plain_name(call: &ToolUse) -> String {
    crate::plain::phrase(&crate::tools::call_name(call))
}

/// A gate's card with no way to answer it.
fn read_only(call: Option<&ToolUse>, approval: &Approval, cx: &GateContext) -> AnyElement {
    match call {
        Some(call) if !approval.is_batch() => {
            crate::tools::card(call, approval, cx.copy, None, cx.busy).into_any_element()
        }
        Some(call) => {
            let name = plain_name(call);
            crate::tools::batch_card(approval, &name, &cx.batch, cx.copy, None, cx.busy)
                .into_any_element()
        }
        None => crate::tools::lone_card(approval, cx.copy, None, cx.busy).into_any_element(),
    }
}

/// What the typed confirm dialog says: its title, the word to type, and
/// what will happen, one line each: the host's words, then each call it
/// covers, then what the host previews.
pub(crate) struct TypedText {
    pub(crate) title: SharedString,
    pub(crate) word: SharedString,
    pub(crate) consequences: Vec<SharedString>,
}

impl TypedText {
    /// The dialog's words for a gate and the calls it covers.
    pub(crate) fn of(approval: &Approval, calls: &[&ToolUse], copy: &ConversationCopy) -> Self {
        let name = calls
            .first()
            .map(|call| crate::tools::call_name(call))
            .unwrap_or_else(|| copy.typed_word.to_string());
        // The call's name is the word to type, when it is one word.
        let word = match name.trim() {
            one if !one.is_empty() && !one.contains(char::is_whitespace) => one.to_owned(),
            _ => copy.typed_word.to_string(),
        };
        let mut consequences = vec![SharedString::from(crate::metrics::clip(&approval.summary))];
        if calls.len() > 1 {
            for (n, call) in calls.iter().enumerate() {
                consequences.push(line(&copy.batch_call(n + 1), call));
            }
        }
        for item in &approval.preview {
            let text = format!("{}: {}", item.label, item.value);
            consequences.push(crate::metrics::clip(&text).into());
        }
        Self {
            title: copy.typed_title(&crate::plain::phrase(&name)),
            word: word.into(),
            consequences,
        }
    }
}

/// One call as a line: its label, then its arguments.
fn line(label: &str, call: &ToolUse) -> SharedString {
    crate::metrics::clip(&format!("{label} · {}", arguments(call))).into()
}

/// A call's arguments on one line, short: `field: value, …`.
pub(crate) fn arguments(call: &ToolUse) -> String {
    let arguments = summary_lines(&call.target().arguments)
        .into_iter()
        .map(|(field, value)| match field.is_empty() {
            true => value,
            false => format!("{}: {value}", crate::plain::label(&field)),
        })
        .collect::<Vec<_>>()
        .join(", ");
    crate::metrics::clip(&arguments)
}
