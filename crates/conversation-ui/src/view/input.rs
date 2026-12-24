// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The person's click or key press on a card that answers something. The
//! window gives a user-action token only while it hands the input to the
//! app, and to the first who asks; a card reports what the person did
//! through an event, which arrives just after. So the token is asked for as
//! the input reaches the card, before the card sees it, and kept until the
//! input is over. An input that answers nothing lets it go unused.

use super::ConversationView;
use conversation_host::ActionTarget;
use conversation_model::schema::ApprovalId;
use std::cell::Cell;
use std::rc::Rc;
use ui::prelude::*;
use ui::{App, InteractiveElement, KeyDownEvent};

/// Hold the token for a decision on this approval.
pub(crate) type HoldHandler = Rc<dyn Fn(&ApprovalId, &mut App)>;

/// Call `hold` as each click or key press on `card` begins to be handled.
pub(crate) fn answers_with<E: InteractiveElement>(card: E, hold: impl Fn(&mut App) + 'static) -> E {
    let hold = Rc::new(hold);
    let (down, up, key, key_up) = (hold.clone(), hold.clone(), hold.clone(), hold);
    card.capture_any_mouse_down(move |_, _, cx| down(cx))
        .capture_any_mouse_up(move |_, _, cx| up(cx))
        .capture_key_down(move |event: &KeyDownEvent, _, cx| {
            if !event.is_held {
                key(cx)
            }
        })
        // A focused button is pressed on the release of Enter or Space.
        .capture_key_up(move |_, _, cx| key_up(cx))
}

/// Keep the repeats of a key held down from `card`: one press answers
/// once, so a key still down when an answer is refused does not send it
/// again. The arrows, which scroll, repeat.
pub(crate) fn one_press<E: InteractiveElement>(card: E) -> E {
    card.capture_key_down(|event: &KeyDownEvent, _, cx| {
        let answers = matches!(event.keystroke.key.as_str(), "enter" | "escape" | "space");
        if event.is_held && answers {
            cx.stop_propagation();
        }
    })
}

/// Keep in `repeat` whether the input `card` handles now is the repeat of
/// a key held down: a text field takes Enter as an action, which
/// [`one_press`] cannot keep from it.
pub(super) fn note_repeats<E: InteractiveElement>(card: E, repeat: &Rc<Cell<bool>>) -> E {
    let (key, key_up) = (repeat.clone(), repeat.clone());
    let (up, down) = (repeat.clone(), repeat.clone());
    card.capture_key_down(move |event: &KeyDownEvent, _, _| key.set(event.is_held))
        // A focused button is pressed on the release, however long it was held.
        .capture_key_up(move |_, _, _| key_up.set(false))
        .capture_any_mouse_down(move |_, _, _| down.set(false))
        .capture_any_mouse_up(move |_, _, _| up.set(false))
}

impl ConversationView {
    /// Hold the token for `target` until the input being handled is over.
    pub(super) fn hold(&mut self, target: ActionTarget, cx: &mut Context<Self>) {
        let Some(session) = self.session() else {
            return;
        };
        self.host.hold_action(&session, target);
        let host = self.host.clone();
        // Runs once the window is done with the input and what it set off.
        cx.spawn(async move |_, _| host.release_action()).detach();
    }

    /// Hold the token for answering, skipping or moving on from the open
    /// ask. From the composer only a question's: moving on from an ask
    /// tool's card needs none.
    pub(super) fn hold_ask(&mut self, from_composer: bool, cx: &mut Context<Self>) {
        let Some(ask) = self.open_ask().filter(|_| self.may_answer()) else {
            return;
        };
        let target = match (ask.tool, ask.call) {
            (None, _) => ActionTarget::Question(ask.id),
            (Some(_), Some(call)) if !from_composer => ActionTarget::Result(call),
            _ => return,
        };
        self.hold(target, cx);
    }
}
