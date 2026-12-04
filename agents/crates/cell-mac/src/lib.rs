// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Cells on this Mac through the system virtualization framework (W3).
//!
//! Linux guests boot with the Linux boot loader (macOS 11+); linked folders
//! are shared with virtio-fs (macOS 12+). Saving and restoring a machine's
//! state exists only on Apple silicon (macOS 14+), so `capabilities()`
//! reports snapshots there and nowhere else; on Intel Macs a cell always
//! cold-boots. The app needs the `com.apple.security.virtualization`
//! entitlement, which works with the bundle's ad hoc signature.
//!
//! [`MacDriver`] keeps the cell rules (images pinned by digest and cloned
//! per cell, sparse persistent volumes, linked folders, first-boot
//! installs, state, snapshots, the wire's launch line) and hands machines to
//! a [`Backend`]. On macOS, [`vz::VzBackend`] runs them on the framework; a
//! cell's only device out is one virtio socket port, its wire.
//!
//! Real boots are not tested here; they run on the Mac runners only.

mod driver;
pub mod plan;
pub mod store;
#[cfg(target_os = "macos")]
pub mod vz;

#[cfg(test)]
mod tests;

pub use driver::{Backend, Launch, Layout, MacDriver};
pub use plan::{BootKit, Disk, MachinePlan, Share, WIRE_PORT};
pub use store::{Fetch, ImageStore, VolumeStore};

use cell::Capabilities;

/// What this Mac can do, before any machine exists.
pub fn host_capabilities() -> Capabilities {
    Capabilities {
        snapshots: cfg!(all(target_os = "macos", target_arch = "aarch64")),
        shared_folders: cfg!(target_os = "macos"),
        persistent_volumes: cfg!(target_os = "macos"),
        x86_translation: cfg!(all(target_os = "macos", target_arch = "aarch64")),
    }
}
