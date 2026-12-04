// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where models are served from: endpoints the person registers, and the
//! model platforms the engine's gateway reaches natively.
//!
//! The kit names no platform. A compatible endpoint (any server that speaks
//! the common completions API) is the kit's one built-in kind: a base URL,
//! an API key and a list of models. Every other kind is a [`Platform`] the
//! source offers, with the credential fields it needs; calls to it go
//! through the engine's gateway, never from the app.
//!
//! Keys travel one way. An [`ApiKey`] goes to the source, which hands it to
//! the platform's secret store; what comes back says only that a key is set.

use crate::{HostError, HostFuture};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt;
use std::rc::Rc;

/// The field id of a compatible endpoint's base URL.
pub const BASE_URL: &str = "base_url";
/// The field id of a compatible endpoint's API key.
pub const API_KEY: &str = "api_key";

/// A key or other credential the person typed. `Debug` prints `[secret]`;
/// there is no `Display`, no serialization and no way to read it back but
/// [`ApiKey::reveal`], for the source that stores it.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    /// Wrap what the person typed.
    pub fn new(key: impl Into<String>) -> Self {
        Self(key.into())
    }

    /// The key itself, to hand to the secret store. Never log it.
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[secret]")
    }
}

/// One credential field a kind of endpoint asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CredentialField {
    /// A stable id, the key its value is saved under.
    pub id: String,
    /// The label above the field.
    pub label: String,
    /// The words under the field, if any.
    pub hint: Option<String>,
    /// Whether it is a secret: typed masked, stored by the secret store,
    /// never shown again.
    pub secret: bool,
    /// Whether a save needs it.
    pub required: bool,
}

impl CredentialField {
    /// A plain, required field.
    pub fn text(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            hint: None,
            secret: false,
            required: true,
        }
    }

    /// A required secret field.
    pub fn secret(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            secret: true,
            ..Self::text(id, label)
        }
    }

    /// With words under it.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Not needed for a save.
    pub fn optional(mut self) -> Self {
        self.required = false;
        self
    }
}

/// A model platform the gateway reaches natively.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Platform {
    /// A stable id.
    pub id: String,
    /// Its name, as the gateway gives it.
    pub label: String,
    /// What it needs to sign in.
    pub fields: Vec<CredentialField>,
}

/// What kind of endpoint an entry is.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EndpointKind {
    /// Any server that speaks the common completions API, at a base URL.
    Compatible,
    /// A platform the gateway reaches natively, by its id.
    Platform(String),
}

/// A saved endpoint, as the source describes it. Holds no secret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoint {
    /// A stable id.
    pub id: String,
    /// The name the person gave it.
    pub name: String,
    /// Its kind.
    pub kind: EndpointKind,
    /// Its plain field values, by field id (a compatible endpoint's base
    /// URL is under [`BASE_URL`]).
    pub values: BTreeMap<String, String>,
    /// The secret fields a value is stored for, by field id.
    pub secrets_set: Vec<String>,
    /// The models it serves.
    pub models: Vec<String>,
}

/// An endpoint to save or test, as the form holds it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EndpointDraft {
    /// The endpoint it edits; `None` for a new one.
    pub id: Option<String>,
    /// Its name.
    pub name: String,
    /// Its kind; `None` reads as compatible.
    pub kind: Option<EndpointKind>,
    /// Its plain field values, by field id.
    pub values: BTreeMap<String, String>,
    /// Secrets typed this time, by field id. A secret field left empty
    /// while editing keeps the stored one.
    pub secrets: BTreeMap<String, ApiKey>,
    /// The models it serves; empty asks the endpoint for its list.
    pub models: Vec<String>,
}

impl EndpointDraft {
    /// The kind it is for.
    pub fn kind(&self) -> EndpointKind {
        self.kind.clone().unwrap_or(EndpointKind::Compatible)
    }
}

/// How a test of an endpoint went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckOutcome {
    /// It answered, offering these models.
    Reachable {
        /// The models it listed.
        models: Vec<String>,
    },
    /// It did not answer as it should: plain words to show as given.
    Failed(String),
}

/// Where the kit reads and writes endpoints. A real source maps these onto
/// the platform's inference settings and secret store; [`MemoryInference`]
/// keeps them in memory.
pub trait InferenceSource {
    /// The platforms the gateway reaches natively.
    fn platforms(&self) -> HostFuture<Vec<Platform>>;

    /// The saved endpoints, in the order they were added.
    fn endpoints(&self) -> HostFuture<Vec<Endpoint>>;

    /// Save a new endpoint, or an edit of one. Secrets go to the secret
    /// store; the answer says which are set, never what they are.
    fn save(&self, draft: EndpointDraft) -> HostFuture<Endpoint>;

    /// Forget an endpoint and its stored secrets.
    fn remove(&self, id: &str) -> HostFuture<()>;

    /// Try the draft's settings, saved or not, through the gateway.
    fn test(&self, draft: EndpointDraft) -> HostFuture<CheckOutcome>;
}

/// The fields a kind needs, from the platforms offered.
pub fn fields_for(kind: &EndpointKind, platforms: &[Platform]) -> Vec<CredentialField> {
    match kind {
        EndpointKind::Compatible => vec![
            CredentialField::text(BASE_URL, "Base URL"),
            CredentialField::secret(API_KEY, "API key").optional(),
        ],
        EndpointKind::Platform(id) => platforms
            .iter()
            .find(|p| &p.id == id)
            .map(|p| p.fields.clone())
            .unwrap_or_default(),
    }
}

/// The field id of an endpoint's name, which every kind needs.
pub const NAME: &str = "name";

/// A field a save needs and the draft left empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingField {
    /// Its id ([`NAME`] for the endpoint's name), to mark it in a form.
    pub field: String,
    /// Its label, as the person sees it.
    pub label: String,
}

impl MissingField {
    /// The refusal a source answers with: it names the field by its label,
    /// never by its id.
    pub fn error(&self) -> HostError {
        HostError::new("missing", format!("{} is required.", self.label))
    }
}

/// Why a draft cannot be saved, if it cannot: a missing name or required
/// field. A value or secret of spaces only counts as missing. `stored` are the secrets already set for the endpoint it edits.
pub fn draft_problem(
    draft: &EndpointDraft,
    fields: &[CredentialField],
    stored: &[String],
) -> Option<MissingField> {
    if draft.name.trim().is_empty() {
        return Some(MissingField {
            field: NAME.into(),
            label: "Name".into(),
        });
    }
    for field in fields.iter().filter(|f| f.required) {
        let present = if field.secret {
            draft
                .secrets
                .get(&field.id)
                .is_some_and(|key| !key.reveal().trim().is_empty())
                || stored.contains(&field.id)
        } else {
            draft
                .values
                .get(&field.id)
                .is_some_and(|v| !v.trim().is_empty())
        };
        if !present {
            return Some(MissingField {
                field: field.id.clone(),
                label: field.label.clone(),
            });
        }
    }
    None
}

#[derive(Default)]
struct Memory {
    platforms: Vec<Platform>,
    endpoints: Vec<Endpoint>,
    /// The secret store: by endpoint id, then field id.
    vault: BTreeMap<String, BTreeMap<String, ApiKey>>,
    /// What the next test answers; reachable with the draft's models when
    /// unset.
    check: Option<CheckOutcome>,
    next: u32,
}

/// An in-memory [`InferenceSource`], for the demo, tests and screenshots.
#[derive(Clone, Default)]
pub struct MemoryInference {
    inner: Rc<RefCell<Memory>>,
}

impl MemoryInference {
    /// A source offering these platforms and holding no endpoint.
    pub fn new(platforms: Vec<Platform>) -> Self {
        let source = Self::default();
        source.inner.borrow_mut().platforms = platforms;
        source
    }

    /// Answer every later test with `outcome`.
    pub fn answer_tests(&self, outcome: CheckOutcome) {
        self.inner.borrow_mut().check = Some(outcome);
    }

    /// Whether a secret is stored for an endpoint's field (for tests; the
    /// secret itself never leaves the store).
    pub fn has_secret(&self, endpoint: &str, field: &str) -> bool {
        self.inner
            .borrow()
            .vault
            .get(endpoint)
            .is_some_and(|fields| fields.contains_key(field))
    }

    /// Save a draft at once, as [`InferenceSource::save`] would.
    pub fn save_now(&self, draft: EndpointDraft) -> Result<Endpoint, HostError> {
        let mut inner = self.inner.borrow_mut();
        let kind = draft.kind();
        let fields = fields_for(&kind, &inner.platforms);
        if let EndpointKind::Platform(id) = &kind
            && !inner.platforms.iter().any(|p| &p.id == id)
        {
            return Err(HostError::new("not_found", "That platform is not offered."));
        }
        let stored: Vec<String> = draft
            .id
            .as_ref()
            .and_then(|id| inner.vault.get(id))
            .map(|v| {
                v.keys()
                    .filter(|k| fields.iter().any(|f| f.secret && &f.id == *k))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        if let Some(problem) = draft_problem(&draft, &fields, &stored) {
            return Err(problem.error());
        }
        let id = match &draft.id {
            Some(id) if inner.endpoints.iter().any(|e| &e.id == id) => id.clone(),
            Some(_) => return Err(HostError::new("not_found", "No such endpoint.")),
            None => {
                inner.next += 1;
                format!("endpoint-{}", inner.next)
            }
        };
        let secret = |field: &str| fields.iter().any(|f| f.secret && f.id == field);
        let vault = inner.vault.entry(id.clone()).or_default();
        // A secret this kind has no field for (left from an earlier kind)
        // is forgotten, so it neither lingers nor counts as set.
        vault.retain(|field, _| secret(field));
        // A blank key is no key: it never replaces the stored one.
        for (field, key) in draft.secrets {
            let key = key.reveal().trim();
            if secret(&field) && !key.is_empty() {
                vault.insert(field, ApiKey::new(key));
            }
        }
        let secrets_set = vault.keys().cloned().collect();
        let values = draft
            .values
            .into_iter()
            .filter(|(k, _)| fields.iter().any(|f| !f.secret && &f.id == k))
            .collect();
        let endpoint = Endpoint {
            id: id.clone(),
            name: draft.name.trim().to_string(),
            kind,
            values,
            secrets_set,
            models: draft.models,
        };
        match inner.endpoints.iter_mut().find(|e| e.id == id) {
            Some(slot) => *slot = endpoint.clone(),
            None => inner.endpoints.push(endpoint.clone()),
        }
        Ok(endpoint)
    }
}

impl InferenceSource for MemoryInference {
    fn platforms(&self) -> HostFuture<Vec<Platform>> {
        let platforms = self.inner.borrow().platforms.clone();
        Box::pin(async move { Ok(platforms) })
    }

    fn endpoints(&self) -> HostFuture<Vec<Endpoint>> {
        let endpoints = self.inner.borrow().endpoints.clone();
        Box::pin(async move { Ok(endpoints) })
    }

    fn save(&self, draft: EndpointDraft) -> HostFuture<Endpoint> {
        let saved = self.save_now(draft);
        Box::pin(async move { saved })
    }

    fn remove(&self, id: &str) -> HostFuture<()> {
        let mut inner = self.inner.borrow_mut();
        let before = inner.endpoints.len();
        inner.endpoints.retain(|e| e.id != id);
        inner.vault.remove(id);
        let found = inner.endpoints.len() != before;
        Box::pin(async move {
            found
                .then_some(())
                .ok_or_else(|| HostError::new("not_found", "No such endpoint."))
        })
    }

    fn test(&self, draft: EndpointDraft) -> HostFuture<CheckOutcome> {
        let outcome = self
            .inner
            .borrow()
            .check
            .clone()
            .unwrap_or(CheckOutcome::Reachable {
                models: draft.models,
            });
        Box::pin(async move { Ok(outcome) })
    }
}
