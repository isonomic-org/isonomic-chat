// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The in-memory engine standing in for the window: it mints the person's
//! token for each target the kit asks one for.

use conversation_host::{ActionTarget, UserActionToken, UserActions, missing_user_action};
use futures::future::{FutureExt as _, ready};
use isonomic_proto::agents::CallTarget;
use isonomic_testkit::FakeAgents;
use std::rc::Rc;

/// Mint for `app` on `engine`.
pub fn mint(engine: FakeAgents, app: &'static str) -> UserActions {
    Rc::new(move |session, target| {
        let session = conversation_sdk::cross(session).expect("crosses");
        let call = |id, target| {
            let id = conversation_sdk::cross(id).expect("crosses");
            engine.call_action(Some(app), &session, &id, target)
        };
        let token = match target {
            ActionTarget::Approval(id) => {
                let id = conversation_sdk::cross(id).expect("crosses");
                engine.user_action(Some(app), &session, &id)
            }
            ActionTarget::Question(id) => {
                let id = conversation_sdk::cross(id).expect("crosses");
                engine.answer_action(Some(app), &session, &id)
            }
            ActionTarget::Result(id) => call(id, CallTarget::Result),
            ActionTarget::Action(id) => call(id, CallTarget::Action),
            _ => return ready(Err(missing_user_action())).boxed_local(),
        };
        ready(Ok(UserActionToken::new(token.as_str()))).boxed_local()
    })
}
