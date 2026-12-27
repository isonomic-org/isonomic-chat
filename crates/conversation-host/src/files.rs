// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Files a person attaches to a message: reading the text out of one,
//! fitting the texts of a message into what its model can read, and where
//! the bytes are kept ([`FileStore`]).
//!
//! The text goes with the message and stays in the session's log, so a
//! chat shows it again with no file at hand.

mod docx;
mod fit;
mod memory;
mod read;

pub use fit::{Cut, FileText, HOSTED_BUDGET, LOCAL_BUDGET, WORDS_MOST, fit};
pub use memory::MemoryFiles;
pub use read::{ReadFile, Refusal, UNPACKED_LIMIT, read_file};

use crate::HostFuture;
use conversation_model::schema::BlobId;

/// The most bytes one attached file may have.
pub const FILE_LIMIT: u64 = 32 << 20;

/// Where an app keeps the bytes of the files its messages carry.
pub trait FileStore {
    /// Keep a file, for a message to name.
    fn put(&self, media_type: &str, bytes: Vec<u8>) -> HostFuture<BlobId>;

    /// The bytes of one kept before.
    fn get(&self, file: &BlobId) -> HostFuture<Vec<u8>>;

    /// Let go of one that no message carries.
    fn delete(&self, file: &BlobId) -> HostFuture<()>;
}
