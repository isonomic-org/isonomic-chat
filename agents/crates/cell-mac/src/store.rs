// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Images and volumes on disk.
//!
//! Images are raw root disks pinned by digest: fetched once, verified,
//! renamed into place, then cloned per cell. `std::fs::copy` clones the file
//! on APFS, so a clone costs no space until the cell writes to it. Volumes
//! are sparse files that outlive their cells.

use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use cell::{CellError, Image, Volume};
use sha2::{Digest, Sha256};

/// Downloads an image to a local file. The store verifies the digest; a
/// fetcher only moves bytes.
#[async_trait]
pub trait Fetch: Send + Sync {
    async fn fetch(&self, image: &Image, dest: &Path) -> Result<(), CellError>;
}

fn io(context: &str, e: std::io::Error) -> CellError {
    CellError::Driver(format!("{context}: {e}"))
}

/// The hex part of a `sha256:<64 hex>` digest.
pub fn digest_hex(digest: &str) -> Result<&str, CellError> {
    digest
        .strip_prefix("sha256:")
        .filter(|h| h.len() == 64 && h.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')))
        .ok_or_else(|| CellError::Driver(format!("not a sha256 digest: {digest:?}")))
}

/// The sha256 of a file, in lower-case hex.
pub fn sha256_file(path: &Path) -> Result<String, CellError> {
    let mut file = File::open(path).map_err(|e| io("open image", e))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf).map_err(|e| io("read image", e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

pub struct ImageStore {
    root: PathBuf,
    fetch: Arc<dyn Fetch>,
}

impl ImageStore {
    pub fn new(root: impl Into<PathBuf>, fetch: Arc<dyn Fetch>) -> Self {
        Self {
            root: root.into(),
            fetch,
        }
    }

    /// The verified image on disk, fetching it first if needed.
    pub async fn ensure(&self, image: &Image) -> Result<PathBuf, CellError> {
        let hex = digest_hex(&image.digest)?.to_owned();
        let path = self.root.join(format!("{hex}.img"));
        if path.is_file() {
            return Ok(path);
        }
        fs::create_dir_all(&self.root).map_err(|e| io("image store", e))?;
        let partial = self.root.join(format!("{hex}.partial"));
        let _ = fs::remove_file(&partial);
        if let Err(e) = self.fetch.fetch(image, &partial).await {
            let _ = fs::remove_file(&partial);
            return Err(e);
        }
        let check = partial.clone();
        let got = tokio::task::spawn_blocking(move || sha256_file(&check))
            .await
            .map_err(|e| CellError::Driver(format!("hashing failed: {e}")))??;
        if got != hex {
            let _ = fs::remove_file(&partial);
            return Err(CellError::MissingImage(format!(
                "{} (digest mismatch)",
                image.name
            )));
        }
        fs::rename(&partial, &path).map_err(|e| io("image store", e))?;
        Ok(path)
    }

    /// A private copy of an image for one cell (copy-on-write on APFS).
    pub async fn clone_to(&self, image: &Path, dest: &Path) -> Result<(), CellError> {
        let (from, to) = (image.to_path_buf(), dest.to_path_buf());
        tokio::task::spawn_blocking(move || fs::copy(from, to))
            .await
            .map_err(|e| CellError::Driver(format!("clone failed: {e}")))?
            .map_err(|e| io("clone image", e))?;
        Ok(())
    }
}

pub struct VolumeStore {
    root: PathBuf,
}

impl VolumeStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The volume's disk, created sparse or grown to its size. Never
    /// shrinks: a smaller size keeps the existing data.
    pub fn ensure(&self, volume: &Volume) -> Result<PathBuf, CellError> {
        let ok = !volume.name.is_empty()
            && volume.name.len() <= 64
            && volume
                .name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
        if !ok {
            return Err(CellError::Driver(format!(
                "not a volume name: {:?}",
                volume.name
            )));
        }
        if volume.size_mib == 0 {
            return Err(CellError::Driver("a volume needs a size".into()));
        }
        fs::create_dir_all(&self.root).map_err(|e| io("volume store", e))?;
        let path = self.root.join(format!("{}.img", volume.name));
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(|e| io("open volume", e))?;
        let want = volume.size_mib * 1024 * 1024;
        let have = file.metadata().map_err(|e| io("volume", e))?.len();
        if have < want {
            file.set_len(want).map_err(|e| io("size volume", e))?;
        }
        Ok(path)
    }
}
