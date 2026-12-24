// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The person's projects and which chats are in them, in Chat's own
//! schema. A chat is placed by the session it began as: the versions an
//! edited message makes are in the project their chat is in.

use conversation_host::files::Cut;
use conversation_host::library::{LibraryFile, LibraryStore, MemoryLibrary};
use conversation_host::{HostError, HostFuture};
use conversation_model::schema::BlobId;
use conversation_sdk::host_error;
use futures::FutureExt as _;
use futures::lock::Mutex;
use isonomic_client::Sql;
use isonomic_proto::{Rows, SqlValue};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use super::migrations;

/// The statements that make the tables, for one migration.
pub const TABLES: &[&str] = &[
    "create table projects (id text primary key, name text not null, about text not null default '', icon text, instructions text not null default '', folder text, model text, pinned_at timestamptz, archived_at timestamptz, created_at timestamptz not null default now(), updated_at timestamptz not null default now())",
    "create table project_chats (session text primary key, project text not null references projects(id) on delete cascade, added_at timestamptz not null default now())",
];

/// The statements that make the table of their files.
pub const FILE_TABLES: &[&str] = &[
    "create table project_files (project text not null references projects(id) on delete cascade, handle text not null, name text not null, media_type text not null, bytes bigint not null, body text, note text, added_at timestamptz not null default now(), primary key (project, handle))",
];

/// The statements the store sends.
pub mod sql {
    /// Every project, the archived ones too.
    pub const ALL: &str = "select id, name, about, instructions, (extract(epoch from pinned_at) * 1000)::bigint as pinned_at, archived_at is not null as archived, (extract(epoch from updated_at) * 1000)::bigint as updated_at from projects order by created_at, id";
    /// Every chat that is in one.
    pub const CHATS: &str = "select session, project from project_chats";
    /// A new project.
    pub const MAKE: &str = "insert into projects (id, name, about) values ($1, $2, $3)";
    /// A new name and line about it.
    pub const DESCRIBE: &str =
        "update projects set name = $2, about = $3, updated_at = now() where id = $1";
    /// New instructions.
    pub const INSTRUCT: &str =
        "update projects set instructions = $2, updated_at = now() where id = $1";
    /// Pins it.
    pub const PIN: &str =
        "update projects set pinned_at = coalesce(pinned_at, now()) where id = $1";
    /// Unpins it.
    pub const UNPIN: &str = "update projects set pinned_at = null where id = $1";
    /// Archives it.
    pub const ARCHIVE: &str =
        "update projects set archived_at = coalesce(archived_at, now()) where id = $1";
    /// Brings it back.
    pub const RESTORE: &str = "update projects set archived_at = null where id = $1";
    /// Deletes it, and forgets which chats were in it.
    pub const DELETE: &str = "delete from projects where id = $1";
    /// Puts a chat in a project, out of the one it was in.
    pub const PLACE: &str = "insert into project_chats (session, project) values ($1, $2) on conflict (session) do update set project = excluded.project, added_at = now()";
    /// Takes a chat out of its project.
    pub const REMOVE: &str = "delete from project_chats where session = $1";
    /// A project's files, without their texts. The note says how much of the
    /// text is kept, when not all of it.
    pub const FILES: &str = "select handle, name, media_type, bytes, octet_length(body)::bigint as text_bytes, note from project_files where project = $1 order by added_at, handle";
    /// The text of one.
    pub const FILE: &str = "select body from project_files where project = $1 and handle = $2";
    /// One more.
    pub const ADD_FILE: &str = "insert into project_files (project, handle, name, media_type, bytes, body, note) values ($1, $2, $3, $4, $5, $6, $7)";
    /// One less.
    pub const REMOVE_FILE: &str = "delete from project_files where project = $1 and handle = $2";
}

/// A project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Project {
    /// Its id: 16 random bytes, as hex.
    pub id: String,
    /// Its name.
    pub name: String,
    /// One line about it, or nothing.
    pub about: String,
    /// What its new chats are told.
    pub instructions: String,
    /// When it was pinned, in milliseconds since the epoch.
    pub pinned_at: Option<u64>,
    /// Whether it is put away.
    pub archived: bool,
    /// When its words last changed, in milliseconds since the epoch.
    pub updated_at: u64,
}

/// A change to a project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectChange {
    /// A new name and line about it.
    Describe {
        /// The name.
        name: String,
        /// The line.
        about: String,
    },
    /// New instructions.
    Instruct(String),
    /// Pin or unpin it.
    Pin(bool),
    /// Put it away or bring it back.
    Archive(bool),
    /// Delete it. Its chats stay, in no project.
    Delete,
}

/// Where the projects are kept.
pub trait ProjectStore {
    /// Every project, oldest first, the archived ones too.
    fn all(&self) -> HostFuture<Vec<Project>>;
    /// The project each chat is in, by the chat's first session.
    fn chats(&self) -> HostFuture<BTreeMap<String, String>>;
    /// Keep a new one.
    fn make(&self, id: &str, name: &str, about: &str) -> HostFuture<()>;
    /// Change one.
    fn change(&self, id: &str, change: ProjectChange) -> HostFuture<()>;
    /// Put a chat in a project, or in none.
    fn place(&self, session: &str, project: Option<&str>) -> HostFuture<()>;
    /// The files of every project, each place the id of one. They go with
    /// their project.
    fn files(&self) -> Rc<dyn LibraryStore>;
}

/// The projects in Chat's own schema.
#[derive(Clone)]
pub struct SqlProjects {
    sql: Sql,
    /// One request at a time: a read asked for during a write waits for it.
    turn: Rc<Mutex<()>>,
    ready: Rc<Cell<bool>>,
}

impl SqlProjects {
    pub(super) fn new(sql: Sql) -> Self {
        Self {
            sql,
            turn: Rc::default(),
            ready: Rc::default(),
        }
    }

    async fn ready(&self) -> Result<(), HostError> {
        if !self.ready.get() {
            migrations::run(&self.sql).await?;
            self.ready.set(true);
        }
        Ok(())
    }

    fn query<T: 'static>(
        &self,
        statement: &'static str,
        params: &[&str],
        read: impl Fn(&Rows, usize) -> Option<T> + 'static,
    ) -> HostFuture<Vec<T>> {
        let store = self.clone();
        let params = params.iter().map(|text| SqlValue::Text((*text).to_owned()));
        let params = params.collect();
        async move {
            let _turn = store.turn.lock().await;
            store.ready().await?;
            let rows = store.sql.query(statement, params).await;
            let rows = rows.map_err(host_error)?;
            let found = (0..rows.rows.len()).filter_map(|row| read(&rows, row));
            Ok(found.collect())
        }
        .boxed_local()
    }

    fn execute(&self, statement: &'static str, params: &[&str]) -> HostFuture<()> {
        let params = params.iter().map(|text| SqlValue::Text((*text).to_owned()));
        self.execute_with(statement, params.collect())
    }

    fn execute_with(&self, statement: &'static str, params: Vec<SqlValue>) -> HostFuture<()> {
        let store = self.clone();
        async move {
            let _turn = store.turn.lock().await;
            store.ready().await?;
            let done = store.sql.execute(statement, params).await;
            done.map(|_| ()).map_err(host_error)
        }
        .boxed_local()
    }
}

fn text(rows: &Rows, row: usize, column: &str) -> Option<String> {
    match rows.get(row, column) {
        Some(SqlValue::Text(text)) => Some(text.clone()),
        _ => None,
    }
}

fn count(rows: &Rows, row: usize, column: &str) -> Option<u64> {
    match rows.get(row, column) {
        Some(SqlValue::Int(at)) => u64::try_from(*at).ok(),
        _ => None,
    }
}

impl ProjectStore for SqlProjects {
    fn all(&self) -> HostFuture<Vec<Project>> {
        self.query(sql::ALL, &[], |rows, row| {
            Some(Project {
                id: text(rows, row, "id")?,
                name: text(rows, row, "name")?,
                about: text(rows, row, "about").unwrap_or_default(),
                instructions: text(rows, row, "instructions").unwrap_or_default(),
                pinned_at: count(rows, row, "pinned_at"),
                archived: matches!(rows.get(row, "archived"), Some(SqlValue::Bool(true))),
                updated_at: count(rows, row, "updated_at").unwrap_or_default(),
            })
        })
    }

    fn chats(&self) -> HostFuture<BTreeMap<String, String>> {
        let chats = self.query(sql::CHATS, &[], |rows, row| {
            Some((text(rows, row, "session")?, text(rows, row, "project")?))
        });
        async move { Ok(chats.await?.into_iter().collect()) }.boxed_local()
    }

    fn make(&self, id: &str, name: &str, about: &str) -> HostFuture<()> {
        self.execute(sql::MAKE, &[id, name, about])
    }

    fn change(&self, id: &str, change: ProjectChange) -> HostFuture<()> {
        use ProjectChange as C;
        match change {
            C::Describe { name, about } => self.execute(sql::DESCRIBE, &[id, &name, &about]),
            C::Instruct(text) => self.execute(sql::INSTRUCT, &[id, &text]),
            C::Pin(true) => self.execute(sql::PIN, &[id]),
            C::Pin(false) => self.execute(sql::UNPIN, &[id]),
            C::Archive(true) => self.execute(sql::ARCHIVE, &[id]),
            C::Archive(false) => self.execute(sql::RESTORE, &[id]),
            C::Delete => self.execute(sql::DELETE, &[id]),
        }
    }

    fn place(&self, session: &str, project: Option<&str>) -> HostFuture<()> {
        match project {
            Some(project) => self.execute(sql::PLACE, &[session, project]),
            None => self.execute(sql::REMOVE, &[session]),
        }
    }

    fn files(&self) -> Rc<dyn LibraryStore> {
        Rc::new(self.clone())
    }
}

impl LibraryStore for SqlProjects {
    fn files(&self, project: &str) -> HostFuture<Vec<LibraryFile>> {
        self.query(sql::FILES, &[project], |rows, row| {
            Some(LibraryFile {
                file: BlobId::new(text(rows, row, "handle")?),
                name: text(rows, row, "name")?,
                media_type: text(rows, row, "media_type")?,
                bytes: count(rows, row, "bytes").unwrap_or_default(),
                text_bytes: count(rows, row, "text_bytes").unwrap_or_default(),
                cut: text(rows, row, "note").and_then(|note| Cut::of_text(&note)),
            })
        })
    }

    fn text(&self, project: &str, file: &BlobId) -> HostFuture<Option<String>> {
        let found = self.query(sql::FILE, &[project, file.as_str()], |rows, row| {
            text(rows, row, "body")
        });
        async move { Ok(found.await?.pop()) }.boxed_local()
    }

    fn add(&self, project: &str, file: &LibraryFile, body: &str) -> HostFuture<()> {
        let text = |text: &str| SqlValue::Text(text.to_owned());
        let note = file.cut.map(|cut| SqlValue::Text(cut.note()));
        let params = vec![
            text(project),
            text(file.file.as_str()),
            text(&file.name),
            text(&file.media_type),
            SqlValue::Int(i64::try_from(file.bytes).unwrap_or(i64::MAX)),
            text(body),
            note.unwrap_or(SqlValue::Null),
        ];
        self.execute_with(sql::ADD_FILE, params)
    }

    fn remove(&self, project: &str, file: &BlobId) -> HostFuture<()> {
        self.execute(sql::REMOVE_FILE, &[project, file.as_str()])
    }
}

/// Projects in memory, for tests and the dev window.
#[derive(Default)]
pub struct MemoryProjects {
    all: RefCell<Vec<Project>>,
    chats: RefCell<BTreeMap<String, String>>,
    files: Rc<MemoryLibrary>,
    refusing: RefCell<Option<HostError>>,
}

impl MemoryProjects {
    /// Make every read and write fail with `reason`, or none.
    pub fn refuse(&self, reason: Option<&str>) {
        *self.refusing.borrow_mut() = reason.map(|why| HostError::new("sql_error", why));
    }

    /// The projects' files.
    pub fn library(&self) -> &MemoryLibrary {
        &self.files
    }

    /// Make every read and write fail with `error`.
    pub fn fail(&self, error: HostError) {
        *self.refusing.borrow_mut() = Some(error);
    }

    fn answer<T: 'static>(&self, answer: impl FnOnce() -> Result<T, HostError>) -> HostFuture<T> {
        let answer = match self.refusing.borrow().clone() {
            Some(reason) => Err(reason),
            None => answer(),
        };
        futures::future::ready(answer).boxed_local()
    }
}

impl ProjectStore for MemoryProjects {
    fn all(&self) -> HostFuture<Vec<Project>> {
        self.answer(|| Ok(self.all.borrow().clone()))
    }

    fn chats(&self) -> HostFuture<BTreeMap<String, String>> {
        self.answer(|| Ok(self.chats.borrow().clone()))
    }

    fn make(&self, id: &str, name: &str, about: &str) -> HostFuture<()> {
        self.answer(|| {
            self.all.borrow_mut().push(Project {
                id: id.to_owned(),
                name: name.to_owned(),
                about: about.to_owned(),
                updated_at: crate::clock::kept_ms(),
                ..Project::default()
            });
            Ok(())
        })
    }

    fn change(&self, id: &str, change: ProjectChange) -> HostFuture<()> {
        self.answer(|| {
            let mut all = self.all.borrow_mut();
            if change == ProjectChange::Delete {
                all.retain(|project| project.id != id);
                self.chats.borrow_mut().retain(|_, of| of != id);
                self.files.forget(id);
            } else if let Some(project) = all.iter_mut().find(|project| project.id == id) {
                project.apply(&change);
            }
            Ok(())
        })
    }

    fn place(&self, session: &str, project: Option<&str>) -> HostFuture<()> {
        self.answer(|| {
            let mut chats = self.chats.borrow_mut();
            let Some(project) = project else {
                chats.remove(session);
                return Ok(());
            };
            if !self.all.borrow().iter().any(|p| p.id == project) {
                return Err(HostError::new("sql_error", "there is no such project"));
            }
            chats.insert(session.to_owned(), project.to_owned());
            Ok(())
        })
    }

    fn files(&self) -> Rc<dyn LibraryStore> {
        self.files.clone()
    }
}

impl Project {
    /// The project after `change`. A delete changes nothing in it.
    pub(crate) fn apply(&mut self, change: &ProjectChange) {
        let now = crate::clock::kept_ms();
        match change {
            ProjectChange::Describe { name, about } => {
                (self.name, self.about) = (name.clone(), about.clone());
                self.updated_at = now;
            }
            ProjectChange::Instruct(text) => {
                self.instructions = text.clone();
                self.updated_at = now;
            }
            ProjectChange::Pin(true) => self.pinned_at = self.pinned_at.or(Some(now)),
            ProjectChange::Pin(false) => self.pinned_at = None,
            ProjectChange::Archive(archived) => self.archived = *archived,
            ProjectChange::Delete => {}
        }
    }
}
