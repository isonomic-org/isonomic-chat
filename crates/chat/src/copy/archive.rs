// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The words of archiving a chat, and of the archived ones.

/// Puts a chat away, from its menu.
pub const ARCHIVE: &str = "Archive";
/// The row at the end of the sidebar, and the screen it opens.
pub const ARCHIVED: &str = "Archived";
/// Brings one back.
pub const RESTORE: &str = "Restore";
/// Brings back the one just archived.
pub const UNDO: &str = "Undo";
/// What the archive is for.
pub const NOTE: &str = "Archived chats are out of the sidebar. Restore one to go on with it.";
/// Ends the question before every chat is deleted, when some are archived.
pub const STAY: &str = "Archived chats stay.";
/// When there are none.
pub const EMPTY: &str = "No archived chats.";
pub const EMPTY_BODY: &str = "Chats you archive are kept here. Restore one to go on with it.";
/// When they could not be read.
pub const LOAD_FAILED: &str = "The archived chats couldn't load.";
/// Shows the next rows of a long list.
pub const SHOW_MORE: &str = "Show more";

/// Said once a chat was archived.
pub fn done(title: &str) -> String {
    format!("Archived \u{201c}{title}\u{201d}.")
}

/// A row's Restore, named for its chat.
pub fn restore(title: &str) -> String {
    format!("Restore {title}")
}

/// The row of a chat that waits for the person, named so it is heard.
pub fn needs_you(title: &str) -> String {
    format!("{title}, waiting for you")
}

/// The row of a chat with a reply not seen yet, named so it is heard.
pub fn unread(title: &str) -> String {
    format!("{title}, new reply")
}
