// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How the shell fits its window: the sidebar closes at narrow widths and
//! opens again when the window grows, unless the person toggled it in
//! between. The second pane closes when two panes no longer fit, and stays
//! closed until the person opens it.

use ui::{Pixels, Window};

use super::ChatShell;
use crate::metrics;

/// Whether the window's width leaves room for the sidebar, and for two
/// panes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Fit {
    pub(super) sidebar: bool,
    pub(super) second_pane: bool,
}

impl Fit {
    pub(super) fn for_width(width: Pixels) -> Self {
        Self {
            sidebar: width >= metrics::sidebar_breakpoint(),
            second_pane: width >= metrics::second_pane_breakpoint(),
        }
    }
}

impl ChatShell {
    /// Close the sidebar when the window gets too narrow for it, and open
    /// it again when the window grows back. A toggle in between still wins
    /// until the next crossing. Close the second pane when it stops fitting.
    pub(super) fn fit_to(&mut self, window: &Window) {
        let fit = Fit::for_width(window.viewport_size().width);
        let Some(last) = self.fit.replace(fit) else {
            // The first frame: start from what fits.
            self.sidebar_collapsed |= !fit.sidebar;
            self.second_pane &= fit.second_pane;
            return;
        };
        if last.second_pane && !fit.second_pane {
            self.second_pane = false;
        }
        if last.sidebar != fit.sidebar {
            self.sidebar_collapsed = !fit.sidebar;
        }
    }

    /// Whether the window is too narrow for the sidebar.
    pub fn is_narrow(&self) -> bool {
        self.fit.is_some_and(|fit| !fit.sidebar)
    }

    /// Whether Chat runs on a backend; without one it shows example data.
    pub(crate) fn is_live(&self) -> bool {
        self.backend.is_some()
    }
}
