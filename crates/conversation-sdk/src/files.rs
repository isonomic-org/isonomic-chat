// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The files of an app's messages, kept in the app's own blobs.

use conversation_host::{FileStore, HostFuture};
use conversation_model::schema::BlobId;
use futures::FutureExt as _;
use isonomic_client::Blobs;

use crate::host_error;

/// Keeps files with the engine. The app's manifest asks for `blobs`.
pub struct SdkFiles(Blobs);

impl SdkFiles {
    /// Files in the blobs of the app's scoped client.
    pub fn new(blobs: Blobs) -> Self {
        Self(blobs)
    }
}

impl FileStore for SdkFiles {
    fn get(&self, file: &BlobId) -> HostFuture<Vec<u8>> {
        let (blobs, file) = (self.0.clone(), file.clone());
        let read = async move { blobs.get(file.as_str()).await };
        read.map(|read| read.map(|(_, bytes)| bytes).map_err(host_error))
            .boxed_local()
    }

    fn put(&self, media_type: &str, bytes: Vec<u8>) -> HostFuture<BlobId> {
        let (blobs, media_type) = (self.0.clone(), media_type.to_owned());
        async move {
            let kept = blobs.put(&media_type, &bytes).await.map_err(host_error)?;
            Ok(BlobId::new(kept.handle))
        }
        .boxed_local()
    }

    fn delete(&self, file: &BlobId) -> HostFuture<()> {
        let (blobs, file) = (self.0.clone(), file.clone());
        async move { blobs.delete(file.as_str()).await.map_err(host_error) }.boxed_local()
    }
}
