// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The engine taking long: a first list or a change still on its way a
//! few seconds on is said, so an empty list or a lost change is not
//! what the screen seems to show (CH05.5, CH01.14).

use ui::Task;
use ui::prelude::*;

use super::ChatShell;
use crate::metrics;

/// One wait for the first list and one for a run of changes, so neither
/// hides or restarts the other.
#[derive(Default)]
pub(super) struct Slow {
    list: Watch,
    save: Watch,
}

/// Whether what is on its way has been for long.
#[derive(Default)]
struct Watch {
    late: bool,
    _wait: Option<Task<()>>,
}

impl ChatShell {
    /// The first list was asked for: look again in a few seconds. A retry
    /// keeps the first wait.
    pub(super) fn watch_list(&mut self, cx: &mut Context<Self>) {
        if !self.loaded && self.slow.list._wait.is_none() {
            self.wait_for(|slow| &mut slow.list, cx);
        }
    }

    /// A change is about to be written. Only the first of a run starts a
    /// wait: one written while others wait does not hide the note.
    pub(super) fn watch_save(&mut self, cx: &mut Context<Self>) {
        if self.saving == 0 {
            self.wait_for(|slow| &mut slow.save, cx);
        }
    }

    fn wait_for(&mut self, which: fn(&mut Slow) -> &mut Watch, cx: &mut Context<Self>) {
        let wait = cx.background_executor().timer(metrics::slow_wait());
        let task = cx.spawn(async move |this, cx| {
            wait.await;
            let _ = this.update(cx, |this, cx| {
                which(&mut this.slow).late = true;
                cx.notify();
            });
        });
        let watch = which(&mut self.slow);
        watch.late = false;
        watch._wait = Some(task);
    }

    /// The first list is still on its way, for long.
    pub fn list_is_slow(&self) -> bool {
        self.slow.list.late && !self.loaded && self.load_error.is_none()
    }

    /// A change is still being written, for long.
    pub fn save_is_slow(&self) -> bool {
        self.slow.save.late && self.saving > 0
    }
}
