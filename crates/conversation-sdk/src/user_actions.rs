// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The person's tokens on what the host sends: the window mints one for
//! each decision, answer and action, and the engine takes none without it.

use crate::{SdkHost, cross, host_error};
use conversation_host::{ActionTarget, HostFuture, missing_user_action};
use conversation_model::ComponentAction;
use conversation_model::schema::SessionId;
use futures::FutureExt as _;
use isonomic_proto::agents::UserActionToken;

impl SdkHost {
    /// Ask for the person's token for `target` now, while their click or key
    /// press is being handled: the window refuses a token asked for later.
    /// Only the future is awaited later. `None` with no way to mint one.
    pub(crate) fn token(
        &self,
        session: &SessionId,
        target: ActionTarget,
    ) -> HostFuture<Option<UserActionToken>> {
        let minted = self.user_actions.as_ref().map(|m| m(session, &target));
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
            // Both are waited for together, so a stop asked for meanwhile
            // still goes out after the action.
            let (agents, token) = futures::join!(agents, token);
            let token = token?.ok_or_else(missing_user_action)?;
            agents?
                .send_action(&cross(&session)?, cross(&action.blocks())?, token)
                .await
                .map(|_queued| ())
                .map_err(host_error)
        }
        .boxed_local()
    }
}
