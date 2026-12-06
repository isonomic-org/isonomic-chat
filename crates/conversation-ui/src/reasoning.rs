// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How a reply's reasoning shows, once the reply is written: the person's
//! choice, which the app that mounts the view hands over.

/// How a written reply's reasoning shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ReasoningDisplay {
    /// A row that says how long the model thought and opens to the
    /// reasoning when the person asks.
    #[default]
    Collapsed,
    /// The same row, open from the start.
    Expanded,
    /// No row once the words come. While the model thinks the row says
    /// only that it is thinking, never what.
    Hidden,
}

impl ReasoningDisplay {
    /// Every choice, in the order a menu offers them.
    pub const ALL: [Self; 3] = [Self::Collapsed, Self::Expanded, Self::Hidden];

    /// A stable id, for storing the choice.
    pub fn id(self) -> &'static str {
        match self {
            Self::Collapsed => "collapsed",
            Self::Expanded => "expanded",
            Self::Hidden => "hidden",
        }
    }

    /// The name of a reply's row. A row open from the start has its own,
    /// so its open state starts over when the display changes, and the
    /// change shows on replies already drawn.
    pub(crate) fn row_id(self) -> &'static str {
        match self {
            Self::Expanded => "thought-row-open",
            Self::Collapsed | Self::Hidden => "thought-row",
        }
    }

    /// The choice an id names; an id not known is the default.
    pub fn from_id(id: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|display| display.id() == id)
            .unwrap_or_default()
    }
}
