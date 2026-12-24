// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Artifacts in memory, for tests and the dev window.

use super::{ArtifactStore, ArtifactWrite, KeptArtifact, KeptVersion, missing};
use crate::{HostError, HostFuture};
use futures::FutureExt as _;
use std::cell::RefCell;
use std::collections::BTreeMap;

struct Kept {
    artifact: KeptArtifact,
    versions: Vec<(KeptVersion, String)>,
}

/// A store in memory.
#[derive(Default)]
pub struct MemoryArtifacts {
    kept: RefCell<BTreeMap<String, Kept>>,
    /// The artifact and version each call wrote.
    calls: RefCell<BTreeMap<String, (String, u32)>>,
    failing: RefCell<Option<HostError>>,
}

impl MemoryArtifacts {
    /// Fail everything asked with `error`, or answer again with `None`.
    pub fn fail(&self, error: Option<HostError>) {
        *self.failing.borrow_mut() = error;
    }

    /// The ids of those kept.
    pub fn ids(&self) -> Vec<String> {
        self.kept.borrow().keys().cloned().collect()
    }

    fn answer<T: 'static>(
        &self,
        answer: impl FnOnce(&BTreeMap<String, Kept>) -> T,
    ) -> HostFuture<T> {
        let answer = match self.failing.borrow().clone() {
            Some(error) => Err(error),
            None => Ok(answer(&self.kept.borrow())),
        };
        futures::future::ready(answer).boxed_local()
    }

    fn keep(&self, new: Option<KeptArtifact>, write: ArtifactWrite) -> Result<(), HostError> {
        if let Some(error) = self.failing.borrow().clone() {
            return Err(error);
        }
        let taken = || HostError::new("conflict", "That write is there already.");
        let mut calls = self.calls.borrow_mut();
        if write
            .call
            .as_ref()
            .is_some_and(|call| calls.contains_key(call))
        {
            return Err(taken());
        }
        let mut all = self.kept.borrow_mut();
        let version = write.version.version;
        match new {
            Some(artifact) => {
                let versions = vec![(write.version, write.body)];
                all.insert(write.artifact.clone(), Kept { artifact, versions });
            }
            None => {
                let kept = all.get_mut(&write.artifact).ok_or_else(missing)?;
                if write.write != kept.artifact.writes + 1 {
                    return Err(taken());
                }
                if write.over {
                    kept.versions.retain(|(v, _)| v.version != version);
                }
                kept.versions.push((write.version, write.body));
                kept.artifact.latest = version;
                kept.artifact.writes = write.write;
            }
        }
        if let Some(call) = write.call {
            calls.insert(call, (write.artifact, version));
        }
        Ok(())
    }
}

impl ArtifactStore for MemoryArtifacts {
    fn get(&self, id: &str) -> HostFuture<Option<KeptArtifact>> {
        self.answer(|all| all.get(id).map(|kept| kept.artifact.clone()))
    }

    fn read(&self, id: &str, version: u32) -> HostFuture<Option<(KeptVersion, String)>> {
        self.answer(|all| {
            let versions = &all.get(id)?.versions;
            versions.iter().find(|(v, _)| v.version == version).cloned()
        })
    }

    fn versions(&self, id: &str) -> HostFuture<Vec<KeptVersion>> {
        self.answer(|all| {
            let versions = all.get(id).map(|kept| kept.versions.as_slice());
            let versions = versions.unwrap_or_default().iter();
            versions.map(|(version, _)| version.clone()).collect()
        })
    }

    fn written(&self, call: &str) -> HostFuture<Option<(KeptArtifact, u32)>> {
        let wrote = self.calls.borrow().get(call).cloned();
        self.answer(|all| {
            let (id, version) = wrote?;
            Some((all.get(&id)?.artifact.clone(), version))
        })
    }

    fn make(&self, artifact: KeptArtifact, write: ArtifactWrite) -> HostFuture<()> {
        futures::future::ready(self.keep(Some(artifact), write)).boxed_local()
    }

    fn write(&self, write: ArtifactWrite) -> HostFuture<()> {
        futures::future::ready(self.keep(None, write)).boxed_local()
    }
}
