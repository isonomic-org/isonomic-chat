// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Changes to Chat's schema, in order, each made once and as a whole. One
//! that has shipped is never edited: a change to it is a new one.

use conversation_host::HostError;
use conversation_sdk::host_error;
use isonomic_client::Sql;
use isonomic_proto::SqlValue;
use isonomic_proto::sql::Statement;

/// Creates the table of the migrations made.
pub const CREATE: &str = "create table if not exists migrations (version bigint primary key, made_at timestamptz not null default now())";
/// The newest one made.
pub const NEWEST: &str = "select max(version) as version from migrations";
/// Notes one as made.
pub const MADE: &str = "insert into migrations (version) values ($1)";

/// The migrations: the first is version 1.
pub const ALL: &[&[&str]] = &[
    // 1: every version of Chat's presets.
    &[
        "create table presets (id text not null, version bigint not null, text text not null, created_at timestamptz not null default now(), primary key (id, version))",
    ],
    // 2: the artifacts, their versions and their writes.
    conversation_sdk::artifacts::TABLES,
    // 3: the projects, and the chats in them.
    super::projects::TABLES,
    // 4: the chats the person archived.
    super::archive::TABLES,
    // 5: the files of the projects.
    super::projects::FILE_TABLES,
    // 6: what was being written, and the messages that wait.
    conversation_sdk::unsent::TABLES,
    // 7: the words of every chat.
    conversation_sdk::found::TABLES,
];

/// Make those this database lacks.
pub async fn run(sql: &Sql) -> Result<(), HostError> {
    if sql.execute(CREATE, Vec::new()).await.is_err() {
        // Two windows making it at the same moment can fail one of them.
        sql.execute(CREATE, Vec::new()).await.map_err(host_error)?;
    }
    let mut made = newest(sql).await?;
    while let Some(statements) = ALL.get(made) {
        let version = i64::try_from(made + 1).unwrap_or(i64::MAX);
        let mut batch: Vec<Statement> = (statements.iter())
            .map(|statement| Statement {
                sql: (*statement).to_owned(),
                params: Vec::new(),
            })
            .collect();
        batch.push(Statement {
            sql: MADE.to_owned(),
            params: vec![SqlValue::Int(version)],
        });
        if let Err(error) = sql.batch(batch).await {
            // Another window may have made it at the same moment.
            let now = newest(sql).await?;
            if now <= made {
                return Err(host_error(error));
            }
        }
        made += 1;
    }
    Ok(())
}

async fn newest(sql: &Sql) -> Result<usize, HostError> {
    let rows = sql.query(NEWEST, Vec::new()).await.map_err(host_error)?;
    Ok(match rows.get(0, "version") {
        Some(SqlValue::Int(version)) => usize::try_from(*version).unwrap_or_default(),
        _ => 0,
    })
}
