// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The words of copying and saving a chat.

/// Puts the whole chat on the clipboard, from its menu.
pub const COPY: &str = "Copy as Markdown";
/// Saves the whole chat to a file, from its menu.
pub const SAVE: &str = "Save as Markdown\u{2026}";
/// Said once it is on the clipboard.
pub const COPIED: &str = "Chat copied.";
/// Said when it could not be read.
pub const FAILED: &str = "The chat couldn't be read. Try again.";
/// Over what the person sent.
pub const YOU: &str = "You";
/// Under a reply that did not load whole.
pub const PART: &str = "Part of this response couldn't be loaded";
/// Over each reply.
pub const CHAT: &str = "Chat";
