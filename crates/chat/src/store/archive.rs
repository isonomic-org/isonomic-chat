// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The chats the person archived. The host archives a chat that was deleted
//! too, and does not say which is which, so Chat notes its own.

use conversation_host::HostError;
use conversation_sdk::host_error;
use isonomic_client::Sql;
use isonomic_proto::SqlValue;

use super::migrations;

/// The table.
pub const TABLES: &[&str] = &[
    "create table archived_chats (session text primary key, archived_at timestamptz not null default now())",
];
/// Every one, the last archived first.
pub const ALL: &str = "select session from archived_chats order by archived_at desc, session";
/// Notes one; archived again, it is first again.
pub const ADD: &str = "insert into archived_chats (session) values ($1) on conflict (session) do update set archived_at = now()";
/// Forgets one.
pub const REMOVE: &str = "delete from archived_chats where session = $1";

pub(super) async fn all(sql: Sql) -> Result<Vec<String>, HostError> {
    migrations::run(&sql).await?;
    let rows = sql.query(ALL, Vec::new()).await.map_err(host_error)?;
    Ok((0..rows.rows.len())
        .filter_map(|row| match rows.get(row, "session") {
            Some(SqlValue::Text(id)) => Some(id.clone()),
            _ => None,
        })
        .collect())
}

pub(super) async fn set(sql: Sql, session: String, archived: bool) -> Result<(), HostError> {
    migrations::run(&sql).await?;
    let statement = if archived { ADD } else { REMOVE };
    let sent = sql.execute(statement, vec![SqlValue::Text(session)]).await;
    sent.map(|_| ()).map_err(host_error)
}
