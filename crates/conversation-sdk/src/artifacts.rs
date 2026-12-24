// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's artifacts in its own database, through the SDK's `sql`
//! interface: three tables in the app's schema, which the app makes with
//! its other migrations ([`TABLES`]).

use crate::host_error;
use conversation_host::kept::{
    ArtifactKind, ArtifactStore, ArtifactWrite, Author, KeptArtifact, KeptVersion,
};
use conversation_host::{HostError, HostFuture};
use conversation_model::schema::SessionId;
use futures::FutureExt as _;
use isonomic_client::Sql;
use isonomic_proto::sql::Statement;
use isonomic_proto::{Rows, SqlValue};
use std::cell::Cell;
use std::rc::Rc;

/// The statements that make the tables, for one migration of the app's.
/// Never edited once an app has shipped them.
pub const TABLES: &[&str] = &[
    "create table artifacts (id text primary key, session text, kind text not null, title text not null, language text, latest bigint not null, pinned_at timestamptz, trashed_at timestamptz, created_at timestamptz not null default now(), updated_at timestamptz not null default now())",
    "create table artifact_versions (artifact text not null references artifacts(id) on delete cascade, version bigint not null, body text not null, made_by text not null, session text, turn text, note text, created_at timestamptz not null default now(), primary key (artifact, version))",
    "create table artifact_writes (artifact text not null references artifacts(id) on delete cascade, write bigint not null, version bigint not null, call text unique, primary key (artifact, write))",
];

/// The statements the store sends.
pub mod sql {
    /// One artifact.
    pub const GET: &str = "select a.id, a.session, a.kind, a.title, a.language, a.latest, (select max(w.write) from artifact_writes w where w.artifact = a.id) as writes from artifacts a where a.id = $1";
    /// The artifact and version a call wrote.
    pub const WRITTEN: &str = "select a.id, a.session, a.kind, a.title, a.language, a.latest, (select max(w.write) from artifact_writes w where w.artifact = a.id) as writes, c.version as wrote from artifact_writes c join artifacts a on a.id = c.artifact where c.call = $1";
    /// One version with its text.
    pub const READ: &str = "select version, made_by, session, turn, note, (extract(epoch from created_at) * 1000)::bigint as made_at, body from artifact_versions where artifact = $1 and version = $2";
    /// Every version without its text.
    pub const VERSIONS: &str = "select version, made_by, session, turn, note, (extract(epoch from created_at) * 1000)::bigint as made_at from artifact_versions where artifact = $1 order by version";
    /// A new artifact.
    pub const MAKE: &str = "insert into artifacts (id, session, kind, title, language, latest) values ($1, $2, $3, $4, $5, $6)";
    /// The number of a write, and the call it answers. Each is there once.
    pub const WRITE: &str =
        "insert into artifact_writes (artifact, write, version, call) values ($1, $2, $3, $4)";
    /// A new version.
    pub const ADD: &str = "insert into artifact_versions (artifact, version, body, made_by, session, turn, note) values ($1, $2, $3, $4, $5, $6, $7)";
    /// A new text for a version that is there.
    pub const OVER: &str = "update artifact_versions set body = $3, created_at = now() where artifact = $1 and version = $2";
    /// The newest version.
    pub const LATEST: &str = "update artifacts set latest = $2, updated_at = now() where id = $1";
}

/// Makes the app's tables, if they are not made yet.
pub type Prepare = Rc<dyn Fn() -> HostFuture<()>>;

/// The artifacts in an app's own schema.
#[derive(Clone)]
pub struct SqlArtifacts {
    sql: Sql,
    prepare: Prepare,
    ready: Rc<Cell<bool>>,
}

impl SqlArtifacts {
    /// Those in the schema `sql` speaks to. `prepare` runs before the
    /// first statement, until it went well once.
    pub fn new(sql: Sql, prepare: Prepare) -> Self {
        Self {
            sql,
            prepare,
            ready: Rc::default(),
        }
    }

    async fn ready(&self) -> Result<(), HostError> {
        if !self.ready.get() {
            (self.prepare)().await?;
            self.ready.set(true);
        }
        Ok(())
    }

    fn query<T: 'static>(
        &self,
        statement: &'static str,
        params: Vec<SqlValue>,
        read: impl FnOnce(&Rows) -> T + 'static,
    ) -> HostFuture<T> {
        let store = self.clone();
        async move {
            store.ready().await?;
            let rows = store.sql.query(statement, params).await;
            Ok(read(&rows.map_err(host_error)?))
        }
        .boxed_local()
    }

    fn batch(&self, statements: Vec<Statement>) -> HostFuture<()> {
        let store = self.clone();
        async move {
            store.ready().await?;
            let written = store.sql.batch(statements).await;
            written.map(|_| ()).map_err(host_error)
        }
        .boxed_local()
    }
}

impl ArtifactStore for SqlArtifacts {
    fn get(&self, id: &str) -> HostFuture<Option<KeptArtifact>> {
        self.query(sql::GET, vec![text(id)], artifact)
    }

    fn read(&self, id: &str, at: u32) -> HostFuture<Option<(KeptVersion, String)>> {
        self.query(sql::READ, vec![text(id), int(at)], |rows| {
            Some((version(rows, 0)?, string(rows, 0, "body")?))
        })
    }

    fn versions(&self, id: &str) -> HostFuture<Vec<KeptVersion>> {
        self.query(sql::VERSIONS, vec![text(id)], |rows| {
            let versions = (0..rows.rows.len()).filter_map(|row| version(rows, row));
            versions.collect()
        })
    }

    fn written(&self, call: &str) -> HostFuture<Option<(KeptArtifact, u32)>> {
        self.query(sql::WRITTEN, vec![text(call)], |rows| {
            Some((artifact(rows)?, number(rows, 0, "wrote")?))
        })
    }

    fn make(&self, artifact: KeptArtifact, write: ArtifactWrite) -> HostFuture<()> {
        let made = Statement {
            sql: sql::MAKE.to_owned(),
            params: vec![
                text(&artifact.id),
                session(&artifact.session),
                text(artifact.kind.id()),
                text(&artifact.title),
                maybe(&artifact.language),
                int(artifact.latest),
            ],
        };
        let mut statements = vec![made];
        statements.extend(writing(write));
        self.batch(statements)
    }

    fn write(&self, write: ArtifactWrite) -> HostFuture<()> {
        self.batch(writing(write))
    }
}

/// A write's statements, its number first: a second one of that number
/// stops there.
fn writing(write: ArtifactWrite) -> Vec<Statement> {
    let id = text(&write.artifact);
    let at = int(write.version.version);
    let mut body = vec![id.clone(), at.clone(), SqlValue::Text(write.body)];
    let version = write.version;
    if !write.over {
        body.extend([
            text(match version.made_by {
                Author::Model => MODEL,
                Author::Person => PERSON,
            }),
            session(&version.session),
            maybe(&version.turn),
            maybe(&version.note),
        ]);
    }
    let numbered = vec![id.clone(), int(write.write), at.clone(), maybe(&write.call)];
    [
        (sql::WRITE, numbered),
        (if write.over { sql::OVER } else { sql::ADD }, body),
        (sql::LATEST, vec![id, at]),
    ]
    .map(|(sql, params)| Statement {
        sql: sql.to_owned(),
        params,
    })
    .into()
}

const MODEL: &str = "model";
const PERSON: &str = "person";

fn artifact(rows: &Rows) -> Option<KeptArtifact> {
    Some(KeptArtifact {
        id: string(rows, 0, "id")?,
        session: string(rows, 0, "session").map(SessionId::new),
        kind: ArtifactKind::from_id(&string(rows, 0, "kind")?)?,
        title: string(rows, 0, "title")?,
        language: string(rows, 0, "language"),
        latest: number(rows, 0, "latest")?,
        writes: number(rows, 0, "writes")?,
    })
}

fn version(rows: &Rows, row: usize) -> Option<KeptVersion> {
    Some(KeptVersion {
        version: number(rows, row, "version")?,
        made_by: match string(rows, row, "made_by")?.as_str() {
            MODEL => Author::Model,
            _ => Author::Person,
        },
        session: string(rows, row, "session").map(SessionId::new),
        turn: string(rows, row, "turn"),
        note: string(rows, row, "note"),
        made_at: match rows.get(row, "made_at") {
            Some(SqlValue::Int(at)) => u64::try_from(*at).unwrap_or_default(),
            _ => 0,
        },
    })
}

fn string(rows: &Rows, row: usize, column: &str) -> Option<String> {
    match rows.get(row, column) {
        Some(SqlValue::Text(text)) => Some(text.clone()),
        _ => None,
    }
}

fn number(rows: &Rows, row: usize, column: &str) -> Option<u32> {
    match rows.get(row, column) {
        Some(SqlValue::Int(number)) => u32::try_from(*number).ok(),
        _ => None,
    }
}

fn text(text: &str) -> SqlValue {
    SqlValue::Text(text.to_owned())
}

fn int(number: u32) -> SqlValue {
    SqlValue::Int(number.into())
}

fn maybe(text: &Option<String>) -> SqlValue {
    text.clone().map_or(SqlValue::Null, SqlValue::Text)
}

fn session(id: &Option<SessionId>) -> SqlValue {
    id.as_ref().map_or(SqlValue::Null, |id| text(id.as_str()))
}
