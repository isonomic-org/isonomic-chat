// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keeping home's model list current, and which model the next chat runs on.

use ui::prelude::*;

use super::ChatShell;
use crate::metrics;

impl ChatShell {
    /// List the models again when home or the settings are drawn and the list
    /// is no longer fresh, so a provider the person connected (or removed) in
    /// the window shows without a restart. The SDK has no models watch. A list
    /// still fresh is looked at again when it no longer is. The list on screen
    /// stays until the new one is here, and stays if that fails.
    pub(super) fn refresh_models(&mut self, cx: &mut Context<Self>) {
        // The first list, and one asked for again after a failure, are
        // `load_models`'s; one on its way is never dropped for another.
        if self.models_loading || self.models_failed {
            return;
        }
        let (Some(backend), Some(listed_at)) = (self.backend.clone(), self.models_listed_at) else {
            return;
        };
        let age = cx
            .background_executor()
            .now()
            .saturating_duration_since(listed_at);
        if let Some(left) = metrics::models_stale()
            .checked_sub(age)
            .filter(|d| !d.is_zero())
        {
            if self._models_due.is_none() {
                self._models_due = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(left).await;
                    let _ = this.update(cx, |this, cx| {
                        this._models_due = None;
                        cx.notify();
                    });
                }));
            }
            return;
        }
        self.models_loading = true;
        let request = backend.host.models();
        self._models = Some(cx.spawn(async move |this, cx| {
            let listed = request.await;
            let _ = this.update(cx, |this, cx| {
                this.models_listed(cx);
                if let Ok(listed) = listed
                    && this.catalog.as_ref() != Some(&listed)
                {
                    this.catalog = Some(listed);
                    this.watch_models(cx);
                    cx.notify();
                }
            });
        }));
    }

    /// A listing ended, whole or failed: the next may start once it is old.
    pub(super) fn models_listed(&mut self, cx: &mut Context<Self>) {
        self.models_loading = false;
        self.models_listed_at = Some(cx.background_executor().now());
    }

    /// The model home shows and the next chat runs on: the picked one while
    /// it is listed, else the one the catalog would choose. A pick whose
    /// provider was removed no longer stands. Before the first list, the
    /// pick as it is.
    pub fn model_for_new_chat(&self) -> Option<String> {
        let Some(catalog) = self.catalog.as_ref().filter(|c| !c.options().is_empty()) else {
            return self.model.clone();
        };
        self.model
            .as_deref()
            .and_then(|id| catalog.get(id))
            .or_else(|| catalog.choose(None))
            .map(|option| option.id.clone())
    }
}
