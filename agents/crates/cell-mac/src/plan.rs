// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The machine a cell becomes, as plain data. The driver builds a
//! [`MachinePlan`] from a [`CellSpec`]; a backend maps it onto the
//! virtualization framework. Nothing in a plan is secret, and a plan has no
//! network device: the cell's only way out is its wire.

use std::path::{Path, PathBuf};

use cell::{CellError, CellSpec};
use serde::{Deserialize, Serialize};

/// The guest port the worker's wire listens on (virtio socket).
pub const WIRE_PORT: u32 = 7000;

/// Longest kernel command line the guest accepts.
pub const MAX_CMDLINE: usize = 2048;

/// The kernel and initial ramdisk every cell boots, shipped with the app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootKit {
    pub kernel: PathBuf,
    pub initrd: Option<PathBuf>,
    /// Arguments every cell gets before its own (console, root device).
    pub cmdline: String,
}

impl BootKit {
    pub fn new(kernel: impl Into<PathBuf>, initrd: Option<PathBuf>) -> Self {
        Self {
            kernel: kernel.into(),
            initrd,
            cmdline: "console=hvc0 root=/dev/vda rw".into(),
        }
    }
}

/// A raw disk image attached over virtio block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Disk {
    /// The block device identifier the guest sees (`/dev/disk/by-id/virtio-<id>`).
    pub id: String,
    pub path: PathBuf,
    pub read_only: bool,
}

/// A host folder shared over virtio-fs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Share {
    pub tag: String,
    pub host_path: PathBuf,
    pub read_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachinePlan {
    pub vcpus: u8,
    pub memory_bytes: u64,
    pub kernel: PathBuf,
    pub initrd: Option<PathBuf>,
    pub cmdline: String,
    /// The root disk first, then one disk per volume.
    pub disks: Vec<Disk>,
    pub shares: Vec<Share>,
    pub wire_port: u32,
    /// Where the guest console is written, for diagnostics.
    pub console_log: PathBuf,
}

/// Paths the driver prepared for one cell.
pub struct Prepared<'a> {
    pub root_disk: &'a Path,
    /// One per `spec.volumes`, in order.
    pub volume_disks: &'a [PathBuf],
    pub console_log: &'a Path,
}

impl MachinePlan {
    pub fn build(
        spec: &CellSpec,
        boot: &BootKit,
        prepared: Prepared<'_>,
    ) -> Result<Self, CellError> {
        if prepared.volume_disks.len() != spec.volumes.len() {
            return Err(CellError::Driver("one disk per volume".into()));
        }
        let mut disks = vec![Disk {
            id: "root".into(),
            path: prepared.root_disk.to_path_buf(),
            read_only: false,
        }];
        let mut volume_args = Vec::new();
        for (i, (volume, path)) in spec.volumes.iter().zip(prepared.volume_disks).enumerate() {
            guest_path(&volume.guest_path)?;
            let id = format!("vol{i}");
            volume_args.push(format!("{id}:{}", volume.guest_path));
            disks.push(Disk {
                id,
                path: path.clone(),
                read_only: false,
            });
        }
        let mut shares = Vec::new();
        let mut mount_args = Vec::new();
        for (i, mount) in spec.mounts.iter().enumerate() {
            guest_path(&mount.guest_path)?;
            let host = Path::new(&mount.host_path);
            if !host.is_absolute() || !host.is_dir() {
                return Err(CellError::Driver(format!(
                    "linked folder {} is not a directory",
                    mount.host_path
                )));
            }
            let tag = format!("share{i}");
            let mode = if mount.read_only { "ro" } else { "rw" };
            mount_args.push(format!("{tag}:{}:{mode}", mount.guest_path));
            shares.push(Share {
                tag,
                host_path: host.to_path_buf(),
                read_only: mount.read_only,
            });
        }
        for pkg in &spec.install {
            package(pkg)?;
        }

        let mut cmdline = boot.cmdline.clone();
        cmdline.push_str(&format!(" isonomic.wire={WIRE_PORT}"));
        if !volume_args.is_empty() {
            cmdline.push_str(&format!(" isonomic.volumes={}", volume_args.join(",")));
        }
        if !mount_args.is_empty() {
            cmdline.push_str(&format!(" isonomic.mounts={}", mount_args.join(",")));
        }
        if !spec.install.is_empty() {
            // The guest's init installs these once, on first boot, and marks
            // the root disk so later boots skip it.
            cmdline.push_str(&format!(" isonomic.install={}", spec.install.join(",")));
        }
        if cmdline.len() > MAX_CMDLINE {
            return Err(CellError::Driver(
                "the boot command line is too long".into(),
            ));
        }
        if spec.resources.vcpus == 0 || spec.resources.memory_mib == 0 {
            return Err(CellError::Driver("a cell needs a CPU and memory".into()));
        }
        Ok(Self {
            vcpus: spec.resources.vcpus,
            memory_bytes: u64::from(spec.resources.memory_mib) * 1024 * 1024,
            kernel: boot.kernel.clone(),
            initrd: boot.initrd.clone(),
            cmdline,
            disks,
            shares,
            wire_port: WIRE_PORT,
            console_log: prepared.console_log.to_path_buf(),
        })
    }
}

/// A package name, optionally `=version`: letters, digits and `.+-_:~`
/// only, so nothing can break out of the command line or the guest's
/// installer invocation.
pub fn package(name: &str) -> Result<(), CellError> {
    let (pkg, version) = match name.split_once('=') {
        Some((p, v)) => (p, Some(v)),
        None => (name, None),
    };
    let ok_pkg = !pkg.is_empty()
        && pkg.len() <= 128
        && pkg.starts_with(|c: char| c.is_ascii_alphanumeric())
        && pkg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-' | '_'));
    let ok_version = version.is_none_or(|v| {
        !v.is_empty()
            && v.len() <= 64
            && v.chars().all(|c| {
                c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-' | '_' | ':' | '~')
            })
    });
    if ok_pkg && ok_version {
        Ok(())
    } else {
        Err(CellError::Driver(format!("not a package name: {name:?}")))
    }
}

/// An absolute guest path of plain segments: no `..`, no separators the
/// command line uses, no whitespace.
pub fn guest_path(path: &str) -> Result<(), CellError> {
    let ok = path.starts_with('/')
        && path.len() <= 256
        && path
            .split('/')
            .skip(1)
            .all(|s| !s.is_empty() && s != "." && s != "..")
        && path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '-' | '_'));
    if ok {
        Ok(())
    } else {
        Err(CellError::Driver(format!("not a guest path: {path:?}")))
    }
}
