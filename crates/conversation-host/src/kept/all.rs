// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! All the artifacts at once, for a page of them, and what the person does
//! with a whole one there: rename it, copy it, put it in the trash and take
//! it out again, delete it for good.
//!
//! One in the trash keeps everything it has. A model can no longer read or
//! change it.

use super::{
    ArtifactWrite, Artifacts, Author, BAD_INPUT, KeptArtifact, KeptVersion, TITLE_LIMIT, missing,
    new_id,
};
use crate::{HostError, HostFuture};

/// How many characters of its newest text a listed artifact has.
pub const PREVIEW: usize = 600;

/// What a model is told that asks for one in the trash.
pub(super) const TRASHED: &str = "The person put it in the trash.";

/// One of all the artifacts, with how its newest text begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedArtifact {
    /// It.
    pub artifact: KeptArtifact,
    /// The first [`PREVIEW`] characters of its newest text.
    pub preview: String,
    /// When it was last changed, in milliseconds since the epoch.
    pub changed_at: u64,
}

/// A title as it is kept: `None` when nothing is left of it.
fn titled(title: &str) -> Option<String> {
    let title: String = title.replace('\0', "").trim().to_owned();
    let title: String = title.chars().take(TITLE_LIMIT).collect();
    (!title.is_empty()).then_some(title)
}

impl Artifacts {
    /// All of them, those in the trash too, the last changed first.
    pub fn all(&self) -> HostFuture<Vec<ListedArtifact>> {
        self.0.store.all()
    }

    /// Give one another title. Its versions stay as they are.
    pub async fn rename(&self, id: &str, title: &str) -> Result<(), HostError> {
        let title = titled(title);
        let title = title.ok_or_else(|| HostError::new(BAD_INPUT, "It needs a title."))?;
        let _writing = self.0.writing.lock().await;
        self.0.store.rename(id, &title).await?;
        self.tell(id);
        Ok(())
    }

    /// Make a new one, called `title`, of the newest version of another. It
    /// is the person's own, made in the same session. Answers with it.
    pub async fn duplicate(&self, id: &str, title: &str) -> Result<KeptArtifact, HostError> {
        let _writing = self.0.writing.lock().await;
        let from = self.0.store.get(id).await?.ok_or_else(missing)?;
        let body = self.body(id, from.latest).await?;
        let copy = KeptArtifact {
            id: new_id(),
            title: titled(title).unwrap_or_else(|| from.title.clone()),
            latest: 1,
            writes: 1,
            trashed: false,
            ..from
        };
        let write = ArtifactWrite {
            artifact: copy.id.clone(),
            write: 1,
            version: KeptVersion {
                version: 1,
                made_by: Author::Person,
                session: None,
                turn: None,
                note: None,
                made_at: 0,
            },
            over: false,
            body,
            call: None,
        };
        self.0.store.make(copy.clone(), write).await?;
        self.tell(&copy.id);
        Ok(copy)
    }

    /// Put one in the trash, or take it out again. Someone who read it
    /// before cannot write in it any more without reading it again.
    pub async fn trash(&self, id: &str, trashed: bool) -> Result<(), HostError> {
        let _writing = self.0.writing.lock().await;
        // Another window may take the same number of a write: once more.
        if self.0.store.trash(id, trashed).await.is_err() {
            self.0.store.trash(id, trashed).await?;
        }
        self.tell(id);
        Ok(())
    }

    /// Delete one that is in the trash, with every version it had. Nothing
    /// is left to bring back. One that was taken out meanwhile stays.
    pub async fn delete(&self, id: &str) -> Result<(), HostError> {
        let _writing = self.0.writing.lock().await;
        self.0.store.delete(id).await?;
        self.0.seen.borrow_mut().retain(|(_, of), _| of != id);
        self.0.by_hand.borrow_mut().remove(id);
        self.0.unheard.borrow_mut().remove(id);
        self.tell(id);
        Ok(())
    }
}
