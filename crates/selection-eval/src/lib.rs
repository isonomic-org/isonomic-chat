// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether a model picks the right component, measured (`docs/selection-eval.md`).
//!
//! Each prompt is played through the engine's own loop with the chat
//! preset, the catalog Chat sends and the real tool specs ([`play`]); only
//! the model is outside, behind [`Model`]. What it called is read from the
//! session's log and scored against the prompt's expectation ([`score`]),
//! never from its wording, and the scores are held to the pass marks
//! ([`report`]).

mod answers;
pub mod budget;
pub mod data;
pub mod fits;
pub mod play;
pub mod report;
pub mod score;
pub mod wire;
mod world;

use harness_log::{ModelEvent, ModelRequest};

/// What answers a request.
pub trait Model {
    /// The reply to `request` as the events the loop takes, or why there
    /// is none.
    fn reply(&mut self, request: &ModelRequest) -> Result<Vec<ModelEvent>, String>;
}

/// What the session is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Setup {
    /// The catalog text, and the widget tier behind `find_widget`.
    Full,
    /// Neither: the tools' own descriptions alone.
    Bare,
}

impl Setup {
    /// Its name on the command line and in a report.
    pub fn name(self) -> &'static str {
        match self {
            Setup::Full => "full",
            Setup::Bare => "bare",
        }
    }
}
