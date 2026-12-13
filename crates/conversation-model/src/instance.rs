// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a component's instance stands: one set of states for every ask,
//! show and gate, read from the folded log, so history draws again exactly
//! as it was. Only an open instance takes the person's input; an answered
//! one is frozen and can never be answered twice.

use crate::asks::{Ask, AskState, NoAnswer};
use crate::schema::{Basis, DisplayOutcome};
use crate::tools::{Approval, ToolUse};

/// Where an instance stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InstanceState {
    /// The call's input is still arriving. No host sends input fragments
    /// yet, so nothing is in this state today.
    Writing,
    /// The call is recorded, its result is not.
    Pending,
    /// It waits for the person.
    Open,
    /// A show is on screen; only local interaction (sort, expand).
    Shown,
    /// The person answered or decided, or policy did: frozen, the choice
    /// marked.
    Answered,
    /// The person chose not to answer: frozen, marked not answered.
    Skipped,
    /// The person wrote something else instead: frozen, marked not
    /// answered. What they wrote before it stays.
    MovedOn,
    /// No one answered in time: frozen with the cause, never shown as the
    /// person's denial.
    Expired,
    /// The run was stopped, or no clear answer came: frozen with the
    /// cause, never shown as the person's denial.
    Withdrawn,
    /// Bad input, an unknown name or a model that cannot show it: the
    /// fallback text, or the generic block.
    Fallback,
}

impl InstanceState {
    /// Whether it takes the person's input. Only an open instance does.
    pub fn takes_input(self) -> bool {
        self == InstanceState::Open
    }

    /// Whether it is settled for good: drawn read-only, never live again.
    pub fn is_frozen(self) -> bool {
        matches!(
            self,
            InstanceState::Answered
                | InstanceState::Skipped
                | InstanceState::MovedOn
                | InstanceState::Expired
                | InstanceState::Withdrawn
        )
    }
}

impl Ask {
    /// Where this ask stands, in a turn that is open or has ended. An ask
    /// still open when its turn ended was withdrawn: no answer will come.
    pub fn instance(&self, turn_open: bool) -> InstanceState {
        match &self.state {
            AskState::Open if turn_open => InstanceState::Open,
            AskState::Open => InstanceState::Withdrawn,
            AskState::Answered { .. } | AskState::Given(_) => InstanceState::Answered,
            AskState::Unanswered => match self.no_answer {
                Some(NoAnswer::Skipped) => InstanceState::Skipped,
                Some(NoAnswer::MovedOn) => InstanceState::MovedOn,
                Some(NoAnswer::Expired) => InstanceState::Expired,
                Some(NoAnswer::Withdrawn) | None => InstanceState::Withdrawn,
            },
        }
    }
}

impl ToolUse {
    /// Where a display call's widget stands. A call being retried, or with
    /// no verdict yet, is pending; one whose turn ended first was
    /// withdrawn; anything but a clear "shown" falls back.
    pub fn instance(&self, turn_open: bool) -> InstanceState {
        match (&self.outcome, self.display.as_ref()) {
            (_, Some(&DisplayOutcome::Retry)) => InstanceState::Pending,
            (None, _) if turn_open => InstanceState::Pending,
            (None, _) => InstanceState::Withdrawn,
            (Some(_), Some(&DisplayOutcome::Shown)) => InstanceState::Shown,
            (Some(_), _) => InstanceState::Fallback,
        }
    }
}

impl Approval {
    /// Where this gate stands. One still waiting when its turn ended was
    /// withdrawn; one nobody answered in time expired. Neither is drawn as
    /// the person's denial.
    pub fn instance(&self, turn_open: bool) -> InstanceState {
        match &self.decision {
            None if turn_open => InstanceState::Open,
            None => InstanceState::Withdrawn,
            Some((_, Basis::Timeout)) => InstanceState::Expired,
            Some((_, Basis::Cancelled)) => InstanceState::Withdrawn,
            Some(_) => InstanceState::Answered,
        }
    }
}
