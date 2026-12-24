// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chat's own state, kept beside the sessions the host stores: which chats
//! are pinned, say. Its settings are the window's to keep
//! ([`settings`](crate::settings)); the table they were in is only read, to
//! move them. Sessions, titles and history
//! live in the host; only what Chat alone means is stored here.

use conversation_host::found::{MemoryTexts, TextStore};
use conversation_host::{ArtifactStore, HostError, MemoryArtifacts, MemoryUnsent, UnsentStore};
use conversation_sdk::artifacts::{Prepare, SqlArtifacts};
use conversation_sdk::found::SqlTexts;
use conversation_sdk::host_error;
use conversation_sdk::unsent::SqlUnsent;
use futures::FutureExt as _;
use futures::future::LocalBoxFuture;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use crate::settings::GeneralSettings;
use conversation_sdk::KeptPreset;
use conversation_ui::ReasoningDisplay;

pub mod archive;
pub mod migrations;
pub mod presets;
pub mod projects;

use projects::{MemoryProjects, ProjectStore, SqlProjects};

/// Chat's schema, declared in its manifest.
pub const SCHEMA: &str = "chat";

/// Statements the SQL store sends, one per call.
pub mod sql {
    /// Creates the pins table once.
    pub const CREATE: &str = "create table if not exists pins (session text primary key, pinned_at timestamptz not null default now())";
    /// The pinned sessions, oldest pin first.
    pub const LOAD: &str = "select session from pins order by pinned_at";
    /// Pins a session.
    pub const PIN: &str = "insert into pins (session) values ($1) on conflict (session) do nothing";
    /// Unpins a session.
    pub const UNPIN: &str = "delete from pins where session = $1";
    /// Unpins every session, when every chat is deleted.
    pub const CLEAR: &str = "delete from pins";
    /// Creates the settings table once: one row per setting.
    pub const CREATE_SETTINGS: &str =
        "create table if not exists settings (key text primary key, value text not null)";
    /// Every stored setting.
    pub const LOAD_SETTINGS: &str = "select key, value from settings";
    /// Stores one setting.
    pub const SET: &str = "insert into settings (key, value) values ($1, $2) on conflict (key) do update set value = excluded.value";
}

/// The keys of the stored settings.
mod key {
    pub const MODEL: &str = "default_model";
    pub const REASONING: &str = "reasoning";
    pub const INSTRUCTIONS: &str = "instructions";
    /// There once the settings were moved to the window.
    pub const MOVED: &str = "moved";
}

/// Settings from stored rows; none once they were moved. A key not known is
/// skipped; a value not known is the default.
fn from_rows(rows: impl IntoIterator<Item = (String, String)>) -> Option<GeneralSettings> {
    let mut settings = GeneralSettings::default();
    for (key, value) in rows {
        match key.as_str() {
            key::MODEL => settings.default_model = (!value.is_empty()).then_some(value),
            key::REASONING => settings.reasoning = ReasoningDisplay::from_id(&value),
            key::INSTRUCTIONS => settings.instructions = value,
            key::MOVED => return None,
            _ => {}
        }
    }
    Some(settings)
}

/// A store's answer; the error has the engine's code and a readable message.
pub type StoreFuture<T> = LocalBoxFuture<'static, Result<T, HostError>>;

/// Where Chat keeps its own state.
pub trait Store {
    /// The pinned sessions, in pin order.
    fn pins(&self) -> StoreFuture<Vec<String>>;
    /// Pin or unpin a session.
    fn set_pinned(&self, session: &str, pinned: bool) -> StoreFuture<()>;
    /// Unpin every session.
    fn clear_pins(&self) -> StoreFuture<()>;
    /// The sessions the person archived, the last one first. A deleted
    /// chat is archived in the host too, and is not among them.
    fn archived(&self) -> StoreFuture<Vec<String>>;
    /// Note a session as archived by the person, or no longer.
    fn set_archived(&self, session: &str, archived: bool) -> StoreFuture<()>;
    /// The settings an earlier Chat kept here, the defaults for any it did
    /// not; none once [`Self::settings_moved`] was noted.
    fn old_settings(&self) -> StoreFuture<Option<GeneralSettings>>;
    /// Note that the window keeps the settings now. The rows stay, for an
    /// earlier Chat.
    fn settings_moved(&self) -> StoreFuture<()>;
    /// Where the artifacts are kept.
    fn artifacts(&self) -> Rc<dyn ArtifactStore>;
    /// Where the projects are kept.
    fn projects(&self) -> Rc<dyn ProjectStore>;
    /// Where what was written and not sent is kept.
    fn unsent(&self) -> Rc<dyn UnsentStore>;
    /// Where the words of every chat are kept, for search.
    fn texts(&self) -> Rc<dyn TextStore>;
}

/// A store in memory, for tests and the dev window.
#[derive(Default)]
pub struct MemoryStore {
    pins: RefCell<Vec<String>>,
    archived: RefCell<Vec<String>>,
    settings: RefCell<Vec<(String, String)>>,
    presets: RefCell<Vec<KeptPreset>>,
    artifacts: Rc<MemoryArtifacts>,
    projects: Rc<MemoryProjects>,
    unsent: Rc<MemoryUnsent>,
    texts: Rc<MemoryTexts>,
    /// Why writes fail, while they do.
    refusing: RefCell<Option<HostError>>,
    /// Why reads fail, while they do.
    unreadable: RefCell<Option<HostError>>,
}

impl MemoryStore {
    /// Hold `settings` as an earlier Chat kept them.
    pub fn hold_old_settings(&self, settings: &GeneralSettings) {
        let mut rows = vec![(key::REASONING, settings.reasoning.id().to_owned())];
        rows.extend(settings.default_model.clone().map(|id| (key::MODEL, id)));
        rows.push((key::INSTRUCTIONS, settings.instructions.clone()));
        let rows = rows.into_iter().map(|(key, value)| (key.to_owned(), value));
        *self.settings.borrow_mut() = rows.collect();
    }

    /// The words of every chat, for a test to fail.
    pub fn memory_texts(&self) -> Rc<MemoryTexts> {
        self.texts.clone()
    }

    /// What was not sent, for a test to fail.
    pub fn memory_unsent(&self) -> Rc<MemoryUnsent> {
        self.unsent.clone()
    }

    /// The artifacts, for a test to fail.
    pub fn memory_artifacts(&self) -> Rc<MemoryArtifacts> {
        self.artifacts.clone()
    }

    /// The projects, for a test to fail.
    pub fn memory_projects(&self) -> Rc<MemoryProjects> {
        self.projects.clone()
    }

    /// Make every write fail with `reason` until [`Self::accept_writes`].
    pub fn refuse_writes(&self, reason: &str) {
        self.refuse_writes_with(HostError::new("sql_error", reason));
    }

    /// Make every write fail with `error` until [`Self::accept_writes`].
    pub fn refuse_writes_with(&self, error: HostError) {
        *self.refusing.borrow_mut() = Some(error);
    }

    /// Let writes through again.
    pub fn accept_writes(&self) {
        *self.refusing.borrow_mut() = None;
    }

    /// Make every read fail with `reason` until [`Self::accept_reads`].
    pub fn refuse_reads(&self, reason: &str) {
        self.fail_reads(HostError::new("sql_error", reason));
    }

    /// Make every read fail with `error` until [`Self::accept_reads`].
    pub fn fail_reads(&self, error: HostError) {
        *self.unreadable.borrow_mut() = Some(error);
    }

    /// Let reads through again.
    pub fn accept_reads(&self) {
        *self.unreadable.borrow_mut() = None;
    }
}

impl Store for MemoryStore {
    fn texts(&self) -> Rc<dyn TextStore> {
        self.texts.clone()
    }

    fn unsent(&self) -> Rc<dyn UnsentStore> {
        self.unsent.clone()
    }

    fn artifacts(&self) -> Rc<dyn ArtifactStore> {
        self.artifacts.clone()
    }

    fn projects(&self) -> Rc<dyn ProjectStore> {
        self.projects.clone()
    }

    fn pins(&self) -> StoreFuture<Vec<String>> {
        if let Some(reason) = self.unreadable.borrow().clone() {
            return futures::future::ready(Err(reason)).boxed_local();
        }
        futures::future::ready(Ok(self.pins.borrow().clone())).boxed_local()
    }

    fn set_pinned(&self, session: &str, pinned: bool) -> StoreFuture<()> {
        if let Some(reason) = self.refusing.borrow().clone() {
            return futures::future::ready(Err(reason)).boxed_local();
        }
        let mut pins = self.pins.borrow_mut();
        pins.retain(|pin| pin != session);
        if pinned {
            pins.push(session.to_owned());
        }
        futures::future::ready(Ok(())).boxed_local()
    }

    fn clear_pins(&self) -> StoreFuture<()> {
        if let Some(reason) = self.refusing.borrow().clone() {
            return futures::future::ready(Err(reason)).boxed_local();
        }
        self.pins.borrow_mut().clear();
        futures::future::ready(Ok(())).boxed_local()
    }

    fn archived(&self) -> StoreFuture<Vec<String>> {
        if let Some(reason) = self.unreadable.borrow().clone() {
            return futures::future::ready(Err(reason)).boxed_local();
        }
        futures::future::ready(Ok(self.archived.borrow().clone())).boxed_local()
    }

    fn set_archived(&self, session: &str, archived: bool) -> StoreFuture<()> {
        if let Some(reason) = self.refusing.borrow().clone() {
            return futures::future::ready(Err(reason)).boxed_local();
        }
        let mut kept = self.archived.borrow_mut();
        kept.retain(|id| id != session);
        if archived {
            kept.insert(0, session.to_owned());
        }
        futures::future::ready(Ok(())).boxed_local()
    }

    fn old_settings(&self) -> StoreFuture<Option<GeneralSettings>> {
        if let Some(reason) = self.unreadable.borrow().clone() {
            return futures::future::ready(Err(reason)).boxed_local();
        }
        let settings = from_rows(self.settings.borrow().clone());
        futures::future::ready(Ok(settings)).boxed_local()
    }

    fn settings_moved(&self) -> StoreFuture<()> {
        if let Some(reason) = self.refusing.borrow().clone() {
            return futures::future::ready(Err(reason)).boxed_local();
        }
        let moved = (key::MOVED.to_owned(), "true".to_owned());
        self.settings.borrow_mut().push(moved);
        futures::future::ready(Ok(())).boxed_local()
    }
}

/// The store on the SDK's `sql` interface, in Chat's own schema.
pub struct SqlStore {
    sql: isonomic_client::Sql,
    projects: SqlProjects,
    unsent: SqlUnsent,
}

impl SqlStore {
    /// A store over the app's scoped `sql` client.
    pub fn new(sql: isonomic_client::Sql) -> Self {
        let projects = SqlProjects::new(sql.clone());
        let unsent = SqlUnsent::new(sql.clone(), prepare(&sql));
        Self {
            sql,
            projects,
            unsent,
        }
    }
}

/// Makes the tables of Chat's schema that it lacks.
fn prepare(sql: &isonomic_client::Sql) -> Prepare {
    let sql = sql.clone();
    Rc::new(move || {
        let sql = sql.clone();
        async move { migrations::run(&sql).await }.boxed_local()
    })
}

impl Store for SqlStore {
    fn texts(&self) -> Rc<dyn TextStore> {
        Rc::new(SqlTexts::new(self.sql.clone(), prepare(&self.sql)))
    }

    fn artifacts(&self) -> Rc<dyn ArtifactStore> {
        Rc::new(SqlArtifacts::new(self.sql.clone(), prepare(&self.sql)))
    }

    fn unsent(&self) -> Rc<dyn UnsentStore> {
        Rc::new(self.unsent.clone())
    }

    fn projects(&self) -> Rc<dyn ProjectStore> {
        Rc::new(self.projects.clone())
    }

    fn pins(&self) -> StoreFuture<Vec<String>> {
        let sql = self.sql.clone();
        async move {
            sql.execute(sql::CREATE, Vec::new())
                .await
                .map_err(host_error)?;
            let rows = sql.query(sql::LOAD, Vec::new()).await.map_err(host_error)?;
            let mut seen = BTreeSet::new();
            Ok((0..rows.rows.len())
                .filter_map(|row| match rows.get(row, "session") {
                    Some(isonomic_proto::SqlValue::Text(id)) => Some(id.clone()),
                    _ => None,
                })
                .filter(|id| seen.insert(id.clone()))
                .collect())
        }
        .boxed_local()
    }

    fn set_pinned(&self, session: &str, pinned: bool) -> StoreFuture<()> {
        let (sql, session) = (self.sql.clone(), session.to_owned());
        async move {
            let statement = if pinned { sql::PIN } else { sql::UNPIN };
            sql.execute(statement, vec![isonomic_proto::SqlValue::Text(session)])
                .await
                .map(|_| ())
                .map_err(host_error)
        }
        .boxed_local()
    }

    fn clear_pins(&self) -> StoreFuture<()> {
        let sql = self.sql.clone();
        async move {
            // The table may not exist yet when nothing was ever pinned.
            sql.execute(sql::CREATE, Vec::new())
                .await
                .map_err(host_error)?;
            sql.execute(sql::CLEAR, Vec::new())
                .await
                .map(|_| ())
                .map_err(host_error)
        }
        .boxed_local()
    }

    fn archived(&self) -> StoreFuture<Vec<String>> {
        archive::all(self.sql.clone()).boxed_local()
    }

    fn set_archived(&self, session: &str, archived: bool) -> StoreFuture<()> {
        archive::set(self.sql.clone(), session.to_owned(), archived).boxed_local()
    }

    fn old_settings(&self) -> StoreFuture<Option<GeneralSettings>> {
        let sql = self.sql.clone();
        async move {
            sql.execute(sql::CREATE_SETTINGS, Vec::new())
                .await
                .map_err(host_error)?;
            let rows = sql
                .query(sql::LOAD_SETTINGS, Vec::new())
                .await
                .map_err(host_error)?;
            let text = |row, column| match rows.get(row, column) {
                Some(isonomic_proto::SqlValue::Text(text)) => Some(text.clone()),
                _ => None,
            };
            Ok(from_rows((0..rows.rows.len()).filter_map(|row| {
                Some((text(row, "key")?, text(row, "value")?))
            })))
        }
        .boxed_local()
    }

    fn settings_moved(&self) -> StoreFuture<()> {
        let sql = self.sql.clone();
        async move {
            let row = [key::MOVED, "true"].map(|v| isonomic_proto::SqlValue::Text(v.to_owned()));
            let noted = sql.execute(sql::SET, row.into()).await;
            noted.map(|_| ()).map_err(host_error)
        }
        .boxed_local()
    }
}
