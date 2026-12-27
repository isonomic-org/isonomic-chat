// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What Chat says about all the artifacts.

use conversation_host::kept::ArtifactKind;

/// The sidebar's row, and the screen it opens.
pub const ARTIFACTS: &str = "Artifacts";
/// The tabs.
pub const ALL: &str = "All";
pub const DOCUMENTS: &str = "Documents";
pub const PAGES: &str = "Pages";
pub const TABLES: &str = "Tables";
pub const CODE: &str = "Code";
pub const TRASH: &str = "Trash";
pub const SEARCH: &str = "Search artifacts";
/// Begins a chat that makes one.
pub const NEW: &str = "New";
/// What that chat's message begins with, for the person to end.
pub const NEW_DRAFT: &str = "Make a document about ";

pub const EMPTY_TITLE: &str = "No artifacts yet";
pub const EMPTY: &str = "Documents, tables and code you ask Chat to make are kept here.";
/// Under a tab or a search that has none.
pub const NONE_MATCH: &str = "No artifacts match.";
pub const NONE_OF_KIND: &str = "None of these yet.";
pub const NONE_OF_KIND_BODY: &str = "Ones of this kind you ask Chat to make will show here.";
pub const TRASH_EMPTY: &str = "The trash is empty.";
pub const TRASH_EMPTY_BODY: &str =
    "Artifacts you move to the trash wait here until you restore them or delete them for good.";
/// Over what is in the trash.
pub const TRASH_NOTE: &str = "Restore one to go on with it, or delete it for good.";
pub const LOAD_FAILED: &str = "Artifacts couldn't load.";
/// Said when a link names one that was deleted.
pub const GONE: &str = "This artifact isn't here any more.";

/// A tile's menu.
pub const OPEN_CHAT: &str = "Open its chat";
pub const DUPLICATE: &str = "Duplicate";
pub const TO_TRASH: &str = "Move to trash";
pub const RESTORE: &str = "Restore";
pub const DELETE: &str = "Delete for good";

/// The dialog that names one again.
pub const RENAME_TITLE: &str = "Rename artifact";
pub const NAME: &str = "Name";
pub const NAME_NEEDED: &str = "Give it a name.";
pub const TOO_LONG: &str = "This is too long.";
pub const SAVE: &str = "Save";

pub const DELETE_TITLE: &str = "Delete for good?";
/// The body of the dialog that asks before one is deleted.
pub fn delete_body(title: &str) -> String {
    format!(
        "\u{201c}{title}\u{201d} and every version of it will be deleted from this computer. \
         You can\u{2019}t bring it back."
    )
}

/// What a copy is called.
pub fn copied(title: &str) -> String {
    format!("{title} copy")
}

/// What one is.
pub fn kind(kind: ArtifactKind) -> &'static str {
    match kind {
        ArtifactKind::Document => "Document",
        ArtifactKind::Code => "Code",
        ArtifactKind::Table => "Table",
        ArtifactKind::Page => "Page",
    }
}

/// Under a tile's name, such as "Document · today".
pub fn about(of: ArtifactKind, days: u64) -> String {
    format!("{} \u{b7} {}", kind(of), super::projects::days_ago(days))
}
