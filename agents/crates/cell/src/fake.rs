// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! An in-memory driver for tests: no machine, real state rules.

use std::collections::BTreeMap;
use std::sync::Mutex;

use async_trait::async_trait;

use crate::{Capabilities, CellDriver, CellError, CellId, CellSpec, CellState, SnapshotId, Wire};

#[derive(Default)]
pub struct FakeDriver {
    cells: Mutex<BTreeMap<CellId, (CellSpec, CellState)>>,
    snapshots: Mutex<BTreeMap<String, CellSpec>>,
    next: Mutex<u64>,
}

impl FakeDriver {
    fn mint(&self, prefix: &str) -> String {
        let mut n = self.next.lock().unwrap();
        *n += 1;
        format!("{prefix}-{n}")
    }

    fn with<T>(
        &self,
        id: &CellId,
        f: impl FnOnce(&mut (CellSpec, CellState)) -> Result<T, CellError>,
    ) -> Result<T, CellError> {
        let mut cells = self.cells.lock().unwrap();
        let cell = cells
            .get_mut(id)
            .ok_or_else(|| CellError::NotFound(id.clone()))?;
        f(cell)
    }
}

#[async_trait]
impl CellDriver for FakeDriver {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            snapshots: true,
            shared_folders: true,
            persistent_volumes: true,
            x86_translation: false,
        }
    }

    async fn create(&self, spec: CellSpec) -> Result<CellId, CellError> {
        let id = CellId(self.mint("cell"));
        self.cells
            .lock()
            .unwrap()
            .insert(id.clone(), (spec, CellState::Created));
        Ok(id)
    }

    async fn start(&self, id: &CellId) -> Result<(), CellError> {
        self.with(id, |c| {
            c.1 = CellState::Running;
            Ok(())
        })
    }

    async fn attach(&self, id: &CellId, _argv: &[String]) -> Result<Wire, CellError> {
        self.with(id, |c| match c.1 {
            CellState::Running => Err(CellError::Driver("the fake driver has no wire".into())),
            other => Err(CellError::WrongState(id.clone(), other, CellState::Running)),
        })
    }

    async fn stop(&self, id: &CellId) -> Result<(), CellError> {
        self.with(id, |c| {
            c.1 = CellState::Stopped;
            Ok(())
        })
    }

    async fn state(&self, id: &CellId) -> Result<CellState, CellError> {
        self.with(id, |c| Ok(c.1))
    }

    async fn snapshot(&self, id: &CellId) -> Result<SnapshotId, CellError> {
        let spec = self.with(id, |c| Ok(c.0.clone()))?;
        let snap = self.mint("snap");
        self.snapshots.lock().unwrap().insert(snap.clone(), spec);
        Ok(SnapshotId(snap))
    }

    async fn restore(&self, snapshot: &SnapshotId) -> Result<CellId, CellError> {
        let spec = self.snapshots.lock().unwrap().get(&snapshot.0).cloned();
        let spec = spec.ok_or_else(|| CellError::Driver(format!("no snapshot {}", snapshot.0)))?;
        let id = self.create(spec).await?;
        self.start(&id).await?;
        Ok(id)
    }

    async fn remove(&self, id: &CellId) -> Result<(), CellError> {
        self.cells.lock().unwrap().remove(id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Image, Resources};

    fn spec() -> CellSpec {
        CellSpec {
            image: Image {
                name: "worker-base".into(),
                digest: "sha256:0".into(),
            },
            resources: Resources::default(),
            volumes: vec![],
            mounts: vec![],
            install: vec![],
            env: Default::default(),
        }
    }

    #[tokio::test]
    async fn lifecycle_and_snapshot() {
        let d = FakeDriver::default();
        let id = d.create(spec()).await.unwrap();
        assert_eq!(d.state(&id).await.unwrap(), CellState::Created);
        d.start(&id).await.unwrap();
        let snap = d.snapshot(&id).await.unwrap();
        d.stop(&id).await.unwrap();
        d.remove(&id).await.unwrap();
        assert_eq!(d.state(&id).await, Err(CellError::NotFound(id)));
        let back = d.restore(&snap).await.unwrap();
        assert_eq!(d.state(&back).await.unwrap(), CellState::Running);
    }
}
