// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every version of Chat's presets, in Chat's own schema, and the lease
//! one window holds while it gives them to the engine.

use conversation_host::{HostError, HostFuture};
use conversation_sdk::{CONFLICT, KeptPreset, LEASE, PresetStore, host_error};
use futures::FutureExt as _;
use isonomic_proto::SqlValue;
use isonomic_proto::sql::Rows;

use super::{MemoryStore, SqlStore, migrations};

/// Statements for the presets and their lease.
pub mod sql {
    /// The versions kept after one of them, a page of them: together they
    /// can be more than one answer may hold.
    pub const KEPT: &str = "select id, version, text from presets where (id, version) > ($1::text, $2::bigint) order by id, version limit 25";
    /// How many are in a page.
    pub const PAGE: usize = 25;
    /// Keeps a version, unless it is kept already.
    pub const KEEP: &str = "insert into presets (id, version, text) values ($1, $2, $3) on conflict (id, version) do nothing";
    /// The text of one version.
    pub const TEXT: &str = "select text from presets where id = $1 and version = $2";
    /// Takes the lease when nobody has it, it ran out, or it is ours.
    pub const LEASE: &str = "insert into settings (key, value) values ('presets_lease', $1::text || ' ' || ((extract(epoch from now()) * 1000)::bigint + $2)::text) on conflict (key) do update set value = excluded.value where split_part(settings.value, ' ', 1) = $1::text or split_part(settings.value, ' ', 2)::bigint < (extract(epoch from now()) * 1000)::bigint";
    /// Who has the lease.
    pub const HOLDER: &str =
        "select split_part(value, ' ', 1) as holder from settings where key = 'presets_lease'";
    /// Gives the lease back.
    pub const RELEASE: &str =
        "delete from settings where key = 'presets_lease' and split_part(value, ' ', 1) = $1::text";
}

fn conflict() -> HostError {
    HostError::new(CONFLICT, "that version is kept already")
}

fn read(rows: &Rows, row: usize) -> Option<KeptPreset> {
    match (
        rows.get(row, "id")?,
        rows.get(row, "version")?,
        rows.get(row, "text")?,
    ) {
        (SqlValue::Text(id), SqlValue::Int(version), SqlValue::Text(text)) => Some(KeptPreset {
            id: id.clone(),
            version: u32::try_from(*version).ok()?,
            text: text.clone(),
        }),
        _ => None,
    }
}

impl PresetStore for SqlStore {
    fn kept(&self) -> HostFuture<Vec<KeptPreset>> {
        let sql = self.sql.clone();
        async move {
            migrations::run(&sql).await?;
            let mut kept: Vec<KeptPreset> = Vec::new();
            loop {
                let last = kept.last();
                let after = vec![
                    SqlValue::Text(last.map_or_else(String::new, |last| last.id.clone())),
                    SqlValue::Int(last.map_or(0, |last| last.version.into())),
                ];
                let rows = sql.query(sql::KEPT, after).await.map_err(host_error)?;
                let before = kept.len();
                kept.extend((0..rows.rows.len()).filter_map(|row| read(&rows, row)));
                if rows.rows.len() < sql::PAGE || kept.len() == before {
                    return Ok(kept);
                }
            }
        }
        .boxed_local()
    }

    fn keep(&self, preset: KeptPreset) -> HostFuture<()> {
        let sql = self.sql.clone();
        async move {
            let id = SqlValue::Text(preset.id);
            let version = SqlValue::Int(preset.version.into());
            let row = vec![
                id.clone(),
                version.clone(),
                SqlValue::Text(preset.text.clone()),
            ];
            sql.execute(sql::KEEP, row).await.map_err(host_error)?;
            let rows = sql.query(sql::TEXT, vec![id, version]).await;
            match rows.map_err(host_error)?.get(0, "text") {
                Some(SqlValue::Text(text)) if *text != preset.text => Err(conflict()),
                _ => Ok(()),
            }
        }
        .boxed_local()
    }

    fn lease(&self, holder: &str) -> HostFuture<bool> {
        let (sql, holder) = (self.sql.clone(), holder.to_owned());
        async move {
            sql.execute(super::sql::CREATE_SETTINGS, Vec::new())
                .await
                .map_err(host_error)?;
            let lasts = i64::try_from(LEASE.as_millis()).unwrap_or(i64::MAX);
            let row = vec![SqlValue::Text(holder.clone()), SqlValue::Int(lasts)];
            sql.execute(sql::LEASE, row).await.map_err(host_error)?;
            let rows = sql.query(sql::HOLDER, Vec::new()).await;
            Ok(match rows.map_err(host_error)?.get(0, "holder") {
                Some(SqlValue::Text(has)) => *has == holder,
                _ => true,
            })
        }
        .boxed_local()
    }

    fn release(&self, holder: &str) -> HostFuture<()> {
        let (sql, holder) = (self.sql.clone(), SqlValue::Text(holder.to_owned()));
        async move {
            let released = sql.execute(sql::RELEASE, vec![holder]).await;
            released.map(|_| ()).map_err(host_error)
        }
        .boxed_local()
    }
}

impl PresetStore for MemoryStore {
    fn kept(&self) -> HostFuture<Vec<KeptPreset>> {
        let kept = match self.unreadable.borrow().clone() {
            Some(reason) => Err(reason),
            None => Ok(self.presets.borrow().clone()),
        };
        futures::future::ready(kept).boxed_local()
    }

    fn keep(&self, preset: KeptPreset) -> HostFuture<()> {
        let mut kept = self.presets.borrow_mut();
        let taken = |p: &KeptPreset| (&p.id, p.version) == (&preset.id, preset.version);
        let answer = match self.refusing.borrow().clone() {
            Some(reason) => Err(reason),
            None if kept.iter().any(taken) => Err(conflict()),
            None => {
                kept.push(preset);
                Ok(())
            }
        };
        futures::future::ready(answer).boxed_local()
    }

    // One window at a time has a store in memory.
    fn lease(&self, _: &str) -> HostFuture<bool> {
        futures::future::ready(Ok(true)).boxed_local()
    }

    fn release(&self, _: &str) -> HostFuture<()> {
        futures::future::ready(Ok(())).boxed_local()
    }
}
