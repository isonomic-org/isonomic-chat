// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! A worker's permission requests, answered through the harness's approval
//! path. Deny-safe: nothing here allows by default, and any answer that does
//! not name exactly one offered allow option becomes a rejection.

use agent_client_protocol::v1::schema as acp;
use async_trait::async_trait;

/// What the worker offered for one choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceKind {
    AllowOnce,
    AllowAlways,
    RejectOnce,
    RejectAlways,
    /// A kind this crate does not know; never chosen.
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub id: String,
    pub label: String,
    pub kind: ChoiceKind,
}

/// One permission request, as the approval path sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionAsk {
    pub session: String,
    pub tool_call: String,
    pub title: Option<String>,
    pub choices: Vec<Choice>,
}

/// The person's (or the policy's) answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    AllowOnce,
    AllowAlways,
    Deny,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("approval failed: {0}")]
pub struct ApprovalError(pub String);

/// The harness's approval path. An error is a denial.
#[async_trait]
pub trait Approvals: Send + Sync + 'static {
    async fn decide(&self, ask: PermissionAsk) -> Result<Decision, ApprovalError>;
}

fn choice_kind(k: acp::PermissionOptionKind) -> ChoiceKind {
    match k {
        acp::PermissionOptionKind::AllowOnce => ChoiceKind::AllowOnce,
        acp::PermissionOptionKind::AllowAlways => ChoiceKind::AllowAlways,
        acp::PermissionOptionKind::RejectOnce => ChoiceKind::RejectOnce,
        acp::PermissionOptionKind::RejectAlways => ChoiceKind::RejectAlways,
        _ => ChoiceKind::Other,
    }
}

pub(crate) fn ask(req: &acp::RequestPermissionRequest) -> PermissionAsk {
    PermissionAsk {
        session: req.session_id.0.to_string(),
        tool_call: req.tool_call.tool_call_id.0.to_string(),
        title: req.tool_call.fields.title.clone(),
        choices: req
            .options
            .iter()
            .map(|o| Choice {
                id: o.option_id.0.to_string(),
                label: o.name.clone(),
                kind: choice_kind(o.kind),
            })
            .collect(),
    }
}

/// The only option of `kind`, if exactly one was offered.
fn only(choices: &[Choice], kind: ChoiceKind) -> Option<&Choice> {
    let mut it = choices.iter().filter(|c| c.kind == kind);
    match (it.next(), it.next()) {
        (Some(c), None) => Some(c),
        _ => None,
    }
}

/// The outcome sent back to the worker. An allow goes through only when
/// exactly one offered option has the decided kind; everything else is a
/// one-time rejection when one is offered, or the cancelled outcome.
pub(crate) fn outcome(
    choices: &[Choice],
    decision: Result<Decision, ApprovalError>,
) -> acp::RequestPermissionOutcome {
    let wanted = match decision {
        Ok(Decision::AllowOnce) => Some(ChoiceKind::AllowOnce),
        Ok(Decision::AllowAlways) => Some(ChoiceKind::AllowAlways),
        Ok(Decision::Deny) | Err(_) => None,
    };
    let pick = wanted
        .and_then(|k| only(choices, k))
        .or_else(|| only(choices, ChoiceKind::RejectOnce));
    match pick {
        Some(c) => acp::RequestPermissionOutcome::Selected(acp::SelectedPermissionOutcome::new(
            c.id.clone(),
        )),
        None => acp::RequestPermissionOutcome::Cancelled,
    }
}

/// The outcome when the turn was cancelled or nobody can answer.
pub(crate) fn cancelled() -> acp::RequestPermissionOutcome {
    acp::RequestPermissionOutcome::Cancelled
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(id: &str, kind: ChoiceKind) -> Choice {
        Choice {
            id: id.into(),
            label: id.into(),
            kind,
        }
    }

    fn picked(o: acp::RequestPermissionOutcome) -> Option<String> {
        match o {
            acp::RequestPermissionOutcome::Selected(s) => Some(s.option_id.0.to_string()),
            _ => None,
        }
    }

    #[test]
    fn allow_needs_exactly_one_matching_option() {
        let all = [
            c("a1", ChoiceKind::AllowOnce),
            c("aa", ChoiceKind::AllowAlways),
            c("r1", ChoiceKind::RejectOnce),
        ];
        assert_eq!(
            picked(outcome(&all, Ok(Decision::AllowOnce))),
            Some("a1".into())
        );
        assert_eq!(
            picked(outcome(&all, Ok(Decision::AllowAlways))),
            Some("aa".into())
        );
        assert_eq!(picked(outcome(&all, Ok(Decision::Deny))), Some("r1".into()));
        let err = Err(ApprovalError("gone".into()));
        assert_eq!(picked(outcome(&all, err)), Some("r1".into()));
    }

    #[test]
    fn ambiguous_or_unmatched_answers_deny() {
        let twice = [
            c("a", ChoiceKind::AllowOnce),
            c("b", ChoiceKind::AllowOnce),
            c("r", ChoiceKind::RejectOnce),
        ];
        assert_eq!(
            picked(outcome(&twice, Ok(Decision::AllowOnce))),
            Some("r".into())
        );
        let once_only = [c("a", ChoiceKind::AllowOnce)];
        assert_eq!(picked(outcome(&once_only, Ok(Decision::AllowAlways))), None);
        // A standing rejection is never chosen for a one-time denial.
        let always_reject = [
            c("a", ChoiceKind::AllowOnce),
            c("x", ChoiceKind::RejectAlways),
        ];
        assert_eq!(picked(outcome(&always_reject, Ok(Decision::Deny))), None);
    }
}
