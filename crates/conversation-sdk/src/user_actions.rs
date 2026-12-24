// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The person's tokens on what the host sends: the window mints one for
//! each decision, answer and action, and the engine takes none without it.

use crate::{SdkHost, cross, host_error};
use conversation_host::{ActionTarget, HostFuture, UserActions, missing_user_action};
use conversation_model::ComponentAction;
use conversation_model::schema::SessionId;
use futures::FutureExt as _;
use isonomic_proto::agents::UserActionToken;
use std::cell::RefCell;
use std::rc::Rc;

/// One ask of the window, and what it was for.
type Held = (
    SessionId,
    ActionTarget,
    HostFuture<conversation_host::UserActionToken>,
);

/// The way to the window's tokens, and the one asked for as the person's
/// input reached a card, until that input is over.
#[derive(Clone)]
pub(crate) struct Tokens {
    mint: UserActions,
    held: Rc<RefCell<Option<Held>>>,
}

impl Tokens {
    pub(crate) fn new(mint: UserActions) -> Self {
        Self {
            mint,
            held: Rc::default(),
        }
    }

    /// Ask now, and keep the answer for the same target. One input gives
    /// one token, so a later ask in it must find this one.
    pub(crate) fn hold(&self, session: &SessionId, target: ActionTarget) {
        let asked = (self.mint)(session, &target);
        *self.held.borrow_mut() = Some((session.clone(), target, asked));
    }

    pub(crate) fn release(&self) {
        self.held.borrow_mut().take();
    }

    /// The one kept for `target`, or a new ask.
    fn ask(
        &self,
        session: &SessionId,
        target: &ActionTarget,
    ) -> HostFuture<conversation_host::UserActionToken> {
        let kept = self
            .held
            .borrow_mut()
            .take_if(|(s, t, _)| s == session && t == target);
        kept.map_or_else(|| (self.mint)(session, target), |(_, _, asked)| asked)
    }
}

impl SdkHost {
    /// Ask for the person's token for `target` now, while their click or key
    /// press is being handled: the window refuses a token asked for later.
    /// Only the future is awaited later. `None` with no way to mint one.
    pub(crate) fn token(
        &self,
        session: &SessionId,
        target: ActionTarget,
    ) -> HostFuture<Option<UserActionToken>> {
        let minted = self.user_actions.as_ref().map(|t| t.ask(session, &target));
        async move {
            Ok(match minted {
                Some(token) => Some(UserActionToken::new(token.await?.as_str())),
                None => None,
            })
        }
        .boxed_local()
    }

    /// Send the person's action on a shown component, with their token.
    pub(crate) fn send_action(
        &self,
        session: &SessionId,
        action: ComponentAction,
    ) -> HostFuture<()> {
        let token = self.token(session, ActionTarget::Action(action.call.clone()));
        let (agents, session) = (self.agents.before_stop(session), session.clone());
        async move {
            // The token first: a stop asked for meanwhile waits for
            // `agents`, and so still goes out after the action.
            let token = token.await?.ok_or_else(missing_user_action)?;
            agents
                .await?
                .send_action(&cross(&session)?, cross(&action.blocks())?, token)
                .await
                .map(|_queued| ())
                .map_err(host_error)
        }
        .boxed_local()
    }
}
