// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where models are served from, as a settings section: the saved
//! endpoints, a form to add or edit one (a compatible endpoint, or a
//! platform the gateway reaches natively), and a test of its connection.
//! Everything goes through an [`InferenceSource`]; keys go in and never
//! come back out.

mod form;
pub(crate) mod render;

pub(crate) use form::Form;

use conversation_host::inference::{CheckOutcome, Endpoint, EndpointDraft, EndpointKind, Platform};
use conversation_host::{HostError, InferenceSource};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use ui::prelude::*;
use ui::{EventEmitter, SharedString, Task, Window};

/// The form's name field, for [`InferenceSettings::fill`].
pub const NAME_FIELD: &str = conversation_host::inference::NAME;
/// The form's model list field, for [`InferenceSettings::fill`].
pub const MODELS_FIELD: &str = "models";

/// Every string the section shows. `{label}` and `{n}` are filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InferenceCopy {
    pub description: SharedString,
    pub empty: SharedString,
    pub add_compatible: SharedString,
    /// The button that adds a platform's endpoint; `{label}` is its name.
    pub add_platform: SharedString,
    pub compatible: SharedString,
    pub new_title: SharedString,
    pub edit_title: SharedString,
    pub name: SharedString,
    pub name_hint: SharedString,
    pub base_url: SharedString,
    pub api_key: SharedString,
    pub models: SharedString,
    pub models_hint: SharedString,
    pub secret_kept: SharedString,
    pub gateway_hint: SharedString,
    pub required: SharedString,
    pub test: SharedString,
    pub save: SharedString,
    pub cancel: SharedString,
    pub edit: SharedString,
    pub remove: SharedString,
    pub testing: SharedString,
    /// A test that answered with one model.
    pub reachable_one: SharedString,
    /// A test that answered; `{n}` is how many models it listed.
    pub reachable: SharedString,
    pub unreachable: SharedString,
    pub key_set: SharedString,
    pub no_key: SharedString,
    /// The model count on a saved endpoint holding one model.
    pub model_count_one: SharedString,
    /// The model count on a saved endpoint; `{n}` is the count.
    pub model_count: SharedString,
}

impl InferenceCopy {
    /// What a test that listed `n` models says.
    pub fn connected(&self, n: usize) -> SharedString {
        count(&self.reachable_one, &self.reachable, n)
    }

    /// The model count on a saved endpoint holding `n` models.
    pub fn models_held(&self, n: usize) -> SharedString {
        count(&self.model_count_one, &self.model_count, n)
    }
}

/// `one` for a count of one, else `many` with `{n}` filled in.
fn count(one: &SharedString, many: &str, n: usize) -> SharedString {
    if n == 1 {
        one.clone()
    } else {
        fill(many, "n", &n.to_string())
    }
}

impl Default for InferenceCopy {
    fn default() -> Self {
        Self {
            description: "Endpoints models are served from. A saved key is never shown again."
                .into(),
            empty: "No endpoints yet.".into(),
            add_compatible: "Add compatible endpoint".into(),
            add_platform: "Add {label}".into(),
            compatible: "Compatible endpoint".into(),
            new_title: "New endpoint".into(),
            edit_title: "Edit endpoint".into(),
            name: "Name".into(),
            name_hint: "How it is listed in model menus.".into(),
            base_url: "Base URL".into(),
            api_key: "API key".into(),
            models: "Models".into(),
            models_hint: "Separated by commas. Leave empty to use the list the endpoint gives."
                .into(),
            secret_kept: "Set. Type a new one to replace it.".into(),
            gateway_hint: "Calls go through the engine's gateway.".into(),
            required: "Required.".into(),
            test: "Test connection".into(),
            save: "Save".into(),
            cancel: "Cancel".into(),
            edit: "Edit".into(),
            remove: "Remove".into(),
            testing: "Testing".into(),
            reachable_one: "Connected: 1 model".into(),
            reachable: "Connected: {n} models".into(),
            unreachable: "Not connected".into(),
            key_set: "Key set".into(),
            no_key: "No key".into(),
            model_count_one: "1 model".into(),
            model_count: "{n} models".into(),
        }
    }
}

/// What the section tells its owner.
#[derive(Clone, Debug, PartialEq)]
pub enum InferenceEvent {
    /// An endpoint was saved.
    Saved(Endpoint),
    /// An endpoint was removed, by id.
    Removed(String),
}

/// Where a test is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Check {
    /// On its way.
    Testing,
    /// It answered.
    Done(CheckOutcome),
}

/// The inference settings section.
pub struct InferenceSettings {
    source: Rc<dyn InferenceSource>,
    copy: InferenceCopy,
    platforms: Vec<Platform>,
    endpoints: Vec<Endpoint>,
    loaded: bool,
    /// The last read's failure.
    error: Option<SharedString>,
    /// The last failure of a removal, or of a save whose form is gone,
    /// until a removal or save succeeds.
    notice: Option<SharedString>,
    form: Option<Form>,
    /// The number the next form opens with, so a late answer finds the
    /// form it belongs to.
    next_form: u64,
    checks: HashMap<String, Check>,
    /// Endpoints removed, by id, so a late save or read cannot bring one
    /// back. Ids are never reused, so the set only grows.
    removed: HashSet<String>,
    /// Saves answered while the read in flight was on its way: that read
    /// may predate them, so they are laid over its list.
    landed: Vec<Endpoint>,
    /// Whether a read is on its way.
    reading: bool,
    _load: Option<Task<()>>,
    /// Each request runs in its own task, so none cancels another, and
    /// leaves its map once answered. Saves are keyed by when they were
    /// asked for, removals and tests by endpoint.
    saves: HashMap<u64, Task<()>>,
    next_save: u64,
    _check: Option<Task<()>>,
    removals: HashMap<String, Task<()>>,
    tests: HashMap<String, Task<()>>,
}

impl EventEmitter<InferenceEvent> for InferenceSettings {}

impl InferenceSettings {
    /// The section, reading its endpoints and platforms from `source`.
    pub fn new(
        source: Rc<dyn InferenceSource>,
        copy: InferenceCopy,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self {
            source,
            copy,
            platforms: Vec::new(),
            endpoints: Vec::new(),
            loaded: false,
            error: None,
            notice: None,
            form: None,
            next_form: 0,
            checks: HashMap::new(),
            removed: HashSet::new(),
            landed: Vec::new(),
            reading: false,
            _load: None,
            saves: HashMap::new(),
            next_save: 0,
            _check: None,
            removals: HashMap::new(),
            tests: HashMap::new(),
        };
        this.reload(cx);
        this
    }

    /// Read the endpoints and platforms again. A save or removal answered
    /// while the read is on its way still stands once it lands.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let platforms = self.source.platforms();
        let endpoints = self.source.endpoints();
        self.landed.clear();
        self.reading = true;
        self._load = Some(cx.spawn(async move |this, cx| {
            let platforms = platforms.await;
            let endpoints = endpoints.await;
            let _ = this.update(cx, |this, cx| {
                this.loaded = true;
                this.reading = false;
                let landed = std::mem::take(&mut this.landed);
                match (platforms, endpoints) {
                    (Ok(platforms), Ok(mut endpoints)) => {
                        endpoints.retain(|e| !this.removed.contains(&e.id));
                        for endpoint in landed {
                            upsert(&mut endpoints, endpoint);
                        }
                        this.platforms = platforms;
                        this.endpoints = endpoints;
                        this.error = None;
                    }
                    (Err(error), _) | (_, Err(error)) => this.error = Some(error.message.into()),
                }
                cx.notify();
            });
        }));
    }

    /// Whether the first read finished.
    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    /// The saved endpoints.
    pub fn endpoints(&self) -> &[Endpoint] {
        &self.endpoints
    }

    /// The platforms the gateway reaches natively.
    pub fn platforms(&self) -> &[Platform] {
        &self.platforms
    }

    /// What went wrong with the last read.
    pub fn error(&self) -> Option<&SharedString> {
        self.error.as_ref()
    }

    /// What went wrong with the last removal, until one or a save succeeds.
    pub fn notice(&self) -> Option<&SharedString> {
        self.notice.as_ref()
    }

    /// The form's own error: why its last save failed.
    pub fn form_error(&self) -> Option<&SharedString> {
        self.form.as_ref().and_then(|f| f.error.as_ref())
    }

    /// How many saves, removals and saved-endpoint tests are still waiting
    /// for an answer.
    pub fn pending(&self) -> usize {
        self.saves.len() + self.removals.len() + self.tests.len()
    }

    /// Whether the add or edit form is open.
    pub fn is_editing(&self) -> bool {
        self.form.is_some()
    }

    /// The form's test, if one ran.
    pub fn form_check(&self) -> Option<&Check> {
        self.form.as_ref().and_then(|f| f.check.as_ref())
    }

    /// The field a save found missing, by id ([`NAME_FIELD`] for the name).
    pub fn missing(&self) -> Option<&str> {
        self.form.as_ref().and_then(|f| f.missing.as_deref())
    }

    /// The test of a saved endpoint, if one ran.
    pub fn check(&self, id: &str) -> Option<&Check> {
        self.checks.get(id)
    }

    /// Test a saved endpoint with what is stored for it. A second test of
    /// the same endpoint replaces the first.
    pub fn test_saved(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(endpoint) = self.endpoints.iter().find(|e| e.id == id) else {
            return;
        };
        let draft = EndpointDraft {
            id: Some(endpoint.id.clone()),
            name: endpoint.name.clone(),
            kind: Some(endpoint.kind.clone()),
            values: endpoint.values.clone(),
            secrets: BTreeMap::new(),
            models: endpoint.models.clone(),
        };
        let request = self.source.test(draft);
        let id = id.to_string();
        self.checks.insert(id.clone(), Check::Testing);
        let key = id.clone();
        let task = cx.spawn(async move |this, cx| {
            let outcome = request
                .await
                .unwrap_or_else(|error| CheckOutcome::Failed(error.message));
            let _ = this.update(cx, |this, cx| {
                this.tests.remove(&id);
                // An endpoint removed meanwhile keeps no result.
                if this.endpoints.iter().any(|e| e.id == id) {
                    this.checks.insert(id, Check::Done(outcome));
                    cx.notify();
                }
            });
        });
        self.tests.insert(key, task);
        cx.notify();
    }

    /// A save's answer. The endpoint list takes it whatever form is open,
    /// unless the endpoint was removed meanwhile; only the form it came
    /// from (`form`) closes or shows its error. Another form open on the
    /// same endpoint learns which secrets are stored now.
    fn saved(
        &mut self,
        saved: Result<Endpoint, HostError>,
        form: u64,
        check: Option<Check>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let own = self.form.as_ref().is_some_and(|f| f.generation == form);
        match saved {
            Ok(endpoint) if self.removed.contains(&endpoint.id) => {
                if own {
                    self.form = None;
                    self._check = None;
                }
            }
            Ok(endpoint) => {
                upsert(&mut self.endpoints, endpoint.clone());
                if self.reading {
                    self.landed.push(endpoint.clone());
                }
                if own {
                    self.form = None;
                    self._check = None;
                } else {
                    self.restore_kept(&endpoint, window, cx);
                }
                // A test of the settings this save replaced no longer holds.
                self.tests.remove(&endpoint.id);
                match check {
                    Some(check) => self.checks.insert(endpoint.id.clone(), check),
                    None => self.checks.remove(&endpoint.id),
                };
                self.notice = None;
                cx.emit(InferenceEvent::Saved(endpoint));
            }
            Err(error) => match self.form.as_mut().filter(|_| own) {
                Some(form) => {
                    form.error = Some(error.message.into());
                    form.saving = false;
                }
                // Its form was closed or replaced: the failure is still
                // told, as the section's notice.
                None => self.notice = Some(error.message.into()),
            },
        }
        cx.notify();
    }

    /// Close the form and keep nothing from it.
    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.form = None;
        self._check = None;
        cx.notify();
    }

    /// Forget a saved endpoint and its stored secrets. Runs beside a save,
    /// a test and the removal of another endpoint; asking again while one
    /// is on its way does nothing. A failure shows as the section's notice,
    /// not as a failed read.
    pub fn remove(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.removals.contains_key(id) {
            return;
        }
        let request = self.source.remove(id);
        let id = id.to_string();
        let key = id.clone();
        let task = cx.spawn(async move |this, cx| {
            let removed = request.await;
            let _ = this.update(cx, |this, cx| {
                this.removals.remove(&id);
                match removed {
                    Ok(()) => {
                        this.removed.insert(id.clone());
                        this.landed.retain(|e| e.id != id);
                        this.endpoints.retain(|e| e.id != id);
                        this.checks.remove(&id);
                        this.tests.remove(&id);
                        this.notice = None;
                        if this
                            .form
                            .as_ref()
                            .is_some_and(|f| f.editing.as_ref() == Some(&id))
                        {
                            // Its test goes with it.
                            this.form = None;
                            this._check = None;
                        }
                        cx.emit(InferenceEvent::Removed(id));
                    }
                    Err(error) => this.notice = Some(error.message.into()),
                }
                cx.notify();
            });
        });
        self.removals.insert(key, task);
    }

    /// A kind's name: the app's word for compatible, the gateway's for a
    /// platform.
    fn kind_label(&self, kind: &EndpointKind) -> SharedString {
        match kind {
            EndpointKind::Compatible => self.copy.compatible.clone(),
            EndpointKind::Platform(id) => self
                .platforms
                .iter()
                .find(|p| &p.id == id)
                .map(|p| SharedString::from(p.label.clone()))
                .unwrap_or_else(|| id.clone().into()),
        }
    }
}

/// Put `endpoint` in `list`, in place of the one with its id if any.
fn upsert(list: &mut Vec<Endpoint>, endpoint: Endpoint) {
    match list.iter_mut().find(|e| e.id == endpoint.id) {
        Some(slot) => *slot = endpoint,
        None => list.push(endpoint),
    }
}

/// `template` with `{key}` replaced.
pub(crate) fn fill(template: &str, key: &str, value: &str) -> SharedString {
    template.replace(&format!("{{{key}}}"), value).into()
}
