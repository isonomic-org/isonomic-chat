// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! User-action tokens on the scripted host: answers with values and
//! actions on shown components go with a token minted for their call, as
//! the engine asks. Given a way to mint tokens, the host asks for one at
//! once and keeps what it was sent, for tests to read; it never shows a
//! token. Without one, an answer goes as before and an action is refused.

use super::{Inner, ScriptedHost};
use crate::{
    ActionTarget, HostError, HostFuture, UserActionToken, UserActions, missing_user_action,
};
use conversation_model::ComponentAction;
use conversation_model::schema::display::validate_action;
use conversation_model::schema::{CallId, DisplayOutcome, Event, SessionId, ToolKind, Value};
use futures::{FutureExt as _, future};

impl ScriptedHost {
    /// Mint user-action tokens with `mint`, for answers with values and
    /// for actions.
    pub fn with_user_actions(&self, mint: UserActions) -> &Self {
        self.inner.borrow_mut().user_actions = Some(mint);
        self
    }

    /// Whether the person can act on shown components through this host.
    /// Off unless set.
    pub fn take_actions(&self, takes: bool) {
        self.inner.borrow_mut().takes_actions = takes;
    }

    /// Every answer to an ask call, with the token it carried, in order.
    pub fn answer_tokens(&self) -> Vec<(CallId, Option<UserActionToken>)> {
        self.inner.borrow().answer_tokens.clone()
    }

    /// Every action the host took, with its token, in order.
    pub fn actions(&self) -> Vec<(ComponentAction, UserActionToken)> {
        self.inner.borrow().actions.clone()
    }

    /// Every target the view asked a token for as the person's input
    /// reached its card, in order, and how many of those inputs are over.
    pub fn held(&self) -> (Vec<ActionTarget>, usize) {
        self.inner.borrow().held.clone()
    }

    /// Ask for a token for `target`, now.
    fn mint(
        &self,
        session: &SessionId,
        target: ActionTarget,
    ) -> Option<HostFuture<UserActionToken>> {
        let mint = self.inner.borrow().user_actions.clone()?;
        Some(mint(session, &target))
    }

    /// Return an answer as its call's result: one with values with a
    /// token minted for the call, when the host mints them.
    pub(super) fn answer_with_token(
        &self,
        session: &SessionId,
        call: &CallId,
        answer: Value,
    ) -> HostFuture<()> {
        let has_values = answer.get("answered") == Some(&Value::Bool(true));
        let token = has_values
            .then(|| self.mint(session, ActionTarget::Result(call.clone())))
            .flatten();
        let Some(token) = token else {
            self.inner
                .borrow_mut()
                .answer_tokens
                .push((call.clone(), None));
            let answered = self.inner.borrow_mut().answer_call(session, call, answer);
            if answered.is_ok() {
                self.played_through(session);
            }
            return future::ready(answered).boxed_local();
        };
        let (host, session, call) = (self.clone(), session.clone(), call.clone());
        async move {
            let token = token.await?;
            let answered = {
                let mut inner = host.inner.borrow_mut();
                inner.answer_tokens.push((call.clone(), Some(token)));
                inner.answer_call(&session, &call, answer)
            };
            if answered.is_ok() {
                host.played_through(&session);
            }
            answered
        }
        .boxed_local()
    }

    /// Take an action on a shown component, as the engine does: with a
    /// token for its call, for a component shown in this session that has
    /// taken none, an action its spec lists and values its schema takes.
    pub(super) fn act_with_token(
        &self,
        session: &SessionId,
        action: ComponentAction,
    ) -> HostFuture<()> {
        if !self.inner.borrow().takes_actions {
            let refused = HostError::new("unsupported", "This host takes no actions.");
            return future::ready(Err(refused)).boxed_local();
        }
        let Some(token) = self.mint(session, ActionTarget::Action(action.call.clone())) else {
            return future::ready(Err(missing_user_action())).boxed_local();
        };
        let (host, session) = (self.clone(), session.clone());
        async move {
            let token = token.await?;
            host.inner.borrow_mut().take_action(&session, &action)?;
            let sent = crate::ConversationHost::send(&host, &session, action.blocks()).await;
            let mut inner = host.inner.borrow_mut();
            match sent {
                Ok(()) => inner.actions.push((action, token)),
                // A refused action leaves the component as it was.
                Err(_) => {
                    inner.acted.remove(&action.call);
                }
            }
            sent
        }
        .boxed_local()
    }
}

impl Inner {
    /// Check an action and freeze its component, or refuse it.
    fn take_action(&mut self, id: &SessionId, action: &ComponentAction) -> Result<(), HostError> {
        let invalid = |message: &str| HostError::new("invalid_input", message);
        if self.acted.contains(&action.call) {
            return Err(invalid("That component has taken its action."));
        }
        let log = &self.session(id)?.log;
        let input = log.iter().find_map(|event| match &event.event {
            Event::ToolCall(call)
                if call.call == action.call
                    && call.kind == ToolKind::Display
                    && call.tool == action.component =>
            {
                Some(call.input.clone())
            }
            _ => None,
        });
        let shown = log.iter().any(|event| {
            matches!(&event.event, Event::ToolResult(result)
                if result.call == action.call && result.display == Some(DisplayOutcome::Shown))
        });
        let Some(input) = input.filter(|_| shown) else {
            return Err(invalid("No such component is shown."));
        };
        validate_action(&action.component, &action.action, &action.values, &input)
            .map_err(|error| invalid(&error.to_string()))?;
        self.acted.insert(action.call.clone());
        Ok(())
    }
}
