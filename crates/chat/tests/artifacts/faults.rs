// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A store whose answers come late or never, though what it was given is
//! written.

use conversation_host::kept::{
    ArtifactStore, ArtifactWrite, KeptArtifact, KeptVersion, ListedArtifact,
};
use conversation_host::unsent::UnsentStore;
use conversation_host::{HostError, HostFuture};
use futures::FutureExt as _;
use futures::channel::oneshot;
use isonomic_chat::settings::GeneralSettings;
use isonomic_chat::store::projects::ProjectStore;
use isonomic_chat::store::{MemoryStore, Store, StoreFuture};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

#[derive(Default)]
pub struct Faulty {
    kept: MemoryStore,
    faults: Rc<Faults>,
}

#[derive(Default)]
pub struct Faults {
    /// The next write's answer is lost.
    pub lose: Cell<bool>,
    /// The next write's answer waits for `release`.
    pub hold: Cell<bool>,
    held: RefCell<Option<oneshot::Sender<()>>>,
}

impl Faults {
    pub fn release(&self) {
        let held = self.held.take().expect("a write waits");
        held.send(()).expect("someone listens");
    }
}

impl Faulty {
    pub fn faults(&self) -> Rc<Faults> {
        self.faults.clone()
    }
}

struct Artifacts(Rc<dyn ArtifactStore>, Rc<Faults>);

impl ArtifactStore for Artifacts {
    fn all(&self) -> HostFuture<Vec<ListedArtifact>> {
        self.0.all()
    }
    fn rename(&self, id: &str, title: &str) -> HostFuture<()> {
        self.0.rename(id, title)
    }
    fn trash(&self, id: &str, trashed: bool) -> HostFuture<()> {
        self.0.trash(id, trashed)
    }
    fn delete(&self, id: &str) -> HostFuture<()> {
        self.0.delete(id)
    }
    fn get(&self, id: &str) -> HostFuture<Option<KeptArtifact>> {
        self.0.get(id)
    }
    fn read(&self, id: &str, version: u32) -> HostFuture<Option<(KeptVersion, String)>> {
        self.0.read(id, version)
    }
    fn versions(&self, id: &str) -> HostFuture<Vec<KeptVersion>> {
        self.0.versions(id)
    }
    fn written(&self, call: &str) -> HostFuture<Option<(KeptArtifact, u32)>> {
        self.0.written(call)
    }
    fn make(&self, artifact: KeptArtifact, write: ArtifactWrite) -> HostFuture<()> {
        self.0.make(artifact, write)
    }
    fn write(&self, write: ArtifactWrite) -> HostFuture<()> {
        let (written, faults) = (self.0.write(write), self.1.clone());
        async move {
            written.await?;
            if faults.lose.take() {
                return Err(HostError::new("disconnected", "Away."));
            }
            if faults.hold.take() {
                let (release, released) = oneshot::channel();
                faults.held.replace(Some(release));
                let _ = released.await;
            }
            Ok(())
        }
        .boxed_local()
    }
}

impl Store for Faulty {
    fn texts(&self) -> Rc<dyn conversation_host::found::TextStore> {
        self.kept.texts()
    }

    fn pins(&self) -> StoreFuture<Vec<String>> {
        self.kept.pins()
    }
    fn set_pinned(&self, session: &str, pinned: bool) -> StoreFuture<()> {
        self.kept.set_pinned(session, pinned)
    }
    fn clear_pins(&self) -> StoreFuture<()> {
        self.kept.clear_pins()
    }
    fn archived(&self) -> StoreFuture<Vec<String>> {
        self.kept.archived()
    }
    fn set_archived(&self, session: &str, archived: bool) -> StoreFuture<()> {
        self.kept.set_archived(session, archived)
    }
    fn settings(&self) -> StoreFuture<GeneralSettings> {
        self.kept.settings()
    }
    fn save_settings(&self, settings: &GeneralSettings) -> StoreFuture<()> {
        self.kept.save_settings(settings)
    }
    fn artifacts(&self) -> Rc<dyn ArtifactStore> {
        Rc::new(Artifacts(self.kept.artifacts(), self.faults.clone()))
    }
    fn projects(&self) -> Rc<dyn ProjectStore> {
        self.kept.projects()
    }
    fn unsent(&self) -> Rc<dyn UnsentStore> {
        self.kept.unsent()
    }
}
