// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Keeping home's model list current, and which model the next chat runs on.

use ui::prelude::*;

use super::ChatShell;
use crate::metrics;

impl ChatShell {
    /// List the models again when home, a project, a chat or settings are drawn and the list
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
                }
                // Even an unchanged or failed listing needs another freshness timer.
                cx.notify();
            });
        }));
    }

    /// A listing ended, whole or failed: the next may start once it is old.
    pub(super) fn models_listed(&mut self, cx: &mut Context<Self>) {
        self.models_loading = false;
        self.models_listed_at = Some(cx.background_executor().now());
    }

    /// The picker ignores a click on its current value and defaults to the
    /// first row if uncontrolled. Leave hosted suggestions visibly unchosen
    /// until the person selects one, even in a single-model catalog.
    pub(crate) fn picker_selection(&self) -> Option<String> {
        let mut id = self.model_for_new_chat()?;
        if self.is_hosted(Some(&id)) && self.hosted_pick.as_ref() != Some(&id) {
            id.clear();
            while self.catalog()?.get(&id).is_some() {
                id.push('_');
            }
        }
        Some(id)
    }

    /// A missing pick may have been local. Only substitute another local
    /// model in that case, even when a hosted model is recommended. Keep
    /// the original ID if none can answer so the preset cannot take over.
    pub fn model_for_new_chat(&self) -> Option<String> {
        let Some(catalog) = &self.catalog else {
            return self.model.clone();
        };
        let picked = self.model.as_deref();
        let next = catalog.choose(picked);
        if let Some(id) = picked
            && catalog.get(id).is_none_or(|option| !option.remote)
            && next.is_none_or(|option| option.remote)
        {
            let local = catalog
                .options()
                .iter()
                .find(|option| !option.remote && option.availability.can_answer());
            return Some(local.map_or_else(|| id.to_owned(), |option| option.id.clone()));
        }
        next.map(|option| option.id.clone())
    }
}
