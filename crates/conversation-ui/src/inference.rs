// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where models are served from, as a settings section: the saved
//! endpoints, a form to add or edit one (a compatible endpoint, or a
//! platform the gateway reaches natively), and a test of its connection.
//! Everything goes through an [`InferenceSource`]; keys go in and never
//! come back out.

pub(crate) mod render;

use conversation_host::inference::{
    self, ApiKey, CheckOutcome, CredentialField, Endpoint, EndpointDraft, EndpointKind, Platform,
};
use conversation_host::{HostError, InferenceSource};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use ui::component::input::{InputEvent, InputState};
use ui::prelude::*;
use ui::{App, Entity, EventEmitter, SharedString, Subscription, Task, Window};

/// The form's name field, for [`InferenceSettings::fill`].
pub const NAME_FIELD: &str = "name";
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
    /// A test that answered; `{n}` is how many models it listed.
    pub reachable: SharedString,
    pub unreachable: SharedString,
    pub key_set: SharedString,
    pub no_key: SharedString,
    /// The model count on a saved endpoint; `{n}` is the count.
    pub model_count: SharedString,
}

impl Default for InferenceCopy {
    fn default() -> Self {
        Self {
            description: "Endpoints models are served from. Keys are kept in the secret store and never shown again.".into(),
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
            models_hint: "Separated by commas. Leave empty to use the list the endpoint gives.".into(),
            secret_kept: "Stored. Type a new one to replace it.".into(),
            gateway_hint: "Calls go through the engine's gateway.".into(),
            required: "Required.".into(),
            test: "Test connection".into(),
            save: "Save".into(),
            cancel: "Cancel".into(),
            edit: "Edit".into(),
            remove: "Remove".into(),
            testing: "Testing".into(),
            reachable: "Connected: {n} models".into(),
            unreachable: "Not connected".into(),
            key_set: "Key stored".into(),
            no_key: "No key".into(),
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

/// One field of the form and its input.
struct FormField {
    field: CredentialField,
    input: Entity<InputState>,
}

/// The add or edit form.
struct Form {
    editing: Option<String>,
    kind: EndpointKind,
    name: Entity<InputState>,
    fields: Vec<FormField>,
    models: Entity<InputState>,
    stored: Vec<String>,
    /// The field a save found missing.
    missing: Option<String>,
    error: Option<SharedString>,
    check: Option<Check>,
    _events: Vec<Subscription>,
}

/// The inference settings section.
pub struct InferenceSettings {
    source: Rc<dyn InferenceSource>,
    copy: InferenceCopy,
    platforms: Vec<Platform>,
    endpoints: Vec<Endpoint>,
    loaded: bool,
    error: Option<SharedString>,
    form: Option<Form>,
    checks: HashMap<String, Check>,
    _load: Option<Task<()>>,
    _request: Option<Task<()>>,
    _tests: HashMap<String, Task<()>>,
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
            form: None,
            checks: HashMap::new(),
            _load: None,
            _request: None,
            _tests: HashMap::new(),
        };
        this.reload(cx);
        this
    }

    /// Read the endpoints and platforms again.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let platforms = self.source.platforms();
        let endpoints = self.source.endpoints();
        self._load = Some(cx.spawn(async move |this, cx| {
            let platforms = platforms.await;
            let endpoints = endpoints.await;
            let _ = this.update(cx, |this, cx| {
                this.loaded = true;
                match (platforms, endpoints) {
                    (Ok(platforms), Ok(endpoints)) => {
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

    /// Open the form for a new endpoint of `kind`.
    pub fn add(&mut self, kind: EndpointKind, window: &mut Window, cx: &mut Context<Self>) {
        self.open_form(None, kind, window, cx);
    }

    /// Open the form on a saved endpoint.
    pub fn edit(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(endpoint) = self.endpoints.iter().find(|e| e.id == id).cloned() else {
            return;
        };
        self.open_form(Some(endpoint.clone()), endpoint.kind.clone(), window, cx);
    }

    fn open_form(
        &mut self,
        endpoint: Option<Endpoint>,
        kind: EndpointKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let saved = |id: &str| {
            endpoint
                .as_ref()
                .and_then(|e| e.values.get(id).cloned())
                .unwrap_or_default()
        };
        let name = endpoint
            .as_ref()
            .map(|e| e.name.clone())
            .unwrap_or_default();
        let name = cx.new(|cx| InputState::new(window, cx).default_value(name));
        let stored = endpoint
            .as_ref()
            .map(|e| e.secrets_set.clone())
            .unwrap_or_default();
        let fields: Vec<FormField> = inference::fields_for(&kind, &self.platforms)
            .into_iter()
            .map(|field| {
                let field = self.worded(field);
                let value = saved(&field.id);
                let secret = field.secret;
                let kept = secret && stored.contains(&field.id);
                let placeholder = if kept {
                    self.copy.secret_kept.clone()
                } else {
                    SharedString::default()
                };
                let input = cx.new(|cx| {
                    InputState::new(window, cx)
                        .masked(secret)
                        .placeholder(placeholder)
                        .default_value(value)
                });
                FormField { field, input }
            })
            .collect();
        let models = endpoint
            .as_ref()
            .map(|e| e.models.join(", "))
            .unwrap_or_default();
        let models = cx.new(|cx| InputState::new(window, cx).default_value(models));
        let mut events = Vec::new();
        for input in fields.iter().map(|f| &f.input).chain([&name, &models]) {
            events.push(
                cx.subscribe_in(input, window, |this, _, event, window, cx| {
                    if let InputEvent::PressEnter { .. } = event {
                        this.save(window, cx);
                    }
                }),
            );
        }
        name.update(cx, |name, cx| name.focus(window, cx));
        self.form = Some(Form {
            editing: endpoint.map(|e| e.id),
            kind,
            name,
            fields,
            models,
            stored,
            missing: None,
            error: None,
            check: None,
            _events: events,
        });
        cx.notify();
    }

    /// A compatible endpoint's fields in the app's words.
    fn worded(&self, mut field: CredentialField) -> CredentialField {
        if field.id == inference::BASE_URL {
            field.label = self.copy.base_url.to_string();
        } else if field.id == inference::API_KEY {
            field.label = self.copy.api_key.to_string();
        }
        field
    }

    /// Type into a form field, by its id: [`NAME_FIELD`], [`MODELS_FIELD`]
    /// or a credential field's.
    pub fn fill(&mut self, field: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &self.form else {
            return;
        };
        let input = match field {
            NAME_FIELD => Some(form.name.clone()),
            MODELS_FIELD => Some(form.models.clone()),
            id => form
                .fields
                .iter()
                .find(|f| f.field.id == id)
                .map(|f| f.input.clone()),
        };
        if let Some(input) = input {
            let text = text.to_owned();
            input.update(cx, |input, cx| input.set_value(text, window, cx));
        }
    }

    /// The form as a draft. Empty secret fields are left out, so an edit
    /// keeps what is stored.
    fn draft(&self, cx: &App) -> Option<EndpointDraft> {
        let form = self.form.as_ref()?;
        let mut values = BTreeMap::new();
        let mut secrets = BTreeMap::new();
        for FormField { field, input } in &form.fields {
            let value = input.read(cx).value().to_string();
            if field.secret {
                if !value.is_empty() {
                    secrets.insert(field.id.clone(), ApiKey::new(value));
                }
            } else {
                values.insert(field.id.clone(), value.trim().to_string());
            }
        }
        let models = form
            .models
            .read(cx)
            .value()
            .split([',', '\n'])
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .map(String::from)
            .collect();
        Some(EndpointDraft {
            id: form.editing.clone(),
            name: form.name.read(cx).value().trim().to_string(),
            kind: Some(form.kind.clone()),
            values,
            secrets,
            models,
        })
    }

    /// Try the form's settings, saved or not.
    pub fn test_connection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.draft(cx) else {
            return;
        };
        let request = self.source.test(draft);
        if let Some(form) = &mut self.form {
            form.check = Some(Check::Testing);
        }
        self._request = Some(cx.spawn_in(window, async move |this, cx| {
            let outcome = request
                .await
                .unwrap_or_else(|error| CheckOutcome::Failed(error.message));
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(form) = &mut this.form else {
                    return;
                };
                // An empty model list takes the one the endpoint gave.
                if let CheckOutcome::Reachable { models } = &outcome
                    && form.models.read(cx).value().trim().is_empty()
                    && !models.is_empty()
                {
                    let list = models.join(", ");
                    form.models
                        .update(cx, |input, cx| input.set_value(list, window, cx));
                }
                form.check = Some(Check::Done(outcome));
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Test a saved endpoint with what is stored for it.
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
                this.checks.insert(id, Check::Done(outcome));
                cx.notify();
            });
        });
        self._tests.insert(key, task);
        cx.notify();
    }

    /// Save the form, once its name and required fields are filled in.
    pub fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.draft(cx) else {
            return;
        };
        let Some(form) = &mut self.form else {
            return;
        };
        let fields: Vec<CredentialField> = form.fields.iter().map(|f| f.field.clone()).collect();
        if let Some(problem) = inference::draft_problem(&draft, &fields, &form.stored) {
            form.missing = Some(problem.message);
            cx.notify();
            return;
        }
        form.missing = None;
        let request = self.source.save(draft);
        self._request = Some(cx.spawn_in(window, async move |this, cx| {
            let saved = request.await;
            let _ = this.update(cx, |this, cx| this.saved(saved, cx));
        }));
    }

    fn saved(&mut self, saved: Result<Endpoint, HostError>, cx: &mut Context<Self>) {
        match saved {
            Ok(endpoint) => {
                match self.endpoints.iter_mut().find(|e| e.id == endpoint.id) {
                    Some(slot) => *slot = endpoint.clone(),
                    None => self.endpoints.push(endpoint.clone()),
                }
                if let Some(Check::Done(outcome)) = self.form.take().and_then(|f| f.check) {
                    self.checks
                        .insert(endpoint.id.clone(), Check::Done(outcome));
                }
                cx.emit(InferenceEvent::Saved(endpoint));
            }
            Err(error) => {
                if let Some(form) = &mut self.form {
                    form.error = Some(error.message.into());
                }
            }
        }
        cx.notify();
    }

    /// Close the form and keep nothing from it.
    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.form = None;
        cx.notify();
    }

    /// Forget a saved endpoint and its stored secrets.
    pub fn remove(&mut self, id: &str, cx: &mut Context<Self>) {
        let request = self.source.remove(id);
        let id = id.to_string();
        self._request = Some(cx.spawn(async move |this, cx| {
            let removed = request.await;
            let _ = this.update(cx, |this, cx| {
                match removed {
                    Ok(()) => {
                        this.endpoints.retain(|e| e.id != id);
                        this.checks.remove(&id);
                        if this
                            .form
                            .as_ref()
                            .is_some_and(|f| f.editing.as_ref() == Some(&id))
                        {
                            this.form = None;
                        }
                        cx.emit(InferenceEvent::Removed(id));
                    }
                    Err(error) => this.error = Some(error.message.into()),
                }
                cx.notify();
            });
        }));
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

/// `template` with `{key}` replaced.
pub(crate) fn fill(template: &str, key: &str, value: &str) -> SharedString {
    template.replace(&format!("{{{key}}}"), value).into()
}
