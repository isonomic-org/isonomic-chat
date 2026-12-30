// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What Chat says about projects.

pub const NEW: &str = "New project";
pub const SEARCH: &str = "Search projects";
/// The sort's button, and its two ways.
pub const SORT_RECENT: &str = "Recent first";
pub const SORT_NAME: &str = "By name";
pub const NONE_MATCH: &str = "No projects match";
/// Said when a link names one that was deleted.
pub const GONE: &str = "This project isn't here any more.";
pub const LOAD_FAILED: &str = "Projects couldn't load";

/// The screen before there is a project.
pub const EMPTY_TITLE: &str = "No projects yet";
pub const EMPTY: &str =
    "A project keeps chats about one thing together, with instructions of their own.";

/// The archived projects' row, by whether they show.
pub fn archived(count: usize, shown: bool) -> String {
    match shown {
        true => "Hide archived".to_owned(),
        false => format!("Archived ({count})"),
    }
}
pub const ARCHIVE: &str = "Archive";
pub const RESTORE: &str = "Restore";

/// A card's foot, such as "4 chats · today". `days` is how long ago
/// anything in the project changed.
pub fn card_foot(chats: usize, days: u64) -> String {
    let chats = match chats {
        0 => "No chats".to_owned(),
        1 => "1 chat".to_owned(),
        n => format!("{n} chats"),
    };
    format!("{chats} \u{b7} {}", days_ago(days))
}

/// How many days ago, in words.
pub fn days_ago(days: u64) -> String {
    let ago = |n: u64, what: &str| match n {
        1 => format!("1 {what} ago"),
        n => format!("{n} {what}s ago"),
    };
    match days {
        0 => "today".to_owned(),
        1 => "yesterday".to_owned(),
        2..=6 => ago(days, "day"),
        7..=29 => ago(days / 7, "week"),
        30..=364 => ago(days / 30, "month"),
        _ => ago(days / 365, "year"),
    }
}

/// The project page's composer.
pub fn composer(name: &str) -> String {
    format!("New chat in {name}")
}
pub const NO_CHATS_TITLE: &str = "No chats yet";
pub const NO_CHATS: &str = "Chats you start here will be listed here.";
pub const CHATS: &str = "Chats";
pub const INSTRUCTIONS: &str = "Instructions";
pub const INSTRUCTIONS_NONE: &str = "Tell every chat here how to answer.";
pub const EDIT: &str = "Edit";
pub const ADD: &str = "Add";
/// The files of a project.
pub const FILES: &str = "Files";
pub fn files(count: usize) -> String {
    match count {
        0 => "Keep files here for project chats.".to_owned(),
        1 => "1 file".to_owned(),
        n => format!("{n} files"),
    }
}
/// What becomes of them, on a model of each kind.
pub const FILES_LOCAL: &str = "The local model sees the project name, file names and text sizes. It can read files when needed.";
pub const FILES_HOSTED: &str = "The hosted model gets the project name, file names, text sizes and any text that fits in the first message. It can read the rest when needed.";
pub const FILES_METADATA: &str = "The first message can share the project name, file names and text sizes with a hosted model. Choose a model before starting a chat to allow it to read file contents.";
/// One too large for that beside the others.
pub const FILE_LATER: &str = "Read when needed";
pub const FILE_READING: &str = "Reading\u{2026}";
/// The row of the call that reads one.
pub const FILE_READ: &str = "Read project file";
pub const TOO_MANY_FILES: &str = "Too many files, over 200";
pub const NO_FOLDERS: &str = "Folders can't be added";
/// When no window to choose files in opens.
pub const NO_CHOOSER: &str = "Files can't be chosen here. Drop them on Files instead";
pub fn remove_file(name: &str) -> String {
    format!("Remove {name}")
}
/// What a chat's first message calls them.
pub fn files_in(project: &str) -> String {
    format!("Files in {project}")
}
/// A file's size.
pub fn size(bytes: u64) -> String {
    match bytes {
        0..1_000_000 => format!("{} KB", bytes.div_ceil(1_000)),
        _ => format!("{}.{} MB", bytes / 1_000_000, bytes / 100_000 % 10),
    }
}
/// The page's quiet line.
pub const PRIVATE: &str = "Only you can see this.";
pub const IS_ARCHIVED: &str = "This project is archived. Restore it to start a chat in it.";
/// The page, when the engine did not take the project's presets.
pub const REFUSED: &str = "These instructions could not be loaded. Restart Isonomic.";

/// The dialogs.
pub const RENAME_TITLE: &str = "Rename project";
pub const NAME: &str = "Name";
pub const ABOUT: &str = "What is it about?";
pub const CREATE: &str = "Create";
pub const SAVE: &str = "Save";
pub const TOO_LONG: &str = "Shorten this to save.";
pub const NAME_NEEDED: &str = "A project needs a name.";
pub const INSTRUCTIONS_HINT: &str = "Used in new chats in this project, after your instructions for \
     every chat.";
pub const INSTRUCTIONS_CUT: &str = "Used in new chats in this project. A model on this computer reads \
     only the first part.";
/// The page, when they are longer than that.
pub const CUT: &str = "A model on this computer reads only the first part of these.";
pub const DELETE_TITLE: &str = "Delete project?";

/// The body of the dialog that asks before a project is deleted.
pub fn delete_body(name: &str) -> String {
    format!(
        "\u{201c}{name}\u{201d} and its instructions will be deleted. You can\u{2019}t bring it \
         back."
    )
}
/// What becomes of its chats: they stay, or go too.
pub const KEEP_CHATS: &str = "Keep its chats";
pub fn remove_chats(count: usize) -> String {
    match count {
        1 => "Remove its chat too".to_owned(),
        n => format!("Remove its {n} chats too"),
    }
}

/// A chat's menu.
pub const MOVE: &str = "Move to project";
pub const MOVE_OUT: &str = "No project";

/// Said when a chat was moved into a project.
pub fn moved(name: &str) -> String {
    format!("Moved to {name}. New instructions apply to new chats here.")
}
pub const MOVED_OUT: &str = "Moved out of its project. It keeps the instructions it began with.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cards_foot_counts_chats_and_says_when() {
        assert_eq!(card_foot(4, 0), "4 chats \u{b7} today");
        assert_eq!(card_foot(1, 1), "1 chat \u{b7} yesterday");
        assert_eq!(card_foot(0, 6), "No chats \u{b7} 6 days ago");
        assert_eq!(days_ago(8), "1 week ago");
        assert_eq!(days_ago(364), "12 months ago");
        assert_eq!(days_ago(800), "2 years ago");
    }
}
