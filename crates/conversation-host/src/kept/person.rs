// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the person does to an artifact: bring back an older version, or
//! write in it by hand.

use super::{
    ArtifactWrite, Artifacts, Author, BAD_INPUT, KeptArtifact, KeptVersion, fits, missing,
};
use crate::HostError;
use conversation_model::schema::SessionId;
use std::ops::Range;

/// The error code of a text written from an older reading: someone else
/// wrote meanwhile.
pub const CHANGED: &str = "changed_meanwhile";

/// What a model is told that would write over the person's changes.
pub(super) const UNSEEN: &str =
    "The person changed it by hand. Read it with read_artifact first, then keep their changes.";

impl Artifacts {
    /// Make an older version the newest again, as a new version with
    /// `note`. Answers with its number.
    pub async fn restore(&self, id: &str, version: u32, note: &str) -> Result<u32, HostError> {
        let _writing = self.0.writing.lock().await;
        let artifact = self.0.store.get(id).await?.ok_or_else(missing)?;
        let body = self.body(id, version).await?;
        let version = KeptVersion {
            version: artifact.latest + 1,
            made_by: Author::Person,
            session: None,
            turn: None,
            note: Some(note.to_owned()),
            made_at: 0,
        };
        let newest = version.version;
        let write = ArtifactWrite {
            artifact: id.to_owned(),
            write: artifact.writes + 1,
            version,
            over: false,
            body,
            call: None,
        };
        self.by_hand(id, write.write);
        self.0.store.write(write).await?;
        self.tell(id);
        Ok(newest)
    }

    /// Keep what the person wrote in an artifact that had `writes` writes
    /// when they read it, as a new version, or over `mine`, the one they
    /// began a moment ago. Refused as [`CHANGED`] when someone else wrote
    /// meanwhile. Answers with the artifact as it is now.
    pub async fn save(
        &self,
        id: &str,
        writes: u32,
        mine: Option<u32>,
        body: String,
    ) -> Result<KeptArtifact, HostError> {
        if body.trim().is_empty() {
            return Err(HostError::new(BAD_INPUT, "It can't be empty."));
        }
        fits(&body)?;
        let _writing = self.0.writing.lock().await;
        let mut artifact = self.0.store.get(id).await?.ok_or_else(missing)?;
        let read = self.0.store.read(id, artifact.latest).await?;
        let (newest, kept) = read.ok_or_else(missing)?;
        if kept == body {
            return Ok(artifact);
        }
        // An earlier try may have been written and its answer lost.
        let written = (artifact.writes, kept);
        let unheard = self.0.unheard.borrow_mut().remove(id).unwrap_or_default();
        let ours = unheard.contains(&written);
        if artifact.writes != writes && !ours {
            return Err(HostError::new(CHANGED, "It was changed meanwhile."));
        }
        let mine = ours || mine == Some(artifact.latest);
        let over = mine && newest.made_by == Author::Person && newest.note.is_none();
        artifact.latest += u32::from(!over);
        artifact.writes += 1;
        let said = body.clone();
        let write = ArtifactWrite {
            artifact: id.to_owned(),
            write: artifact.writes,
            version: KeptVersion {
                version: artifact.latest,
                made_by: Author::Person,
                session: None,
                turn: None,
                note: None,
                made_at: 0,
            },
            over,
            body,
            call: None,
        };
        self.by_hand(id, artifact.writes);
        if let Err(error) = self.0.store.write(write).await {
            let tried = unheard.into_iter().chain([(artifact.writes, said)]);
            let mut unheard = self.0.unheard.borrow_mut();
            unheard.insert(id.to_owned(), tried.collect());
            return Err(error);
        }
        self.tell(id);
        Ok(artifact)
    }

    fn by_hand(&self, id: &str, write: u32) {
        self.0.by_hand.borrow_mut().insert(id.to_owned(), write);
    }

    /// Whether a session knows what the person wrote last: it has read all
    /// of it, or of a version after it.
    pub(super) async fn has_seen(
        &self,
        session: &SessionId,
        artifact: &KeptArtifact,
    ) -> Result<bool, HostError> {
        let id = &artifact.id;
        let versions = self.0.store.versions(id).await?;
        let by_hand = versions.iter().rev().find(|v| v.made_by == Author::Person);
        let Some(by_hand) = by_hand.map(|version| version.version) else {
            return Ok(true);
        };
        let seen = self.0.seen.borrow();
        let Some(seen) = seen.get(&(session.clone(), id.clone())) else {
            return Ok(false);
        };
        let since = match by_hand == artifact.latest {
            true => {
                self.by_hand(id, artifact.writes);
                artifact.writes
            }
            // Written elsewhere: whether since the reading is not known.
            false => self.0.by_hand.borrow().get(id).copied().unwrap_or(u32::MAX),
        };
        let after = seen.version > by_hand;
        Ok(seen.all && (after || (seen.version == by_hand && seen.writes >= since)))
    }

    /// A session read a part of a version, `all` bytes long.
    pub(super) fn saw(
        &self,
        session: &SessionId,
        artifact: &KeptArtifact,
        version: u32,
        part: Range<usize>,
        all: usize,
    ) {
        let mut seen = self.0.seen.borrow_mut();
        let seen = seen.entry((session.clone(), artifact.id.clone()));
        let seen = seen.or_default();
        let writes = artifact.writes;
        if (seen.version, seen.writes) != (version, writes) {
            // An older one read again takes nothing away.
            if version < seen.version {
                return;
            }
            *seen = Seen {
                version,
                writes,
                ..Seen::default()
            };
        }
        if part.start <= seen.to {
            seen.to = seen.to.max(part.end);
            seen.all |= seen.to == all;
        }
    }
}

/// What a session read of an artifact.
#[derive(Default)]
pub(super) struct Seen {
    version: u32,
    /// How many writes the artifact had then.
    writes: u32,
    /// Up to where, from the start on.
    to: usize,
    /// It read all of it.
    all: bool,
}
