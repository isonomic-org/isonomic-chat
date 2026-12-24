// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the person sends: words, and the files that go with them.

use crate::schema::{Attachment, Block};

/// A message as the person wrote it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Prompt {
    /// The words. Empty when files go alone.
    pub text: String,
    /// The files, each with the text the model reads.
    pub files: Vec<Attachment>,
}

impl Prompt {
    /// Whether there is nothing to send.
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty() && self.files.is_empty()
    }

    /// This message and a later one as one, without a line for empty words.
    pub fn and(mut self, later: Self) -> Self {
        self.text = match (self.text.trim().is_empty(), later.text.trim().is_empty()) {
            (true, _) => later.text,
            (_, true) => self.text,
            _ => format!("{}\n{}", self.text, later.text),
        };
        self.files.extend(later.files);
        self
    }

    /// The content to send: the files, then the words about them.
    pub fn blocks(self) -> Vec<Block> {
        let mut blocks: Vec<Block> = self.files.into_iter().map(Block::Attachment).collect();
        if !self.text.trim().is_empty() {
            blocks.push(Block::text(self.text));
        }
        blocks
    }
}

impl From<String> for Prompt {
    fn from(text: String) -> Self {
        Self {
            text,
            files: Vec::new(),
        }
    }
}

impl From<&str> for Prompt {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

/// The files in some content, in order.
pub(crate) fn files_of(content: &[Block]) -> Vec<Attachment> {
    let files = content.iter().filter_map(|block| match block {
        Block::Attachment(file) => Some(file.clone()),
        _ => None,
    });
    files.collect()
}
