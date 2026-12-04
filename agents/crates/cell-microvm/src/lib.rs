// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Cells on remote Linux hosts as microVMs (W4).
//!
//! A host is a KVM machine: a cloud metal instance, or a cloud instance with
//! nested virtualization on. Each cell is
//! one microVM process under its jailer; the engine reaches the host's
//! agent over one authenticated stream and never ships a secret to it.
//! Snapshots are tied to the host's CPU model, so a snapshot is only
//! restored on a host of the same instance family.
//!
//! Not built yet: the host agent, the API client, image distribution.
//! Nothing here starts cloud infrastructure; that waits for Omar's approval
//! of the spend.

use serde::Serialize;

/// The machine configuration the microVM API takes (`PUT /machine-config`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MachineConfig {
    pub vcpu_count: u8,
    pub mem_size_mib: u32,
    pub smt: bool,
}

impl From<cell::Resources> for MachineConfig {
    fn from(r: cell::Resources) -> Self {
        Self {
            vcpu_count: r.vcpus,
            mem_size_mib: r.memory_mib,
            smt: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn machine_config_wire_shape() {
        let json = serde_json::to_value(MachineConfig::from(cell::Resources::default())).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"vcpu_count": 2, "mem_size_mib": 2048, "smt": false})
        );
    }
}
