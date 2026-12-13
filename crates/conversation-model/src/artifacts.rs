// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Artifacts a turn wrote: documents the host keeps by id, one version
//! after another. A turn holds only where each one stands; its body is read
//! from the host when something draws it.

use crate::schema::{ArtifactEvent, ArtifactId, CallId};

/// The media type of a view document: drawn live in the thread.
pub const VIEW_MEDIA_TYPE: &str = "application/vnd.isonomic.view";

/// The media type of places: a GeoJSON document, drawn as a map in the
/// thread.
pub const PLACES_MEDIA_TYPE: &str = "application/geo+json";

/// The latest version of one artifact a turn wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactRef {
    /// The artifact.
    pub id: ArtifactId,
    /// Its latest version in this turn, from 1.
    pub version: u32,
    /// Its title, as of that version.
    pub title: String,
    /// The body's media type.
    pub media_type: String,
    /// The body's size in bytes.
    pub bytes: u64,
    /// The call that wrote its first version in this turn, if a call did.
    pub call: Option<CallId>,
}

impl ArtifactRef {
    /// Whether it is a view document.
    pub fn is_view(&self) -> bool {
        self.media_type == VIEW_MEDIA_TYPE
    }

    /// Whether it holds places, drawn as a map.
    pub fn is_places(&self) -> bool {
        self.media_type == PLACES_MEDIA_TYPE
    }

    /// Whether the thread draws it: a view document or places.
    pub fn is_drawn(&self) -> bool {
        self.is_view() || self.is_places()
    }
}

/// Record a version in `artifacts`: a new artifact is added, a known one
/// moves to the newer version and keeps its place. An older version than
/// the one held changes nothing. Whether anything changed.
pub(crate) fn fold(artifacts: &mut Vec<ArtifactRef>, event: &ArtifactEvent) -> bool {
    match artifacts.iter_mut().find(|a| a.id == event.artifact) {
        Some(held) if held.version >= event.version => false,
        Some(held) => {
            held.version = event.version;
            held.title = event.title.clone();
            held.media_type = event.media_type.clone();
            held.bytes = event.bytes;
            if held.call.is_none() {
                held.call = event.call.clone();
            }
            true
        }
        None => {
            artifacts.push(ArtifactRef {
                id: event.artifact.clone(),
                version: event.version,
                title: event.title.clone(),
                media_type: event.media_type.clone(),
                bytes: event.bytes,
                call: event.call.clone(),
            });
            true
        }
    }
}
