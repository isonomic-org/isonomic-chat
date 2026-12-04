// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CellId(pub String);

impl fmt::Display for CellId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SnapshotId(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellState {
    Created,
    Running,
    Stopped,
}

/// A preconfigured root filesystem, pinned by digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Image {
    pub name: String,
    pub digest: String,
}

/// A disk that outlives the cell: the worker's home, a cache, a checkout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Volume {
    pub name: String,
    pub size_mib: u64,
    pub guest_path: String,
}

/// A host folder the person linked, shared into the guest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mount {
    pub host_path: String,
    pub guest_path: String,
    pub read_only: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resources {
    pub vcpus: u8,
    pub memory_mib: u32,
}

impl Default for Resources {
    fn default() -> Self {
        Self {
            vcpus: 2,
            memory_mib: 2048,
        }
    }
}

/// Everything needed to make a cell. No secrets: model and tool access go
/// back over the wire to the engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellSpec {
    pub image: Image,
    pub resources: Resources,
    pub volumes: Vec<Volume>,
    pub mounts: Vec<Mount>,
    /// Packages to install on first boot (on-demand software).
    pub install: Vec<String>,
    /// Allow-listed environment, never inherited.
    pub env: BTreeMap<String, String>,
}
