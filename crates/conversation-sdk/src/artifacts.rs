// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's artifacts in its own database, through the SDK's `sql`
//! interface: three tables in the app's schema, which the app makes with
//! its other migrations ([`TABLES`]).

use crate::host_error;
use conversation_host::kept::{
    ArtifactKind, ArtifactStore, ArtifactWrite, Author, KeptArtifact, KeptVersion, ListedArtifact,
    PREVIEW,
};
use conversation_host::{HostError, HostFuture};
use conversation_model::schema::SessionId;
use futures::FutureExt as _;
use isonomic_client::Sql;
use isonomic_proto::sql::Statement;
use isonomic_proto::{Rows, SqlValue};
use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

/// The statements that make the tables, for one migration of the app's.
/// Never edited once an app has shipped them.
pub const TABLES: &[&str] = &[
    "create table artifacts (id text primary key, session text, kind text not null, title text not null, language text, latest bigint not null, pinned_at timestamptz, trashed_at timestamptz, created_at timestamptz not null default now(), updated_at timestamptz not null default now())",
    "create table artifact_versions (artifact text not null references artifacts(id) on delete cascade, version bigint not null, body text not null, made_by text not null, session text, turn text, note text, created_at timestamptz not null default now(), primary key (artifact, version))",
    "create table artifact_writes (artifact text not null references artifacts(id) on delete cascade, write bigint not null, version bigint not null, call text unique, primary key (artifact, write))",
];

/// How many artifacts are listed at once: an answer of the engine has a
/// limit, and each begins with some of its text.
const PAGE: usize = 200;

/// The statements the store sends.
pub mod sql {
    /// One artifact.
    pub const GET: &str = "select a.id, a.session, a.kind, a.title, a.language, a.latest, a.trashed_at is not null as trashed, (select max(w.write) from artifact_writes w where w.artifact = a.id) as writes from artifacts a where a.id = $1";
    /// The artifact and version a call wrote.
    pub const WRITTEN: &str = "select a.id, a.session, a.kind, a.title, a.language, a.latest, a.trashed_at is not null as trashed, (select max(w.write) from artifact_writes w where w.artifact = a.id) as writes, c.version as wrote from artifact_writes c join artifacts a on a.id = c.artifact where c.call = $1";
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
    /// A page of the artifacts, each with how its newest text begins, last
    /// changed first.
    pub const ALL: &str = "select a.id, a.session, a.kind, a.title, a.language, a.latest, a.trashed_at is not null as trashed, w.writes, (extract(epoch from a.updated_at) * 1000)::bigint as changed_at, left(v.body, $1::int) as preview from artifacts a join artifact_versions v on v.artifact = a.id and v.version = a.latest join (select artifact, max(write) as writes from artifact_writes group by artifact) w on w.artifact = a.id order by a.updated_at desc, a.id limit $2::bigint offset $3::bigint";
    /// Another title.
    pub const RENAME: &str = "update artifacts set title = $2, updated_at = now() where id = $1";
    /// The number of a write that writes nothing, so that one on its way
    /// from an older reading is refused.
    pub const TURN: &str = "insert into artifact_writes (artifact, write, version) select a.id, (select max(w.write) + 1 from artifact_writes w where w.artifact = a.id), a.latest from artifacts a where a.id = $1";
    /// Into the trash.
    pub const TRASH: &str = "update artifacts set trashed_at = now() where id = $1";
    /// Out of it.
    pub const UNTRASH: &str = "update artifacts set trashed_at = null where id = $1";
    /// Gone for good, with its versions and writes.
    pub const DELETE: &str = "delete from artifacts where id = $1 and trashed_at is not null";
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

    fn one(&self, statement: &str, params: Vec<SqlValue>) -> HostFuture<()> {
        self.batch(vec![Statement {
            sql: statement.to_owned(),
            params,
        }])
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
        self.query(sql::GET, vec![text(id)], |rows| artifact(rows, 0))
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
            Some((artifact(rows, 0)?, number(rows, 0, "wrote")?))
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

    fn all(&self) -> HostFuture<Vec<ListedArtifact>> {
        let store = self.clone();
        async move {
            let (mut all, mut seen) = (Vec::new(), HashSet::new());
            for from in (0_u32..).step_by(PAGE) {
                let preview = i64::try_from(PREVIEW).unwrap_or(i64::MAX);
                let params = [
                    preview,
                    i64::try_from(PAGE).unwrap_or(i64::MAX),
                    from.into(),
                ]
                .map(SqlValue::Int);
                let (read, listed) = store.query(sql::ALL, params.into(), page).await?;
                // One changed since the last page can be on both.
                let new = listed
                    .into_iter()
                    .filter(|l| seen.insert(l.artifact.id.clone()));
                all.extend(new.collect::<Vec<_>>());
                if read < PAGE {
                    break;
                }
            }
            Ok(all)
        }
        .boxed_local()
    }

    fn rename(&self, id: &str, title: &str) -> HostFuture<()> {
        self.one(sql::RENAME, vec![text(id), text(title)])
    }

    fn trash(&self, id: &str, trashed: bool) -> HostFuture<()> {
        let to = if trashed { sql::TRASH } else { sql::UNTRASH };
        let statements = [sql::TURN, to].map(|sql| Statement {
            sql: sql.to_owned(),
            params: vec![text(id)],
        });
        self.batch(statements.into())
    }

    fn delete(&self, id: &str) -> HostFuture<()> {
        self.one(sql::DELETE, vec![text(id)])
    }
}

/// How many rows of a page there were, and what they list.
fn page(rows: &Rows) -> (usize, Vec<ListedArtifact>) {
    let listed = (0..rows.rows.len()).filter_map(|row| {
        Some(ListedArtifact {
            artifact: artifact(rows, row)?,
            preview: string(rows, row, "preview")?,
            changed_at: moment(rows, row, "changed_at"),
        })
    });
    (rows.rows.len(), listed.collect())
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

fn artifact(rows: &Rows, row: usize) -> Option<KeptArtifact> {
    Some(KeptArtifact {
        id: string(rows, row, "id")?,
        session: string(rows, row, "session").map(SessionId::new),
        kind: ArtifactKind::from_id(&string(rows, row, "kind")?)?,
        title: string(rows, row, "title")?,
        language: string(rows, row, "language"),
        latest: number(rows, row, "latest")?,
        writes: number(rows, row, "writes")?,
        trashed: matches!(rows.get(row, "trashed"), Some(SqlValue::Bool(true))),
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
        made_at: moment(rows, row, "made_at"),
    })
}

fn moment(rows: &Rows, row: usize, column: &str) -> u64 {
    match rows.get(row, column) {
        Some(SqlValue::Int(at)) => u64::try_from(*at).unwrap_or_default(),
        _ => 0,
    }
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
