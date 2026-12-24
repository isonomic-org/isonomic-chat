// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the app gives the host to go with each turn.

use std::rc::Rc;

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
