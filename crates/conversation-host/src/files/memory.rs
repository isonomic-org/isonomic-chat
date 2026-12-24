// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Files in memory, for tests and an app with no engine.

use super::FileStore;
use crate::{HostError, HostFuture};
use conversation_model::schema::BlobId;
use futures::FutureExt as _;
use futures::channel::oneshot;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Default)]
struct Inner {
    files: BTreeMap<String, (String, Vec<u8>)>,
    next: u64,
    refuse: Option<HostError>,
    /// Whether answers wait for `release`, and those waiting.
    holds: bool,
    held: Vec<oneshot::Sender<()>>,
}

/// A [`FileStore`] that forgets with the process.
#[derive(Clone, Default)]
pub struct MemoryFiles(Rc<RefCell<Inner>>);

impl MemoryFiles {
    /// An empty store.
    pub fn new() -> Self {
        Self::default()
    }

    /// The media type and size of each file kept.
    pub fn kept(&self) -> Vec<(String, usize)> {
        let inner = self.0.borrow();
        let files = inner.files.values();
        files.map(|(kind, b)| (kind.clone(), b.len())).collect()
    }

    /// Refuse the next file with this error.
    pub fn refuse(&self, error: HostError) {
        self.0.borrow_mut().refuse = Some(error);
    }

    /// Answer no `put` until [`Self::release`].
    pub fn hold(&self) {
        self.0.borrow_mut().holds = true;
    }

    /// Answer every `put` that waits, and later ones at once.
    pub fn release(&self) {
        let held = {
            let mut inner = self.0.borrow_mut();
            inner.holds = false;
            std::mem::take(&mut inner.held)
        };
        for gate in held {
            let _ = gate.send(());
        }
    }
}

impl FileStore for MemoryFiles {
    fn get(&self, file: &BlobId) -> HostFuture<Vec<u8>> {
        let inner = self.0.borrow();
        let found = inner.files.get(file.as_str());
        let found = found.map(|(_, bytes)| bytes.clone());
        let gone = || HostError::new("not_found", "This file is not kept any more.");
        futures::future::ready(found.ok_or_else(gone)).boxed_local()
    }

    fn put(&self, media_type: &str, bytes: Vec<u8>) -> HostFuture<BlobId> {
        let (store, media_type) = (self.0.clone(), media_type.to_owned());
        async move {
            let gate = {
                let mut inner = store.borrow_mut();
                inner.holds.then(|| {
                    let (gate, open) = oneshot::channel();
                    inner.held.push(gate);
                    open
                })
            };
            if let Some(gate) = gate {
                let _ = gate.await;
            }
            let mut inner = store.borrow_mut();
            if let Some(error) = inner.refuse.take() {
                return Err(error);
            }
            inner.next += 1;
            let id = format!("file-{}", inner.next);
            inner.files.insert(id.clone(), (media_type, bytes));
            Ok(BlobId::new(id))
        }
        .boxed_local()
    }

    fn delete(&self, file: &BlobId) -> HostFuture<()> {
        self.0.borrow_mut().files.remove(file.as_str());
        futures::future::ready(Ok(())).boxed_local()
    }
}
