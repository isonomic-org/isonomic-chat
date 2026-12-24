// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The person's actions on shown components, and the typed confirm
//! dialogs of the gates that ask for them.
//!
//! An action goes to the session as the person's message, through the
//! host, which sends it with a user-action token for its call; the
//! component takes it once, and is frozen from then on. A gate the host
//! asks to be typed gets its dialog while it waits: Confirm, once the
//! word is typed, allows; Cancel or Escape denies.
//!
//! Each path writes a structured log record (`conversation_ui::actions`,
//! `conversation_ui::gates`), never with a token or the person's words.

use super::input::note_repeats;
use super::{ConversationView, HoldHandler, answers_with};
use crate::gates::TypedText;
use conversation_host::ActionTarget;
use conversation_model::schema::{ApprovalId, CallId, Decision};
use conversation_model::{Approval, ComponentAction};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use ui::extra::typed_confirm_dialog::{ConfirmEvent, TypedConfirmDialog};
use ui::prelude::*;
use ui::{AnyElement, App, Entity, Subscription, Window, div};

/// The typed confirm dialogs of the gates waiting, by the gate.
#[derive(Default)]
pub(crate) struct TypedDialogs {
    dialogs: HashMap<ApprovalId, Entity<TypedConfirmDialog>>,
    hold: Option<HoldHandler>,
    /// Whether the input being handled is the repeat of a key held down.
    repeat: Rc<Cell<bool>>,
}

impl TypedDialogs {
    pub(crate) fn get(&self, id: &ApprovalId) -> Option<&Entity<TypedConfirmDialog>> {
        self.dialogs.get(id)
    }

    /// `card`, which holds the gate's dialog if it has one, asking for the
    /// person's token as their input reaches it.
    pub(crate) fn wrap(&self, id: &ApprovalId, card: AnyElement) -> AnyElement {
        match &self.hold {
            Some(hold) if self.dialogs.contains_key(id) => {
                let (hold, id) = (hold.clone(), id.clone());
                note_repeats(answers_with(div(), move |cx| hold(&id, cx)), &self.repeat)
                    .child(card)
                    .into_any_element()
            }
            _ => card,
        }
    }
}

/// What the view keeps for actions and typed gates.
#[derive(Default)]
pub(super) struct Agentic {
    /// Calls whose action is on its way.
    acting: Rc<Vec<CallId>>,
    /// The dialogs, and what they report to.
    typed: Rc<TypedDialogs>,
    _typed_events: Vec<Subscription>,
    /// The gate the dock points to.
    pub(super) spot: Option<super::pointer::GateSpot>,
}

impl ConversationView {
    /// Send the person's action on a shown component. Nothing goes for a
    /// component that took one already or has one on its way, nor when
    /// the view cannot send now; a refused action leaves the component
    /// as it was, takes back the message shown for it, and the error is
    /// reported.
    pub fn act(&mut self, action: ComponentAction, cx: &mut Context<Self>) {
        let Some(session) = self.session().filter(|_| self.may_act()) else {
            return;
        };
        let taken = self.thread.borrow().action_on(&action.call).is_some();
        if taken || self.agentic.acting.contains(&action.call) {
            return;
        }
        log::info!(
            target: "conversation_ui::actions",
            call = action.call.as_str(),
            component = action.component.as_str(),
            action = action.action.as_str();
            "the person acted on a shown component"
        );
        let call = action.call.clone();
        Rc::make_mut(&mut self.agentic.acting).push(call.clone());
        self.thread.borrow_mut().begin_send(action.text.clone());
        self.reply_runs(true);
        self.rows_changed(cx);
        let loads = self.loads;
        let request = self.desk.first(&session, self.host.act(&session, action));
        self.spawn_request(cx, async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |this, cx| {
                Rc::make_mut(&mut this.agentic.acting).retain(|c| c != &call);
                if let Err(error) = result {
                    log::warn!(
                        target: "conversation_ui::actions",
                        call = call.as_str(),
                        code = error.code.as_str();
                        "an action was refused"
                    );
                    // The action's message goes with it: retried, it would
                    // go as plain words, without the action's token. Only
                    // in the thread it was shown in.
                    if this.loads == loads {
                        this.thread.borrow_mut().drop_send();
                    }
                    this.refused_during(loads, error, cx);
                }
                this.rows_changed(cx);
            });
        });
    }

    /// Whether the person can act on shown components now: the host can
    /// send an action, the view is not read-only, and a message could go.
    pub fn may_act(&self) -> bool {
        self.host.takes_actions() && !self.is_read_only() && self.input_state().can_send()
    }

    /// Calls whose action is on its way.
    pub(super) fn acting(&self) -> Rc<Vec<CallId>> {
        self.agentic.acting.clone()
    }

    /// The action each shown component took, by its call.
    pub(super) fn taken(&self) -> Rc<HashMap<CallId, ComponentAction>> {
        let thread = self.thread.borrow();
        let taken = thread
            .turns()
            .iter()
            .filter_map(|turn| turn.action.clone())
            .rev()
            .map(|action| (action.call.clone(), action))
            .collect();
        Rc::new(taken)
    }

    /// The typed confirm dialogs of the gates waiting now.
    pub(super) fn typed_dialogs(&self) -> Rc<TypedDialogs> {
        self.agentic.typed.clone()
    }

    /// Make a dialog for each typed gate the last turn waits on, and let
    /// go of those no longer waiting. Read-only, none is made.
    pub(super) fn sync_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let waiting: Vec<(Approval, TypedText)> = {
            let thread = self.thread.borrow();
            let turn = thread.turns().last().filter(|t| t.state.is_open());
            turn.map(|turn| {
                turn.approvals
                    .iter()
                    .filter(|a| a.is_pending() && a.typed() && !self.read_only)
                    .map(|a| {
                        let calls = crate::tools::covered(turn, a);
                        (a.clone(), TypedText::of(a, &calls, &self.copy))
                    })
                    .collect()
            })
            .unwrap_or_default()
        };
        if waiting.is_empty() {
            return self.drop_typed(cx);
        }
        let ids: Vec<&ApprovalId> = waiting.iter().map(|(a, _)| &a.id).collect();
        let same = ids.len() == self.agentic.typed.dialogs.len()
            && ids
                .iter()
                .all(|id| self.agentic.typed.dialogs.contains_key(*id));
        if same {
            return;
        }
        let mut typed = HashMap::new();
        let mut events = Vec::new();
        for (approval, text) in waiting {
            let dialog = match self.agentic.typed.get(&approval.id) {
                Some(dialog) => dialog.clone(),
                None => {
                    log::info!(
                        target: "conversation_ui::gates",
                        approval = approval.id.as_str(),
                        calls = approval.calls.len().max(1);
                        "a gate asks the person to type the confirmation"
                    );
                    self.typed_dialog(&text, window, cx)
                }
            };
            let id = approval.id.clone();
            events.push(cx.subscribe(&dialog, move |this, _, event, cx| {
                // Enter still down since an answer was refused.
                if this.agentic.typed.repeat.get() {
                    return;
                }
                // Only Confirm, once the word matches, allows.
                let decision = match event {
                    ConfirmEvent::Confirm => Decision::Allow,
                    _ => Decision::Deny,
                };
                log::info!(
                    target: "conversation_ui::gates",
                    approval = id.as_str(),
                    allowed = decision == Decision::Allow;
                    "a typed gate was answered"
                );
                this.decide(id.clone(), decision, cx);
            }));
            typed.insert(approval.id, dialog);
        }
        let view = cx.weak_entity();
        self.agentic.typed = Rc::new(TypedDialogs {
            repeat: Rc::default(),
            dialogs: typed,
            hold: Some(Rc::new(move |id: &ApprovalId, cx: &mut App| {
                let target = ActionTarget::Approval(id.clone());
                let _ = view.update(cx, |view, cx| view.hold(target, cx));
            })),
        });
        self.agentic._typed_events = events;
        self.rows_changed(cx);
    }

    fn typed_dialog(
        &self,
        text: &TypedText,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<TypedConfirmDialog> {
        let allow = self.copy.allow.clone();
        cx.new(|cx| {
            let mut dialog =
                TypedConfirmDialog::new(text.title.clone(), text.word.clone(), allow, window, cx);
            dialog.set_consequences(text.consequences.clone(), cx);
            dialog
        })
    }

    fn drop_typed(&mut self, cx: &mut Context<Self>) {
        if !self.agentic.typed.dialogs.is_empty() {
            self.agentic.typed = Rc::default();
            self.agentic._typed_events.clear();
            self.rows_changed(cx);
        }
    }
}
