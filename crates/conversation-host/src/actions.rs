// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! User-action tokens: proof that the person, not the model or the app on
//! its own, decided an approval, answered or skipped a question, gave an
//! ask's answer or acted on a shown component. The window mints one while
//! the person's click or key press is being handled, for one target; the
//! host sends it with what they did, and the engine refuses a decision, a
//! question's answer or skip, an ask's answer with values, or an action
//! that carries none.
//!
//! A token is a secret for as long as it lives: its `Debug` never prints
//! it, and no log record holds it.

use crate::{HostError, HostFuture};
use conversation_model::schema::{ApprovalId, CallId, QuestionId, SessionId};
use std::fmt;
use std::rc::Rc;

/// A user-action token, as the window minted it.
#[derive(Clone, Eq)]
pub struct UserActionToken(String);

impl UserActionToken {
    /// Wrap a token the window minted.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// The token as sent. Never log it.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl PartialEq for UserActionToken {
    fn eq(&self, other: &Self) -> bool {
        let (a, b) = (self.0.as_bytes(), other.0.as_bytes());
        // Compared without an early exit, so a comparison does not tell
        // how much of a token matched.
        a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
    }
}

impl fmt::Debug for UserActionToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("UserActionToken(..)")
    }
}

/// What a token is minted for. A token for one target never acts on
/// another.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ActionTarget {
    /// The person's decision on an approval.
    Approval(ApprovalId),
    /// The person's answer to an open question, or their skipping it.
    Question(QuestionId),
    /// The person's answer to an ask call, sent as the call's result.
    Result(CallId),
    /// The person's action on the component a display call showed.
    Action(CallId),
}

impl ActionTarget {
    /// Its kind, for a log record.
    pub fn kind(&self) -> &'static str {
        match self {
            ActionTarget::Approval(_) => "approval",
            ActionTarget::Question(_) => "question",
            ActionTarget::Result(_) => "result",
            ActionTarget::Action(_) => "action",
        }
    }
}

/// Mint a token for one target in a session. The host calls it at once,
/// inside the person's input, since the window refuses a token asked for
/// later; only the future it returns is awaited.
pub type UserActions = Rc<dyn Fn(&SessionId, &ActionTarget) -> HostFuture<UserActionToken>>;

/// The refusal for an answer or action that needs a token and has none.
pub fn missing_user_action() -> HostError {
    HostError::new(
        "missing_user_action",
        "Only the person can do this. Try again from this window.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_never_prints() {
        let token = UserActionToken::new("secret-123");
        assert_eq!(format!("{token:?}"), "UserActionToken(..)");
        assert!(!format!("{:?}", Some(token)).contains("secret"));
    }

    #[test]
    fn tokens_compare_by_their_whole_value() {
        assert_eq!(UserActionToken::new("abc"), UserActionToken::new("abc"));
        assert_ne!(UserActionToken::new("abc"), UserActionToken::new("abd"));
        assert_ne!(UserActionToken::new("abc"), UserActionToken::new("abcd"));
    }
}
