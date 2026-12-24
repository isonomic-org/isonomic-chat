// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the person wrote and did not send, in the app's own database,
//! through the SDK's `sql` interface: two tables in the app's schema, which
//! the app makes with its other migrations ([`TABLES`]).

use crate::artifacts::Prepare;
use crate::host_error;
use conversation_host::unsent::{UnsentStore, WaitingMessage, WaitingState, without_texts};
use conversation_host::{HostError, HostFuture};
use conversation_model::Prompt;
use conversation_model::schema::{Attachment, BlobId};
use futures::FutureExt as _;
use futures::lock::Mutex;
use isonomic_client::Sql;
use isonomic_proto::sql::Statement;
use isonomic_proto::{Rows, SqlValue};
use std::cell::Cell;
use std::rc::Rc;

/// The statements that make the tables, for one migration of the app's.
/// Never edited once an app has shipped them.
pub const TABLES: &[&str] = &[
    "create table drafts (place text primary key, body text not null, files text not null default '[]', updated_at timestamptz not null default now())",
    "create table queue (id text primary key, place text not null, pos bigint generated always as identity, body text not null, files text not null default '[]', taken_at timestamptz, created_at timestamptz not null default now())",
    "create index queue_place on queue (place, pos)",
];

/// The largest files of a waiting message, as kept, in bytes: a message to
/// the engine is 1 MiB at most.
const FILES_LIMIT: usize = 800_000;

/// The statements the store sends. A message counts as being sent for
/// [`UNSURE_AFTER`](conversation_host::unsent::UNSURE_AFTER) seconds.
pub mod sql {
    /// What was being written at a place.
    pub const DRAFT: &str = "select body, files from drafts where place = $1";
    /// Keeps it.
    pub const KEEP: &str = "insert into drafts (place, body, files) values ($1, $2, $3) on conflict (place) do update set body = excluded.body, files = excluded.files, updated_at = now()";
    /// Forgets it.
    pub const DROP: &str = "delete from drafts where place = $1";
    /// Those that wait at a place.
    pub const WAITING: &str = "select id, body, files, case when taken_at is null then 0 when taken_at > now() - interval '60 seconds' then 1 else 2 end::bigint as state from queue where place = $1 order by pos";
    /// One more.
    pub const WAIT: &str = "insert into queue (id, place, body, files) values ($1, $2, $3, $4)";
    /// Begins to send one.
    pub const TAKE: &str = "update queue set taken_at = now() where id = $1 and (taken_at is null or taken_at <= now() - interval '60 seconds')";
    /// One did not go.
    pub const GIVE_BACK: &str = "update queue set taken_at = null where id = $1";
    /// One may have gone.
    pub const DOUBT: &str =
        "update queue set taken_at = now() - interval '60 seconds' where id = $1";
    /// One went.
    pub const SENT: &str = "delete from queue where id = $1";
    /// Takes one out unsent.
    pub const WITHDRAW: &str = "delete from queue where id = $1 and (taken_at is null or taken_at <= now() - interval '60 seconds')";
    /// Forgets those of a place.
    pub const FORGET: &str = "delete from queue where place = $1";
}

/// What was not sent, in an app's own schema.
#[derive(Clone)]
pub struct SqlUnsent {
    sql: Sql,
    prepare: Prepare,
    ready: Rc<Cell<bool>>,
    /// One request at a time, in the order they were asked for.
    turn: Rc<Mutex<()>>,
}

impl SqlUnsent {
    /// Those in the schema `sql` speaks to. `prepare` runs before the first
    /// statement, until it went well once.
    pub fn new(sql: Sql, prepare: Prepare) -> Self {
        Self {
            sql,
            prepare,
            ready: Rc::default(),
            turn: Rc::default(),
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
        place: &str,
        read: impl FnOnce(&Rows) -> T + 'static,
    ) -> HostFuture<T> {
        let (store, params) = (self.clone(), vec![text(place)]);
        async move {
            let _turn = store.turn.lock().await;
            store.ready().await?;
            let rows = store.sql.query(statement, params).await;
            Ok(read(&rows.map_err(host_error)?))
        }
        .boxed_local()
    }

    /// Runs one statement; answers with how many rows changed.
    fn execute(&self, statement: &'static str, params: Vec<SqlValue>) -> HostFuture<u64> {
        let store = self.clone();
        async move {
            let _turn = store.turn.lock().await;
            store.ready().await?;
            let done = store.sql.execute(statement, params).await;
            done.map_err(host_error)
        }
        .boxed_local()
    }
}

impl UnsentStore for SqlUnsent {
    fn draft(&self, place: &str) -> HostFuture<Option<Prompt>> {
        self.query(sql::DRAFT, place, |rows| prompt(rows, 0))
    }

    fn keep_draft(&self, place: &str, draft: &Prompt) -> HostFuture<()> {
        let done = match draft.is_empty() {
            true => self.execute(sql::DROP, vec![text(place)]),
            false => {
                let files = files_text(&without_texts(draft));
                self.execute(
                    sql::KEEP,
                    vec![text(place), text(&draft.text), text(&files)],
                )
            }
        };
        done.map(|done| done.map(|_| ())).boxed_local()
    }

    fn waiting(&self, place: &str) -> HostFuture<Vec<WaitingMessage>> {
        self.query(sql::WAITING, place, |rows| {
            let message = |row| {
                Some(WaitingMessage {
                    id: string(rows, row, "id")?,
                    prompt: prompt(rows, row)?,
                    state: match rows.get(row, "state") {
                        Some(SqlValue::Int(0)) => WaitingState::Waiting,
                        Some(SqlValue::Int(1)) => WaitingState::Going,
                        _ => WaitingState::Unsure,
                    },
                })
            };
            (0..rows.rows.len()).filter_map(message).collect()
        })
    }

    fn wait(&self, place: &str, id: &str, prompt: &Prompt) -> HostFuture<()> {
        let files = files_text(prompt);
        if files.len() + prompt.text.len() > FILES_LIMIT {
            let error = HostError::new("too_large", "This message is too large to wait.");
            return futures::future::ready(Err(error)).boxed_local();
        }
        let params = vec![text(id), text(place), text(&prompt.text), text(&files)];
        let done = self.execute(sql::WAIT, params);
        done.map(|done| done.map(|_| ())).boxed_local()
    }

    fn take(&self, id: &str) -> HostFuture<bool> {
        let done = self.execute(sql::TAKE, vec![text(id)]);
        done.map(|done| done.map(|rows| rows == 1)).boxed_local()
    }

    fn give_back(&self, id: &str) -> HostFuture<()> {
        let done = self.execute(sql::GIVE_BACK, vec![text(id)]);
        done.map(|done| done.map(|_| ())).boxed_local()
    }

    fn doubt(&self, id: &str) -> HostFuture<()> {
        let done = self.execute(sql::DOUBT, vec![text(id)]);
        done.map(|done| done.map(|_| ())).boxed_local()
    }

    fn sent(&self, id: &str) -> HostFuture<()> {
        let done = self.execute(sql::SENT, vec![text(id)]);
        done.map(|done| done.map(|_| ())).boxed_local()
    }

    fn withdraw(&self, id: &str) -> HostFuture<bool> {
        let done = self.execute(sql::WITHDRAW, vec![text(id)]);
        done.map(|done| done.map(|rows| rows == 1)).boxed_local()
    }

    fn forget(&self, place: &str) -> HostFuture<Vec<BlobId>> {
        let (draft, waiting) = (self.draft(place), self.waiting(place));
        let (store, place) = (self.clone(), text(place));
        async move {
            let (draft, waiting) = (draft.await?, waiting.await?);
            let _turn = store.turn.lock().await;
            let gone = |sql: &str| Statement {
                sql: sql.to_owned(),
                params: vec![place.clone()],
            };
            let gone = vec![gone(sql::DROP), gone(sql::FORGET)];
            store.sql.batch(gone).await.map_err(host_error)?;
            // One being sent is the host's by now, or about to be.
            let waiting = waiting.into_iter();
            let waiting = waiting.filter(|m| m.state == WaitingState::Waiting);
            let prompts = draft.into_iter().chain(waiting.map(|m| m.prompt));
            let files = prompts.flat_map(|prompt| prompt.files);
            Ok(files.map(|file| file.blob).collect())
        }
        .boxed_local()
    }
}

fn text(text: &str) -> SqlValue {
    SqlValue::Text(text.to_owned())
}

fn files_text(prompt: &Prompt) -> String {
    serde_json::to_string(&prompt.files).unwrap_or_else(|_| "[]".to_owned())
}

fn string(rows: &Rows, row: usize, column: &str) -> Option<String> {
    match rows.get(row, column) {
        Some(SqlValue::Text(text)) => Some(text.clone()),
        _ => None,
    }
}

fn prompt(rows: &Rows, row: usize) -> Option<Prompt> {
    let files: Vec<Attachment> =
        serde_json::from_str(&string(rows, row, "files")?).unwrap_or_default();
    let text = string(rows, row, "body")?;
    Some(Prompt { text, files })
}
