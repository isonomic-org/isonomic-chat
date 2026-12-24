// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The words of every turn in the app's own database, through the SDK's
//! `sql` interface: two tables in the app's schema, which the app makes
//! with its other migrations ([`TABLES`]).

use crate::artifacts::Prepare;
use crate::host_error;
use conversation_host::found::{HITS, Hit, Mark, TextStore, TurnText, folded};
use conversation_host::{HostError, HostFuture};
use futures::FutureExt as _;
use isonomic_client::Sql;
use isonomic_proto::sql::Statement;
use isonomic_proto::{Rows, SqlValue};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

/// The statements that make the tables, for one migration of the app's.
/// Never edited once an app has shipped them.
pub const TABLES: &[&str] = &[
    "create table turn_texts (session text not null, turn text not null, seq bigint not null, at bigint not null, body text not null, words tsvector not null, primary key (session, turn))",
    "create index turn_texts_words on turn_texts using gin (words)",
    "create table turn_texts_read (session text primary key, seq bigint not null, changed bigint not null)",
];

/// How many marks are read at once: an answer of the engine has a limit.
const PAGE: i64 = 2_000;

/// The statements the store sends.
pub mod sql {
    /// How far each session was read, a page at a time.
    pub const MARKS: &str = "select session, seq, changed from turn_texts_read where session > $1 order by session limit $2::bigint";
    /// Keeps a turn: its text, and its words as they are looked for.
    pub const KEEP: &str = "insert into turn_texts (session, turn, seq, at, body, words) values ($1, $2, $3, $4, $5, to_tsvector('simple', $6)) on conflict (session, turn) do update set seq = excluded.seq, at = excluded.at, body = excluded.body, words = excluded.words";
    /// Notes how far a session was read.
    pub const MARK: &str = "insert into turn_texts_read (session, seq, changed) values ($1, $2, $3) on conflict (session) do update set seq = excluded.seq, changed = excluded.changed";
    /// Forgets a session's turns.
    pub const FORGET: &str = "delete from turn_texts where session = $1";
    /// Forgets how far it was read.
    pub const UNMARK: &str = "delete from turn_texts_read where session = $1";
    /// The turns that have the words, newest first.
    pub const FIND: &str = "select session, turn, seq, at from turn_texts where words @@ to_tsquery('simple', $1) order by at desc, seq desc limit $2::bigint";
    /// A turn's text.
    pub const BODY: &str = "select body from turn_texts where session = $1 and turn = $2";
}

/// The turns' words in an app's own schema.
#[derive(Clone)]
pub struct SqlTexts {
    sql: Sql,
    prepare: Prepare,
    ready: Rc<Cell<bool>>,
}

impl SqlTexts {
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

    async fn query(&self, sql: &str, params: Vec<SqlValue>) -> Result<Rows, HostError> {
        self.ready().await?;
        self.sql.query(sql, params).await.map_err(host_error)
    }

    fn batch(&self, statements: Vec<(&'static str, Vec<SqlValue>)>) -> HostFuture<()> {
        let store = self.clone();
        async move {
            store.ready().await?;
            let statements = statements.into_iter().map(|(sql, params)| Statement {
                sql: sql.to_owned(),
                params,
            });
            let written = store.sql.batch(statements.collect()).await;
            written.map(|_| ()).map_err(host_error)
        }
        .boxed_local()
    }
}

impl TextStore for SqlTexts {
    fn marks(&self) -> HostFuture<HashMap<String, Mark>> {
        let store = self.clone();
        async move {
            let (mut marks, mut last) = (HashMap::new(), String::new());
            loop {
                let params = vec![SqlValue::Text(last.clone()), SqlValue::Int(PAGE)];
                let rows = store.query(sql::MARKS, params).await?;
                let before = marks.len();
                marks.extend((0..rows.rows.len()).filter_map(|row| {
                    let mark = Mark {
                        seq: number(&rows, row, "seq")?,
                        changed: number(&rows, row, "changed")?,
                    };
                    last = string(&rows, row, "session")?;
                    Some((last.clone(), mark))
                }));
                // Nothing new: all were read.
                if marks.len() == before {
                    return Ok(marks);
                }
            }
        }
        .boxed_local()
    }

    fn keep(&self, session: &str, turns: Vec<TurnText>, mark: Option<Mark>) -> HostFuture<()> {
        let kept = turns.into_iter().map(|turn| {
            let words = SqlValue::Text(folded(&turn.body));
            let params = vec![
                text(session),
                SqlValue::Text(turn.turn),
                int(turn.seq),
                int(turn.at),
                SqlValue::Text(turn.body),
                words,
            ];
            (sql::KEEP, params)
        });
        let mark = mark.map(|mark| {
            let params = vec![text(session), int(mark.seq), int(mark.changed)];
            (sql::MARK, params)
        });
        self.batch(kept.chain(mark).collect())
    }

    fn forget(&self, sessions: Vec<String>) -> HostFuture<()> {
        let statements = sessions.iter().flat_map(|session| {
            [sql::FORGET, sql::UNMARK].map(|statement| (statement, vec![text(session)]))
        });
        self.batch(statements.collect())
    }

    fn find(&self, words: Vec<String>) -> HostFuture<Vec<Hit>> {
        let store = self.clone();
        async move {
            // Folded, a word is letters and digits alone.
            let begins: Vec<String> = words.iter().map(|word| format!("'{word}':*")).collect();
            let limit = u64::try_from(HITS).unwrap_or(u64::MAX);
            let params = vec![SqlValue::Text(begins.join(" & ")), int(limit)];
            let rows = store.query(sql::FIND, params).await?;
            let hits = (0..rows.rows.len()).filter_map(|row| {
                Some(Hit {
                    session: string(&rows, row, "session")?,
                    turn: string(&rows, row, "turn")?,
                    seq: number(&rows, row, "seq")?,
                    at: number(&rows, row, "at")?,
                })
            });
            Ok(hits.collect())
        }
        .boxed_local()
    }

    fn bodies(&self, of: Vec<Hit>) -> HostFuture<Vec<(Hit, String)>> {
        let store = self.clone();
        async move {
            // One each: together they could be too long for one answer.
            let read = of.into_iter().map(|hit| {
                let store = store.clone();
                async move {
                    let params = vec![text(&hit.session), text(&hit.turn)];
                    let rows = store.query(sql::BODY, params).await?;
                    Ok(string(&rows, 0, "body").map(|body| (hit, body)))
                }
            });
            let read = futures::future::try_join_all(read).await?;
            Ok(read.into_iter().flatten().collect())
        }
        .boxed_local()
    }
}

fn string(rows: &Rows, row: usize, column: &str) -> Option<String> {
    match rows.get(row, column) {
        Some(SqlValue::Text(text)) => Some(text.clone()),
        _ => None,
    }
}

fn number(rows: &Rows, row: usize, column: &str) -> Option<u64> {
    match rows.get(row, column) {
        Some(SqlValue::Int(number)) => u64::try_from(*number).ok(),
        _ => None,
    }
}

fn text(text: &str) -> SqlValue {
    SqlValue::Text(text.to_owned())
}

fn int(number: u64) -> SqlValue {
    SqlValue::Int(i64::try_from(number).unwrap_or(i64::MAX))
}
