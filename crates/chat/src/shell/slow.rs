// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The engine taking long: a first list or a change still on its way a
//! few seconds on is said, so an empty list or a lost change is not
//! what the screen seems to show (CH05.5, CH01.14).

use ui::Task;
use ui::prelude::*;

use super::ChatShell;
use crate::metrics;

/// Whether what is on its way has been for long.
#[derive(Default)]
pub(super) struct Slow {
    late: bool,
    _wait: Option<Task<()>>,
}

impl ChatShell {
    /// Something was asked of the engine: look again in a few seconds.
    pub(super) fn watch_slow(&mut self, cx: &mut Context<Self>) {
        self.slow.late = false;
        let wait = cx.background_executor().timer(metrics::slow_wait());
        self.slow._wait = Some(cx.spawn(async move |this, cx| {
            wait.await;
            let _ = this.update(cx, |this, cx| {
                this.slow.late = true;
                cx.notify();
            });
        }));
    }

    /// The first list is still on its way, for long.
    pub fn list_is_slow(&self) -> bool {
        self.slow.late && !self.loaded && self.load_error.is_none()
    }

    /// A change is still being written, for long.
    pub fn save_is_slow(&self) -> bool {
        self.slow.late && self.saving > 0
    }
}
