// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The add or edit form: its fields, the draft they make, a test of that
//! draft and its save. A test belongs to the draft it ran on: once a field
//! changes, its result is cleared, and a save keeps it only when nothing
//! changed since.

use super::{Check, InferenceSettings, MODELS_FIELD, NAME_FIELD};
use conversation_host::inference::{
    self, ApiKey, CheckOutcome, CredentialField, Endpoint, EndpointDraft, EndpointKind,
};
use std::collections::BTreeMap;
use ui::component::input::{InputEvent, InputState};
use ui::prelude::*;
use ui::{App, Entity, SharedString, Subscription, Window};

/// One field of the form and its input.
pub(crate) struct FormField {
    pub(crate) field: CredentialField,
    pub(crate) input: Entity<InputState>,
}

/// The add or edit form.
pub(crate) struct Form {
    /// Which form this is: each one opened gets the next number.
    pub(crate) generation: u64,
    pub(crate) editing: Option<String>,
    pub(crate) kind: EndpointKind,
    pub(crate) name: Entity<InputState>,
    pub(crate) fields: Vec<FormField>,
    pub(crate) models: Entity<InputState>,
    pub(crate) stored: Vec<String>,
    /// The field a save found missing.
    pub(crate) missing: Option<String>,
    pub(crate) error: Option<SharedString>,
    /// Whether this form's save is on its way: a second one, by button or
    /// Enter, waits for its answer.
    pub(crate) saving: bool,
    /// The last test and the draft it ran on; both or neither are set.
    pub(crate) check: Option<Check>,
    tested: Option<EndpointDraft>,
    _events: Vec<Subscription>,
}

impl InferenceSettings {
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
                cx.subscribe_in(input, window, |this, _, event, window, cx| match event {
                    InputEvent::PressEnter { .. } => this.save(window, cx),
                    InputEvent::Change => this.forget_stale_check(cx),
                    _ => {}
                }),
            );
        }
        name.update(cx, |name, cx| name.focus(window, cx));
        self._check = None;
        let generation = self.next_form;
        self.next_form += 1;
        self.form = Some(Form {
            generation,
            editing: endpoint.map(|e| e.id),
            kind,
            name,
            fields,
            models,
            stored,
            missing: None,
            error: None,
            saving: false,
            check: None,
            tested: None,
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
            self.forget_stale_check(cx);
        }
    }

    /// Clear the form's test, and drop one still running, once the form no
    /// longer holds the draft it ran on.
    fn forget_stale_check(&mut self, cx: &mut Context<Self>) {
        let current = self.draft(cx);
        let Some(form) = &mut self.form else {
            return;
        };
        if form.tested.is_some() && form.tested != current {
            form.tested = None;
            form.check = None;
            self._check = None;
            cx.notify();
        }
    }

    /// The form as a draft, every value trimmed. Secret fields left blank
    /// (or holding only spaces) are left out, so an edit keeps what is
    /// stored.
    pub fn draft(&self, cx: &App) -> Option<EndpointDraft> {
        let form = self.form.as_ref()?;
        let mut values = BTreeMap::new();
        let mut secrets = BTreeMap::new();
        for FormField { field, input } in &form.fields {
            let value = input.read(cx).value().trim().to_string();
            if field.secret {
                // Blank or spaces only is no key: an edit keeps the stored
                // one, and a required key is still missing.
                if !value.is_empty() {
                    secrets.insert(field.id.clone(), ApiKey::new(value));
                }
            } else {
                values.insert(field.id.clone(), value);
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

    /// Try the form's settings, saved or not. Runs beside a save or a
    /// removal; a second test replaces the first.
    pub fn test_connection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = self.draft(cx) else {
            return;
        };
        let request = self.source.test(draft.clone());
        let Some(form) = &mut self.form else {
            return;
        };
        form.check = Some(Check::Testing);
        form.tested = Some(draft.clone());
        let generation = form.generation;
        self._check = Some(cx.spawn_in(window, async move |this, cx| {
            let outcome = request
                .await
                .unwrap_or_else(|error| CheckOutcome::Failed(error.message));
            let _ = this.update_in(cx, |this, window, cx| {
                let Some(form) = &mut this.form else {
                    return;
                };
                if form.generation != generation || form.tested.as_ref() != Some(&draft) {
                    return;
                }
                // An empty model list takes the one the endpoint gave; the
                // test still holds for the draft that makes.
                if let CheckOutcome::Reachable { models } = &outcome
                    && draft.models.is_empty()
                    && !models.is_empty()
                {
                    let list = models.join(", ");
                    form.models
                        .update(cx, |input, cx| input.set_value(list, window, cx));
                    if let Some(tested) = &mut form.tested {
                        tested.models = models.clone();
                    }
                }
                form.check = Some(Check::Done(outcome));
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Save the form, once its name and required fields are filled in. A
    /// finished test of exactly this draft is kept for the saved endpoint.
    /// While the form's save is on its way, asking again does nothing.
    pub fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_saving() {
            return;
        }
        let Some(draft) = self.draft(cx) else {
            return;
        };
        let Some(form) = &mut self.form else {
            return;
        };
        let fields: Vec<CredentialField> = form.fields.iter().map(|f| f.field.clone()).collect();
        if let Some(problem) = inference::draft_problem(&draft, &fields, &form.stored) {
            form.missing = Some(problem.field);
            cx.notify();
            return;
        }
        form.missing = None;
        let check = match (&form.tested, &form.check) {
            (Some(tested), Some(Check::Done(outcome))) if *tested == draft => {
                Some(Check::Done(outcome.clone()))
            }
            _ => None,
        };
        let generation = form.generation;
        form.error = None;
        form.saving = true;
        let request = self.source.save(draft);
        let key = self.next_save;
        self.next_save += 1;
        let task = cx.spawn_in(window, async move |this, cx| {
            let saved = request.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.saves.remove(&key);
                this.saved(saved, generation, check, window, cx);
            });
        });
        self.saves.insert(key, task);
        cx.notify();
    }

    /// Whether the open form, editing a saved endpoint, keeps the secret
    /// stored for `field` when it is left empty.
    pub fn secret_kept(&self, field: &str) -> bool {
        self.form
            .as_ref()
            .is_some_and(|f| f.stored.iter().any(|id| id == field))
    }

    /// Bring the open form up to date with a save of the endpoint it edits
    /// that came from another form: which secrets are stored now, and the
    /// words in their empty fields.
    pub(super) fn restore_kept(
        &mut self,
        endpoint: &Endpoint,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let kept = self.copy.secret_kept.clone();
        let Some(form) = self
            .form
            .as_mut()
            .filter(|f| f.editing.as_ref() == Some(&endpoint.id))
        else {
            return;
        };
        form.stored = form
            .fields
            .iter()
            .filter(|f| f.field.secret && endpoint.secrets_set.contains(&f.field.id))
            .map(|f| f.field.id.clone())
            .collect();
        for FormField { field, input } in form.fields.iter().filter(|f| f.field.secret) {
            let words = if form.stored.contains(&field.id) {
                kept.clone()
            } else {
                SharedString::default()
            };
            input.update(cx, |input, cx| input.set_placeholder(words, window, cx));
        }
    }

    /// Whether the open form's save is on its way.
    pub fn is_saving(&self) -> bool {
        self.form.as_ref().is_some_and(|f| f.saving)
    }
}
