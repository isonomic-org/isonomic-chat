// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! [`MacDriver`]: the cell rules (images, volumes, state, snapshots, the
//! wire's launch line) over a [`Backend`] that runs the machines.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use cell::{Capabilities, CellDriver, CellError, CellId, CellSpec, CellState, SnapshotId, Wire};
use serde::Serialize;
use tokio::io::AsyncWriteExt;

use crate::plan::{BootKit, MachinePlan, Prepared};
use crate::store::{Fetch, ImageStore, VolumeStore};

/// Runs machines. Every method is called with the driver's state rules
/// already checked, so a backend only does the work.
#[async_trait]
pub trait Backend: Send + Sync {
    fn capabilities(&self) -> Capabilities;
    /// Make the machine from its plan; it is not running yet.
    async fn create(&self, id: &CellId, plan: &MachinePlan) -> Result<(), CellError>;
    async fn start(&self, id: &CellId) -> Result<(), CellError>;
    async fn stop(&self, id: &CellId) -> Result<(), CellError>;
    /// Pause and write the machine state to `path`. The machine stays
    /// paused until [`Backend::resume`], so its disk can be cloned to match.
    async fn save(&self, id: &CellId, path: &std::path::Path) -> Result<(), CellError>;
    /// Continue a machine paused by [`Backend::save`].
    async fn resume(&self, id: &CellId) -> Result<(), CellError>;
    /// Load the state at `path` into a created machine and run it.
    async fn restore(&self, id: &CellId, path: &std::path::Path) -> Result<(), CellError>;
    /// Open a stream to `port` on the guest's virtio socket.
    async fn connect(&self, id: &CellId, port: u32) -> Result<Wire, CellError>;
    /// Stop if needed and forget the machine. Unknown ids are fine.
    async fn destroy(&self, id: &CellId) -> Result<(), CellError>;
}

/// The first line on a fresh wire: what the guest's init runs as the
/// worker. Its stdio is the rest of the stream.
#[derive(Debug, Serialize)]
pub struct Launch<'a> {
    pub argv: &'a [String],
    pub env: &'a BTreeMap<String, String>,
}

/// Where a driver keeps its files (the Capsule directory, in the engine).
#[derive(Debug, Clone)]
pub struct Layout {
    pub images: PathBuf,
    pub volumes: PathBuf,
    pub cells: PathBuf,
    pub snapshots: PathBuf,
}

impl Layout {
    pub fn under(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self {
            images: root.join("images"),
            volumes: root.join("volumes"),
            cells: root.join("cells"),
            snapshots: root.join("snapshots"),
        }
    }
}

struct Entry {
    spec: CellSpec,
    state: CellState,
    plan: MachinePlan,
}

pub struct MacDriver {
    backend: Arc<dyn Backend>,
    boot: BootKit,
    images: ImageStore,
    volumes: VolumeStore,
    layout: Layout,
    cells: Mutex<BTreeMap<CellId, Entry>>,
    next: AtomicU64,
}

/// An id the driver minted: safe to use as a directory name.
fn plain(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn io(context: &str, e: std::io::Error) -> CellError {
    CellError::Driver(format!("{context}: {e}"))
}

impl MacDriver {
    pub fn new(
        backend: Arc<dyn Backend>,
        boot: BootKit,
        layout: Layout,
        fetch: Arc<dyn Fetch>,
    ) -> Self {
        Self {
            backend,
            boot,
            images: ImageStore::new(layout.images.clone(), fetch),
            volumes: VolumeStore::new(layout.volumes.clone()),
            layout,
            cells: Mutex::new(BTreeMap::new()),
            next: AtomicU64::new(0),
        }
    }

    fn mint(&self, prefix: &str) -> String {
        let n = self.next.fetch_add(1, Ordering::Relaxed);
        let t = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or_default();
        format!("{prefix}-{t:x}-{n}")
    }

    fn get<T>(&self, id: &CellId, f: impl FnOnce(&Entry) -> T) -> Result<T, CellError> {
        let cells = self.cells.lock().unwrap();
        cells
            .get(id)
            .map(f)
            .ok_or_else(|| CellError::NotFound(id.clone()))
    }

    fn set(&self, id: &CellId, state: CellState) {
        if let Some(e) = self.cells.lock().unwrap().get_mut(id) {
            e.state = state;
        }
    }

    /// Volumes, the cell directory and the plan, around a root disk the
    /// caller puts in place.
    fn prepare(&self, id: &CellId, spec: &CellSpec) -> Result<(PathBuf, MachinePlan), CellError> {
        let volume_disks = spec
            .volumes
            .iter()
            .map(|v| self.volumes.ensure(v))
            .collect::<Result<Vec<_>, _>>()?;
        let dir = self.layout.cells.join(&id.0);
        fs::create_dir_all(&dir).map_err(|e| io("cell directory", e))?;
        let root_disk = dir.join("root.img");
        let plan = MachinePlan::build(
            spec,
            &self.boot,
            Prepared {
                root_disk: &root_disk,
                volume_disks: &volume_disks,
                console_log: &dir.join("console.log"),
            },
        )?;
        Ok((root_disk, plan))
    }

    async fn make(
        &self,
        id: CellId,
        spec: CellSpec,
        plan: MachinePlan,
    ) -> Result<CellId, CellError> {
        if let Err(e) = self.backend.create(&id, &plan).await {
            let _ = fs::remove_dir_all(self.layout.cells.join(&id.0));
            return Err(e);
        }
        self.cells.lock().unwrap().insert(
            id.clone(),
            Entry {
                spec,
                state: CellState::Created,
                plan,
            },
        );
        Ok(id)
    }

    /// The plan a cell was made from.
    pub fn plan(&self, id: &CellId) -> Result<MachinePlan, CellError> {
        self.get(id, |e| e.plan.clone())
    }
}

#[async_trait]
impl CellDriver for MacDriver {
    fn capabilities(&self) -> Capabilities {
        self.backend.capabilities()
    }

    async fn create(&self, spec: CellSpec) -> Result<CellId, CellError> {
        let id = CellId(self.mint("cell"));
        // Check the spec before fetching anything.
        let (root_disk, plan) = self.prepare(&id, &spec)?;
        let image = match self.images.ensure(&spec.image).await {
            Ok(image) => image,
            Err(e) => {
                let _ = fs::remove_dir_all(self.layout.cells.join(&id.0));
                return Err(e);
            }
        };
        self.images.clone_to(&image, &root_disk).await?;
        self.make(id, spec, plan).await
    }

    async fn start(&self, id: &CellId) -> Result<(), CellError> {
        match self.get(id, |e| e.state)? {
            CellState::Running => Ok(()),
            CellState::Created | CellState::Stopped => {
                self.backend.start(id).await?;
                self.set(id, CellState::Running);
                Ok(())
            }
        }
    }

    async fn attach(&self, id: &CellId, argv: &[String]) -> Result<Wire, CellError> {
        let (state, port, env) =
            self.get(id, |e| (e.state, e.plan.wire_port, e.spec.env.clone()))?;
        if state != CellState::Running {
            return Err(CellError::WrongState(id.clone(), state, CellState::Running));
        }
        if argv.is_empty() {
            return Err(CellError::Driver("nothing to run".into()));
        }
        let mut wire = self.backend.connect(id, port).await?;
        let mut line = serde_json::to_vec(&Launch { argv, env: &env })
            .map_err(|e| CellError::Driver(e.to_string()))?;
        line.push(b'\n');
        wire.to_cell
            .write_all(&line)
            .await
            .map_err(|e| io("launch the worker", e))?;
        wire.to_cell
            .flush()
            .await
            .map_err(|e| io("launch the worker", e))?;
        Ok(wire)
    }

    async fn stop(&self, id: &CellId) -> Result<(), CellError> {
        match self.get(id, |e| e.state)? {
            CellState::Running => {
                self.backend.stop(id).await?;
                self.set(id, CellState::Stopped);
                Ok(())
            }
            CellState::Created | CellState::Stopped => Ok(()),
        }
    }

    async fn state(&self, id: &CellId) -> Result<CellState, CellError> {
        self.get(id, |e| e.state)
    }

    async fn snapshot(&self, id: &CellId) -> Result<SnapshotId, CellError> {
        if !self.capabilities().snapshots {
            return Err(CellError::Unsupported(
                "snapshots need Apple silicon and macOS 14".into(),
            ));
        }
        let (state, spec, root) = self.get(id, |e| {
            (e.state, e.spec.clone(), e.plan.disks[0].path.clone())
        })?;
        if state != CellState::Running {
            return Err(CellError::WrongState(id.clone(), state, CellState::Running));
        }
        let snap = self.mint("snap");
        let dir = self.layout.snapshots.join(&snap);
        fs::create_dir_all(&dir).map_err(|e| io("snapshot directory", e))?;
        let result = async {
            self.backend.save(id, &dir.join("machine.state")).await?;
            // Paused: the disk clone matches the saved memory.
            let cloned = self.images.clone_to(&root, &dir.join("root.img")).await;
            self.backend.resume(id).await?;
            cloned?;
            let json = serde_json::to_vec(&spec).map_err(|e| CellError::Driver(e.to_string()))?;
            fs::write(dir.join("spec.json"), json).map_err(|e| io("snapshot spec", e))
        }
        .await;
        if let Err(e) = result {
            let _ = fs::remove_dir_all(&dir);
            return Err(e);
        }
        Ok(SnapshotId(snap))
    }

    async fn restore(&self, snapshot: &SnapshotId) -> Result<CellId, CellError> {
        if !self.capabilities().snapshots {
            return Err(CellError::Unsupported(
                "snapshots need Apple silicon and macOS 14".into(),
            ));
        }
        let ok = plain(&snapshot.0);
        let dir = self.layout.snapshots.join(&snapshot.0);
        let spec = fs::read(dir.join("spec.json"))
            .ok()
            .filter(|_| ok)
            .and_then(|b| serde_json::from_slice::<CellSpec>(&b).ok())
            .ok_or_else(|| CellError::Driver(format!("no snapshot {}", snapshot.0)))?;
        let id = CellId(self.mint("cell"));
        let (root_disk, plan) = self.prepare(&id, &spec)?;
        self.images
            .clone_to(&dir.join("root.img"), &root_disk)
            .await?;
        let id = self.make(id, spec, plan).await?;
        if let Err(e) = self.backend.restore(&id, &dir.join("machine.state")).await {
            let _ = self.remove(&id).await;
            return Err(e);
        }
        self.set(&id, CellState::Running);
        Ok(id)
    }

    async fn remove(&self, id: &CellId) -> Result<(), CellError> {
        self.backend.destroy(id).await?;
        self.cells.lock().unwrap().remove(id);
        let dir = self.layout.cells.join(&id.0);
        if plain(&id.0) && dir.exists() {
            fs::remove_dir_all(&dir).map_err(|e| io("remove cell", e))?;
        }
        Ok(())
    }
}
