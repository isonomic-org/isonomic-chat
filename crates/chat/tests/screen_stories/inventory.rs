// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What must have a story, and the faults already on file. Both files are
//! lists of one-line entries, so each line is read by itself.

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::play::Played;

/// A screen in one state.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub id: String,
    /// The page of `docs/design/v0.2/screens` it is drawn on.
    pub design: String,
    /// Why it has no story here.
    pub not_here: Option<String>,
}

/// A fault on file. The screens it names have to go on failing with it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Known {
    pub why: String,
    /// `repository#number`.
    pub issue: String,
    check: String,
    /// Words of the check's message, any of them.
    says: Vec<String>,
    /// How the ids of the screens it shows on start; all when empty.
    #[serde(default)]
    screens: Vec<String>,
    /// The rows it shows at; all when empty.
    #[serde(default)]
    rows: Vec<String>,
}

impl Known {
    pub fn covers(&self, played: &Played, check: &str, says: &str) -> bool {
        self.check == check
            && self.says.iter().any(|part| says.contains(part))
            && (self.rows.is_empty() || self.rows.iter().any(|row| row == played.row))
            && (self.screens.is_empty() || self.screens.iter().any(|id| played.id.starts_with(id)))
    }

    /// Whether it should show in a run of `rows`.
    pub fn plays_at(&self, rows: &[&str]) -> bool {
        self.rows.is_empty() || self.rows.iter().any(|row| rows.contains(&row.as_str()))
    }
}

fn entries<T: DeserializeOwned>(name: &str) -> Vec<T> {
    let path = format!("{}/../../qa/inventory/{name}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let lines = text.lines().enumerate();
    lines
        .filter_map(|(n, line)| Some((n, line.strip_prefix("- ")?)))
        .map(|(n, line)| {
            serde_json::from_str(line).unwrap_or_else(|e| panic!("{name}:{}: {e}", n + 1))
        })
        .collect()
}

pub fn items() -> Vec<Item> {
    entries("chat.yaml")
}

pub fn known() -> Vec<Known> {
    entries("chat-known.yaml")
}
