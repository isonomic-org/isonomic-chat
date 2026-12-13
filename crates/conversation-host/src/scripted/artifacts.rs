// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Documents a scripted call writes, kept by id as the engine keeps them:
//! each write is an `artifact` event for a new version, and the body is read
//! back with [`artifact`](crate::ConversationHost::artifact).

use super::{Inner, ScriptedHost};
use crate::{HostError, HostFuture};
use conversation_model::schema::{
    ArtifactEvent, ArtifactId, ArtifactOp, BlobId, CallId, Event, SessionId, StepId, TurnId,
};
use conversation_model::{PLACES_MEDIA_TYPE, VIEW_MEDIA_TYPE};
use futures::{FutureExt as _, future};

/// A document a scripted call writes.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptedArtifact {
    /// The artifact a new version is written for; `None` makes a new one.
    pub id: Option<ArtifactId>,
    /// Its title.
    pub title: String,
    /// The body's media type.
    pub media_type: String,
    /// The body.
    pub body: Vec<u8>,
}

impl ScriptedArtifact {
    /// A new view document.
    pub fn view(title: impl Into<String>, source: impl Into<String>) -> Self {
        Self {
            id: None,
            title: title.into(),
            media_type: VIEW_MEDIA_TYPE.into(),
            body: source.into().into_bytes(),
        }
    }

    /// New places: a GeoJSON document.
    pub fn places(title: impl Into<String>, geojson: impl Into<String>) -> Self {
        Self {
            id: None,
            title: title.into(),
            media_type: PLACES_MEDIA_TYPE.into(),
            body: geojson.into().into_bytes(),
        }
    }

    /// A new version of `id` rather than a new artifact.
    pub fn of(mut self, id: impl Into<String>) -> Self {
        self.id = Some(ArtifactId::new(id.into()));
        self
    }
}

/// One stored version's body.
#[derive(Clone, Debug)]
pub(super) struct Version {
    body: Vec<u8>,
}

impl Inner {
    /// Store a version of `artifact` and log its event in the call's turn.
    pub(super) fn write_artifact(
        &mut self,
        session: &SessionId,
        turn: &TurnId,
        step: &StepId,
        call: &CallId,
        artifact: &ScriptedArtifact,
    ) {
        let id = artifact
            .id
            .clone()
            .unwrap_or_else(|| ArtifactId::new(format!("art_{:04}", self.artifacts.len() + 1)));
        let versions = self.artifacts.entry(id.clone()).or_default();
        versions.push(Version {
            body: artifact.body.clone(),
        });
        let version = versions.len() as u32;
        let event = Event::Artifact(ArtifactEvent {
            artifact: id.clone(),
            version,
            op: if version == 1 {
                ArtifactOp::Create
            } else {
                ArtifactOp::Update
            },
            title: artifact.title.clone(),
            media_type: artifact.media_type.clone(),
            blob: BlobId::new(format!("blob_{}_{version}", id.as_str())),
            bytes: artifact.body.len() as u64,
            call: Some(call.clone()),
        });
        self.emit(session, Some(turn), Some(step), event);
    }
}

impl ScriptedHost {
    /// Refuse the next `count` reads of an artifact's body.
    pub fn refuse_artifact_reads(&self, count: usize) {
        self.inner.borrow_mut().refused_reads = count;
    }

    /// How many times an artifact's body was read.
    pub fn artifact_reads(&self) -> usize {
        self.inner.borrow().artifact_reads
    }

    pub(super) fn read_artifact(&self, artifact: &ArtifactId, version: u32) -> HostFuture<Vec<u8>> {
        let mut inner = self.inner.borrow_mut();
        inner.artifact_reads += 1;
        if inner.refused_reads > 0 {
            inner.refused_reads -= 1;
            let refused = HostError::new("disconnected", "The engine went away.");
            return future::ready(Err(refused)).boxed_local();
        }
        let found = inner
            .artifacts
            .get(artifact)
            .and_then(|versions| versions.get((version as usize).checked_sub(1)?))
            .map(|stored| stored.body.clone())
            .ok_or_else(|| HostError::new("not_found", "No such artifact version."));
        future::ready(found).boxed_local()
    }
}
