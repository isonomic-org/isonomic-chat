// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The shelf's words.

use conversation_host::kept::ArtifactKind;
use ui::SharedString;

/// The shelf's words.
#[derive(Clone, Debug)]
pub struct ShelfCopy {
    /// The row of a call that makes one.
    pub make: SharedString,
    /// The row of a call that changes one.
    pub change: SharedString,
    /// The row of a call that reads one.
    pub read: SharedString,
    /// What a document is called.
    pub document: SharedString,
    /// What code is called.
    pub code: SharedString,
    /// What a table is called.
    pub table: SharedString,
    /// What a page is called.
    pub page: SharedString,
    /// A version; `{n}` is its number.
    pub version: SharedString,
    /// The note of a version that brings back an older one, likewise.
    pub restored: SharedString,
    /// While a text is read.
    pub loading: SharedString,
    /// When one could not be read or restored.
    pub failed: SharedString,
    /// Tries again.
    pub try_again: SharedString,
    /// When it is not there any more.
    pub gone: SharedString,
    /// When it is in the trash.
    pub trashed: SharedString,
    /// The same, when the person's last words are not kept yet.
    pub trashed_unsaved: SharedString,
    /// Takes it out.
    pub untrash: SharedString,
    /// Opens the editor.
    pub edit: SharedString,
    /// The editor of an artifact; `{title}` is its title.
    pub edit_label: SharedString,
    /// Leaves the editor.
    pub done: SharedString,
    /// When all that was written is kept.
    pub kept: SharedString,
    /// While it is on its way.
    pub keeping: SharedString,
    /// When it could not be kept.
    pub not_kept: SharedString,
    /// When someone else wrote meanwhile.
    pub changed: SharedString,
    /// Over what they wrote.
    pub newest: SharedString,
    /// Keeps the person's own text.
    pub keep_mine: SharedString,
    /// Drops what could not be kept.
    pub discard: SharedString,
    /// Goes on from the other one.
    pub take_other: SharedString,
}

impl Default for ShelfCopy {
    fn default() -> Self {
        Self {
            make: "Make".into(),
            change: "Change".into(),
            read: "Read".into(),
            document: "Document".into(),
            code: "Code".into(),
            table: "Table".into(),
            page: "Page".into(),
            version: "Version {n}".into(),
            restored: "Restored from version {n}".into(),
            loading: "Loading\u{2026}".into(),
            failed: "That didn't work.".into(),
            try_again: "Try again".into(),
            gone: "This isn't here any more.".into(),
            trashed: "This is in the trash.".into(),
            trashed_unsaved:
                "This is in the trash. Your last changes aren\'t saved: restore it to keep them."
                    .into(),
            untrash: "Restore".into(),
            edit: "Edit".into(),
            edit_label: "Edit {title}".into(),
            done: "Done".into(),
            kept: "Saved".into(),
            keeping: "Saving\u{2026}".into(),
            not_kept: "Not saved yet".into(),
            changed: "Changed meanwhile".into(),
            newest: "The newest version".into(),
            keep_mine: "Keep mine".into(),
            discard: "Discard changes".into(),
            take_other: "Use the newest".into(),
        }
    }
}

impl ShelfCopy {
    /// What a kind is called.
    pub fn kind(&self, kind: ArtifactKind) -> SharedString {
        match kind {
            ArtifactKind::Document => self.document.clone(),
            ArtifactKind::Code => self.code.clone(),
            ArtifactKind::Table => self.table.clone(),
            ArtifactKind::Page => self.page.clone(),
        }
    }

    pub(super) fn numbered(text: &SharedString, n: u32) -> SharedString {
        Self::filled(text, "n", &n.to_string())
    }

    pub(super) fn filled(text: &SharedString, name: &str, with: &str) -> SharedString {
        crate::inference::fill(text, name, with)
    }
}
