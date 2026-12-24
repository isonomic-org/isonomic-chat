// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Artifacts in memory, for tests and the dev window.

use super::{
    ArtifactStore, ArtifactWrite, KeptArtifact, KeptVersion, ListedArtifact, PREVIEW, missing,
};
use crate::{HostError, HostFuture};
use futures::FutureExt as _;
use std::cell::{Cell, RefCell};
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::time::UNIX_EPOCH;

struct Kept {
    artifact: KeptArtifact,
    versions: Vec<(KeptVersion, String)>,
    /// When it was last changed, and after how many other changes.
    changed: (u64, usize),
}

/// A store in memory.
#[derive(Default)]
pub struct MemoryArtifacts {
    kept: RefCell<BTreeMap<String, Kept>>,
    /// The artifact and version each call wrote.
    calls: RefCell<BTreeMap<String, (String, u32)>>,
    failing: RefCell<Option<HostError>>,
    changes: Cell<usize>,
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

    /// The moment of a change made now.
    fn now(&self) -> (u64, usize) {
        self.changes.set(self.changes.get() + 1);
        let now = UNIX_EPOCH.elapsed().unwrap_or_default().as_millis();
        (now.try_into().unwrap_or(u64::MAX), self.changes.get())
    }

    /// Change one that is there; one that is not is nothing to change.
    fn with(&self, id: &str, change: impl FnOnce(&mut Kept)) -> HostFuture<()> {
        let done = match self.failing.borrow().clone() {
            Some(error) => Err(error),
            None => {
                if let Some(kept) = self.kept.borrow_mut().get_mut(id) {
                    change(kept);
                }
                Ok(())
            }
        };
        futures::future::ready(done).boxed_local()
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
                let kept = Kept {
                    artifact,
                    versions,
                    changed: self.now(),
                };
                all.insert(write.artifact.clone(), kept);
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
                kept.changed = self.now();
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

    fn all(&self) -> HostFuture<Vec<ListedArtifact>> {
        self.answer(|all| {
            let mut all: Vec<&Kept> = all.values().collect();
            all.sort_by_key(|kept| Reverse(kept.changed));
            let listed = all.into_iter().map(|kept| {
                let latest = kept.artifact.latest;
                let newest = kept.versions.iter().find(|(v, _)| v.version == latest);
                ListedArtifact {
                    artifact: kept.artifact.clone(),
                    preview: newest.map_or_else(String::new, |(_, body)| {
                        body.chars().take(PREVIEW).collect()
                    }),
                    changed_at: kept.changed.0,
                }
            });
            listed.collect()
        })
    }

    fn rename(&self, id: &str, title: &str) -> HostFuture<()> {
        let now = self.now();
        self.with(id, |kept| {
            kept.artifact.title = title.to_owned();
            kept.changed = now;
        })
    }

    fn trash(&self, id: &str, trashed: bool) -> HostFuture<()> {
        self.with(id, |kept| {
            kept.artifact.trashed = trashed;
            kept.artifact.writes += 1;
        })
    }

    fn delete(&self, id: &str) -> HostFuture<()> {
        if let Some(error) = self.failing.borrow().clone() {
            return futures::future::ready(Err(error)).boxed_local();
        }
        let mut all = self.kept.borrow_mut();
        if all.get(id).is_some_and(|kept| kept.artifact.trashed) {
            all.remove(id);
            self.calls.borrow_mut().retain(|_, (of, _)| of != id);
        }
        futures::future::ready(Ok(())).boxed_local()
    }
}
