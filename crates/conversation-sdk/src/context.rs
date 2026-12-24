// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the app gives the host beside its client: the window's token for a
//! decision, and what goes with each turn.

use conversation_host::HostError;
use conversation_model::schema::{ApprovalId, SessionId};
use futures::future::LocalBoxFuture;
use isonomic_proto::agents::UserActionToken;
use std::rc::Rc;

/// The window's user-action token for the person's decision on an
/// approval in a session: what `approvals.decide` needs. The host calls it
/// at once, inside the person's input; only the future it returns is
/// awaited later.
pub type UserActions = Rc<
    dyn Fn(SessionId, ApprovalId) -> LocalBoxFuture<'static, Result<UserActionToken, HostError>>,
>;

/// What the app adds to each turn it sends, as the person set it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TurnContext {
    /// The person's local date, `YYYY-MM-DD`.
    pub date: Option<String>,
    /// The person's language, such as `en` or `en-GB`.
    pub language: Option<String>,
    /// Whether the person shares their location. Off unless they opted in.
    pub location: bool,
}

/// The context of the turn being sent, read when it is sent.
pub type TurnContextSource = Rc<dyn Fn() -> TurnContext>;
