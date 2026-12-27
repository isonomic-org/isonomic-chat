// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The icons Chat draws, all from Isonomic UI's catalog. The window must
//! register an asset source that contains them (see `ALL`).

use conversation_host::kept::ArtifactKind;
use ui::assets::IconName;

/// Open or close the sidebar.
pub fn toggle_sidebar() -> IconName {
    IconName::PanelLeft
}

/// Start a new chat.
pub fn new_chat() -> IconName {
    IconName::Edit
}

/// Open or close the second pane.
pub fn toggle_second_pane() -> IconName {
    IconName::PanelRight
}

/// Close the second pane, or a file's preview.
pub fn close() -> IconName {
    IconName::Close
}

/// Search chats.
pub fn search() -> IconName {
    IconName::Search
}

/// A chat in the sidebar.
pub fn chat() -> IconName {
    IconName::Chat
}

/// A row's menu.
pub fn more() -> IconName {
    IconName::Ellipsis
}

/// The sparkles beside the greeting (CH-01).
pub fn greeting() -> IconName {
    IconName::Sparkles
}

/// Open a chat, in a row's menu.
pub fn open() -> IconName {
    IconName::ArrowUpRight
}

/// Pin a chat.
pub fn pin() -> IconName {
    IconName::Pin
}

/// Unpin a chat.
pub fn unpin() -> IconName {
    IconName::PinFilled
}

/// Rename a chat.
pub fn rename() -> IconName {
    IconName::Edit
}

/// Delete a chat.
pub fn delete() -> IconName {
    IconName::Delete
}

/// The projects and their workers: one folder (CH-02).
pub fn projects() -> IconName {
    IconName::Folder
}

/// A new project.
pub fn add() -> IconName {
    IconName::Plus
}

/// A project.
pub fn project() -> IconName {
    IconName::Folder
}

/// All the artifacts: the four-square grid (CH-02).
pub fn artifacts() -> IconName {
    IconName::Grid
}

/// An artifact of one kind.
pub fn artifact(kind: ArtifactKind) -> IconName {
    match kind {
        ArtifactKind::Document => IconName::Document,
        ArtifactKind::Code => IconName::Code,
        ArtifactKind::Table => IconName::DataTable,
        ArtifactKind::Page => IconName::Html,
    }
}

/// Save one to a file.
pub fn save() -> IconName {
    IconName::Download
}

/// Make a copy of one.
pub fn duplicate() -> IconName {
    IconName::Copy
}

/// Put a project away.
pub fn archive() -> IconName {
    IconName::Archive
}

/// Bring one back.
pub fn restore() -> IconName {
    IconName::Undo2
}

/// Settings.
pub fn settings() -> IconName {
    IconName::Settings
}

/// The card that offers a model when none can answer (CH-12).
pub fn no_model() -> IconName {
    IconName::Chip
}

/// Settings › Inference, in the settings' sidebar.
pub fn inference() -> IconName {
    IconName::Chip
}

/// Every icon Chat draws, for a host that registers only the icons in use.
pub const ALL: &[IconName] = &[
    IconName::PanelLeft,
    IconName::PanelRight,
    IconName::Plus,
    IconName::Search,
    IconName::Chat,
    IconName::Ellipsis,
    IconName::ChevronDown,
    IconName::Sparkles,
    IconName::Download,
    IconName::ArrowUpRight,
    IconName::Pin,
    IconName::PinFilled,
    IconName::Delete,
    // Drawn by the conversation kit: copy and copied, try again and the
    // version pager, edit, the stopped note and the status bar's icons.
    IconName::Copy,
    IconName::RefreshCw,
    IconName::ChevronLeft,
    IconName::ChevronRight,
    IconName::Edit,
    IconName::Check,
    IconName::Stop,
    IconName::CircleAlert,
    IconName::Info,
    // The run status bar's: stopped, cut short, and the reconnecting spinner.
    IconName::Square,
    IconName::TriangleAlert,
    IconName::Loader,
    // A tool call's row and an approval's card.
    IconName::SquareTerminal,
    IconName::ChevronUp,
    IconName::CircleCheck,
    IconName::CircleX,
    // The projects and settings entries, then what the settings page, the
    // workers' dashboard and a masked key field draw.
    IconName::Folder,
    IconName::Grid,
    IconName::Archive,
    IconName::Settings,
    IconName::Chip,
    IconName::Bot,
    IconName::Close,
    IconName::ExternalLink,
    IconName::Eye,
    IconName::EyeOff,
    IconName::Pause,
    IconName::Play,
    IconName::Undo2,
    // The artifacts, and one of each kind.
    IconName::Document,
    IconName::Code,
    IconName::DataTable,
    IconName::Html,
    // A list's sort, on its icon-only button.
    IconName::SortDescending,
];

/// The sort of a list, on its icon-only button.
pub fn sort() -> IconName {
    IconName::SortDescending
}
