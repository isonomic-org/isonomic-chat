// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Cells: one virtual machine per worker, no secrets inside, one wire to the
//! engine. This crate is the platform-neutral contract. Drivers live in
//! `cell-mac` (this Mac, the system virtualization framework) and
//! `cell-microvm` (remote Linux KVM hosts).

mod fake;
mod spec;

pub use fake::FakeDriver;
pub use spec::{CellId, CellSpec, CellState, Image, Mount, Resources, SnapshotId, Volume};

use async_trait::async_trait;

/// What a driver can do on this host. The engine reads it before offering
/// snapshots or architecture translation to a person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    pub snapshots: bool,
    pub shared_folders: bool,
    pub persistent_volumes: bool,
    pub x86_translation: bool,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CellError {
    #[error("this host cannot run cells: {0}")]
    Unsupported(String),
    #[error("no cell {0}")]
    NotFound(CellId),
    #[error("cell {0} is {1:?}, not {2:?}")]
    WrongState(CellId, CellState, CellState),
    #[error("image {0} is not available")]
    MissingImage(String),
    #[error("driver failure: {0}")]
    Driver(String),
}

/// A running cell's single wire to the engine: the worker's stdin and
/// stdout (ACP frames) and nothing else.
pub struct Wire {
    pub to_cell: Box<dyn tokio::io::AsyncWrite + Send + Unpin>,
    pub from_cell: Box<dyn tokio::io::AsyncRead + Send + Unpin>,
}

/// One virtualization backend. Every method is idempotent on its target
/// state so the engine can retry after a crash.
#[async_trait]
pub trait CellDriver: Send + Sync {
    fn capabilities(&self) -> Capabilities;
    /// Create the machine from an image and volumes; does not boot it.
    async fn create(&self, spec: CellSpec) -> Result<CellId, CellError>;
    async fn start(&self, id: &CellId) -> Result<(), CellError>;
    /// Run a command as the worker; its stdio becomes the cell's wire.
    async fn attach(&self, id: &CellId, argv: &[String]) -> Result<Wire, CellError>;
    async fn stop(&self, id: &CellId) -> Result<(), CellError>;
    async fn state(&self, id: &CellId) -> Result<CellState, CellError>;
    /// Only when `capabilities().snapshots`.
    async fn snapshot(&self, id: &CellId) -> Result<SnapshotId, CellError>;
    async fn restore(&self, snapshot: &SnapshotId) -> Result<CellId, CellError>;
    /// Destroys the machine. Persistent volumes survive.
    async fn remove(&self, id: &CellId) -> Result<(), CellError>;
}
