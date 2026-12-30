// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything Chat says on screen, in one place.

/// Words around what the person calls the machine Chat runs on.
macro_rules! on_this {
    ($before:literal, $after:literal) => {
        if cfg!(target_os = "macos") {
            concat!($before, "Mac", $after)
        } else {
            concat!($before, "computer", $after)
        }
    };
}

pub mod archive;
pub mod artifacts;
pub mod projects;
pub mod written;

/// The title of a chat before it has one, and the sidebar's new-chat entry.
pub const NEW_CHAT: &str = "New chat";
/// The product's name in the wordmark, after "Isonomic".
pub const PRODUCT: &str = "Chat";
/// The nav item and palette title for searching chats.
pub const SEARCH: &str = "Search";
/// The sidebar group of pinned chats.
pub const PINNED: &str = "Pinned";
/// The sidebar group of the other chats, newest first.
pub const RECENTS: &str = "Recents";
/// The search palette's placeholder.
pub const SEARCH_PLACEHOLDER: &str = "Search or ask…";
/// The search palette's note while what was said in the chats is still read
/// for the first time.
pub const STILL_READING: &str = "Still reading older chats\u{2026}";
/// The search palette's footer hints.
pub const PALETTE_HINTS: [(&str, &str, &str); 2] =
    [("↑↓", "Up and Down", "Navigate"), ("↵", ENTER_KEY, "Open")];

/// What a screen reader says for the Return key's cap.
pub const ENTER_KEY: &str = "Enter";

/// The search palette's action that starts a chat with what was typed.
pub fn new_chat_about(typed: &str) -> String {
    format!("New chat about \u{201c}{}\u{201d}", typed.trim())
}
/// The palette group of actions.
pub const ACTIONS: &str = "Actions";
/// A row's menu button.
pub const MORE: &str = "More";
/// Pin a chat to the top of the sidebar.
pub const PIN: &str = "Pin";
/// Unpin a chat.
pub const UNPIN: &str = "Unpin";
/// The sidebar group that lists chats.
pub const CHATS: &str = "Chats";
/// The composer's placeholder on home.
pub const COMPOSER_HOME: &str = "How can I help?";
/// The composer's placeholder under a conversation.
pub const COMPOSER_THREAD: &str = "Reply to Isonomic";
/// Shown under the docked composer, after where the model runs.
pub const DISCLAIMER: &str = "Isonomic can make mistakes, so check important answers.";
/// Where a model here runs, before the disclaimer.
pub const RUNS_HERE: &str = on_this!("Runs on this ", ".");
/// The header title menu.
pub const RENAME: &str = "Rename";
/// The header title menu.
pub const DELETE: &str = "Delete";
/// The title of the dialog that asks before a chat is deleted.
pub const DELETE_TITLE: &str = "Delete chat?";
/// The dialog's Cancel button.
pub const CANCEL: &str = "Cancel";

/// The body of the dialog that asks before a chat is deleted. A delete
/// archives the chat in the host, which keeps its messages, and nothing in
/// Chat lists it again (`docs/requests.md` O36).
pub fn delete_body(title: &str) -> String {
    format!(
        "\u{201c}{title}\u{201d} will be removed from Chat, and you can\u{2019}t bring it back. \
         Its messages and files stay stored on this computer."
    )
}
/// The Settings page for the chats themselves.
pub const CHATS_PAGE: &str = "Chats";
/// The Settings item that deletes every chat.
pub const DELETE_ALL_ITEM: &str = "Delete all chats";
/// Under the Settings item.
pub const DELETE_ALL_HINT: &str = "Remove every chat from the sidebar, pinned ones too. Their messages \
     and files stay stored on this computer.";
/// The Settings button that asks before every chat is deleted.
pub const DELETE_ALL: &str = "Delete all";
/// The same, on the button that asks first.
pub const DELETE_ALL_ASKS: &str = "Delete all\u{2026}";
/// Under the item when there is no chat.
pub const DELETE_ALL_NONE: &str = "There are no chats to delete.";
/// The question's body while Chat cannot say how many there are.
pub const DELETE_ALL_ANY: &str = "All your chats will be removed from Chat, and you can\u{2019}t bring them \
     back. Their messages and files stay stored on this computer.";
/// The title of the dialog that asks before every chat is deleted.
pub const DELETE_ALL_TITLE: &str = "Delete all chats?";

/// The body of the dialog that asks before every chat is deleted.
pub fn delete_all_body(count: usize) -> String {
    let (which, them, their) = match count {
        1 => ("Your only chat".to_owned(), "it", "Its"),
        n => (format!("All {n} chats"), "them", "Their"),
    };
    format!(
        "{which} will be removed from Chat, and you can\u{2019}t bring {them} back. \
         {their} messages and files stay stored on this computer."
    )
}
pub const LIST_FAILED: &str = "Chats couldn't load.";
pub const TRY_AGAIN: &str = "Try again";
pub const SAVE_FAILED: &str = "A change may not have been saved. The list shows what was kept.";
pub const LIST_SLOW: &str = "Chats are taking a while to load. Chat keeps trying.";
pub const SAVE_SLOW: &str = "Saving a change is taking a while\u{2026}";

/// When a file could not be written where the person asked.
pub const FILE_NOT_SAVED: &str = "The file couldn't be saved there.";

/// The title of home's empty state when no chat model is installed.
pub const NO_MODEL_TITLE: &str = "Chat needs a model to answer";
/// What to do about it.
pub const NO_MODEL: &str = on_this!(
    "Download one to this ",
    ", or connect your own provider in Settings."
);
/// Under the button that downloads one.
pub const LOCAL_MODEL: &str = on_this!(
    "A model on this ",
    " works without the internet, and no provider gets your messages."
);
/// The picker's group of the models here.
pub const LOCAL: &str = on_this!("On this ", "");
/// A model's note in the picker: where one here runs.
pub const MODEL_LOCAL: &str = on_this!("Runs on this ", "");
/// The picker's group of the models that run at a provider.
pub const HOSTED: &str = "Hosted";
/// A model's note in the picker: the engine recommends it.
pub const MODEL_RECOMMENDED: &str = "Recommended";
/// A model's note in the picker: its file is not on this computer.
pub const MODEL_NOT_INSTALLED: &str = "Not installed";
/// A model's note in the picker: its file is being fetched.
pub const MODEL_DOWNLOADING: &str = "Downloading";
/// A model's note in the picker: the engine stopped trying it.
pub const MODEL_UNAVAILABLE: &str = "Unavailable";

/// A model's note in the picker: it runs at this provider the person
/// connected, not on this computer.
pub fn hosted(provider: Option<&str>) -> String {
    match provider {
        Some(provider) => format!("Hosted \u{b7} {provider}"),
        None => "Hosted".to_owned(),
    }
}
/// Where what the person writes goes, with a model that runs at a provider.
pub fn sent_to(provider: Option<&str>) -> String {
    let provider = provider.unwrap_or("its provider");
    format!("Your message is sent to {provider}")
}

/// The same, under home's composer and an open chat's.
pub fn hosted_note(provider: Option<&str>) -> String {
    format!("Hosted model. {}.", sent_to(provider))
}

/// The same, while "Only this device" keeps hosted models from being used.
pub const HOSTED_OFF: &str =
    "Hosted models are off on this computer. Turn off Only this device in Settings to use one.";

/// The model picker's search field, once the list is long.
pub const MODEL_SEARCH: &str = "Search models";

/// A model's name where a note has no place of its own (the settings menu).
pub fn model_name(model: &conversation_model::ModelOption) -> String {
    match model.remote {
        true => format!("{} ({})", model.name, hosted(model.provider())),
        false => model.name.clone(),
    }
}

/// Home's line when the models could not be listed.
pub const MODELS_FAILED: &str = "Models couldn't load.";

/// Home's card while the model it offered is fetched.
pub fn model_downloading(name: &str) -> String {
    format!("Downloading {name}. Chat can answer once it is here.")
}
/// The button that asks the window to install a model.
pub fn install_model(name: &str) -> String {
    format!("Install {name}")
}

/// Said when a link names a chat that was deleted.
pub const CHAT_GONE: &str = "This chat isn't here any more.";

pub const THREAD_PENDING: &str = "No messages in this example chat.";

/// Chat's words for the kit's conversation view.
pub fn conversation() -> conversation_ui::ConversationCopy {
    conversation_ui::ConversationCopy {
        placeholder: COMPOSER_THREAD.into(),
        ..Default::default()
    }
}

/// Chat's words for a project's coordinator thread.
pub fn thread() -> conversation_ui::ConversationCopy {
    conversation_ui::ConversationCopy {
        placeholder: COMPOSER_COORDINATOR.into(),
        ..Default::default()
    }
}

/// Accessible names for icon-only buttons.
/// The sidebar toggle's name while the sidebar is open.
pub const COLLAPSE_SIDEBAR: &str = "Collapse sidebar";
/// The sidebar toggle's name while the sidebar is closed.
pub const EXPAND_SIDEBAR: &str = "Expand sidebar";
/// The second pane's toggle, by state.
pub const OPEN_SECOND_PANE: &str = "Open second pane";
/// See [`OPEN_SECOND_PANE`].
pub const CLOSE_SECOND_PANE: &str = "Close second pane";
/// The second pane, while nothing opens in it.
pub const PANE_PLACEHOLDER: &str = "Second pane (placeholder)";
/// See [`PANE_PLACEHOLDER`].
pub const PANE_PLACEHOLDER_NOTE: &str = "Nothing opens here yet.";
/// The title of a sheet showing what the person opened from a reply.
pub const DETAIL_TITLE: &str = "Detail";
/// A row's menu item that opens the chat.
pub const OPEN: &str = "Open";
/// The rename field's name.
pub const CHAT_TITLE: &str = "Chat title";
/// The sidebar's Try again, named for what it retries.
pub const RETRY_CHATS: &str = "Try loading chats again";

/// A row's More button, named for its chat.
pub fn more_for(title: &str) -> String {
    format!("More actions for {title}")
}

/// A running chat's row, named so its state is heard.
pub fn running(title: &str) -> String {
    format!("{title}, writing a reply")
}

/// The header's title button, named for the menu it opens.
pub fn chat_options(title: &str) -> String {
    format!("{title}, chat options")
}

/// The part of the day a greeting names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayPart {
    /// 05:00 to 11:59.
    Morning,
    /// 12:00 to 17:59.
    Afternoon,
    /// 18:00 to 04:59.
    Evening,
}

impl DayPart {
    /// The part of the day for an hour from 0 to 23. Out-of-range hours wrap.
    pub fn from_hour(hour: u32) -> Self {
        match hour % 24 {
            5..=11 => Self::Morning,
            12..=17 => Self::Afternoon,
            _ => Self::Evening,
        }
    }
}

/// The home greeting, such as "Good morning, Alex". Without a name it is
/// just "Good morning".
pub fn greeting(part: DayPart, name: Option<&str>) -> String {
    let salutation = match part {
        DayPart::Morning => "Good morning",
        DayPart::Afternoon => "Good afternoon",
        DayPart::Evening => "Good evening",
    };
    match name.map(str::trim).filter(|name| !name.is_empty()) {
        Some(name) => format!("{salutation}, {name}"),
        None => salutation.to_string(),
    }
}

/// How long ago something happened, as the search palette shows it:
/// "now", "5m", "2h", "3d", "2w", "4mo", "1y".
pub fn short_age(elapsed_ms: u64) -> String {
    let minutes = elapsed_ms / 60_000;
    let hours = minutes / 60;
    let days = hours / 24;
    match () {
        _ if minutes < 1 => "now".into(),
        _ if hours < 1 => format!("{minutes}m"),
        _ if days < 1 => format!("{hours}h"),
        _ if days < 7 => format!("{days}d"),
        _ if days < 30 => format!("{}w", days / 7),
        _ if days < 365 => format!("{}mo", days / 30),
        _ => format!("{}y", days / 365),
    }
}

/// A chat title from the first message: its first line, cut at a word
/// boundary to at most `max` characters with an ellipsis.
pub fn title_from(text: &str, max: usize) -> String {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty());
    let Some(line) = line else {
        return NEW_CHAT.to_string();
    };
    if line.chars().count() <= max {
        return line.to_string();
    }
    let cut: String = line.chars().take(max.saturating_sub(1)).collect();
    let cut = match cut.rfind(char::is_whitespace) {
        Some(at) if at > 0 => cut[..at].trim_end().to_string(),
        _ => cut,
    };
    format!("{cut}…")
}

/// The sidebar entry and header title of the coordinator's screen.
pub const PROJECT: &str = "Project";
/// The list of projects.
pub const PROJECTS: &str = "Projects";
/// The sidebar entry and header title of the settings screen.
pub const SETTINGS: &str = "Settings";
/// The settings page for where models are served from.
pub const INFERENCE: &str = "Inference";
/// The settings page for how Chat behaves.
pub const GENERAL: &str = "General";
/// General › the model new chats run on.
pub const DEFAULT_MODEL: &str = "Default model";
pub const DEFAULT_MODEL_HINT: &str = "New chats run on this model.";
/// General › how a reply's reasoning shows.
pub const REASONING: &str = "Reasoning";
pub const REASONING_HINT: &str = "How a reply\u{2019}s reasoning shows once the reply is written.";
/// General › what every new chat is told.
pub const INSTRUCTIONS: &str = "Instructions for every chat";
pub const INSTRUCTIONS_HELP: &str = "Used in new chats.";
/// The line of Chat's page in the window's Settings, and its groups.
pub const SETTINGS_LINE: &str = "How Chat answers, what it can reach, and your chats.";
pub const NEW_CHATS: &str = "New chats";
pub const REPLIES: &str = "Replies";
pub const YOUR_CHATS: &str = "Your chats";

/// Under the instructions' title: when they count, and how long they are.
pub fn instructions_hint(used: usize, limit: usize, cut: bool) -> String {
    let hint = format!("Used in new chats. {used} of {limit} characters.");
    match cut {
        _ if used > limit => format!("{hint} Shorten them to save."),
        true => format!("{hint} A model on this computer reads only the first part."),
        false => hint,
    }
}
/// General, when the engine did not take Chat's own preset.
pub const INSTRUCTIONS_REFUSED: &str = "Instructions could not be loaded. Restart Isonomic.";
/// General, when the settings could not be read or kept.
pub const SETTINGS_LOAD_FAILED: &str =
    "Your settings couldn\u{2019}t load. Chat is using the defaults.";
pub const SETTINGS_SAVE_FAILED: &str = "A setting couldn\u{2019}t be saved.";

/// A reasoning display's name in its menu.
pub fn reasoning(display: conversation_ui::ReasoningDisplay) -> &'static str {
    use conversation_ui::ReasoningDisplay as D;
    match display {
        D::Collapsed => "Collapsed",
        D::Expanded => "Expanded",
        D::Hidden => "Hidden",
    }
}

/// The header title above a worker's transcript.
pub const TRANSCRIPT: &str = "Worker transcript";
/// The header title above a project's coordinator thread.
pub const THREAD: &str = "Coordinator thread";
/// Where the person writes to a project's coordinator.
pub const COMPOSER_COORDINATOR: &str = "Write to the coordinator";
/// The button back from a transcript to the projects.
pub const BACK_TO_PROJECTS: &str = "Back to projects";
/// Settings › Inference on a backend whose host offers no inference
/// settings yet.
pub const INFERENCE_NOT_OFFERED: &str = "This connection does not offer inference settings yet.";

/// Chat's words for the kit's inference settings.
pub fn inference() -> conversation_ui::InferenceCopy {
    conversation_ui::InferenceCopy {
        description: "Where Chat's models are served from. A saved key is never shown again."
            .into(),
        name_hint: "How it is listed in Chat's model menu.".into(),
        ..Default::default()
    }
}

/// Chat's words for the kit's workers view.
pub fn workers() -> conversation_ui::WorkersCopy {
    conversation_ui::WorkersCopy {
        empty: "No project has handed out work yet.".into(),
        new_worker_title: "New worker in {name}".into(),
        brief_hint: "What the worker should do for this project. Its first line names the task."
            .into(),
        asks: "Asks you: {question}".into(),
        thread: "Coordinator thread".into(),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_parts_cover_every_hour() {
        assert_eq!(DayPart::from_hour(4), DayPart::Evening);
        assert_eq!(DayPart::from_hour(5), DayPart::Morning);
        assert_eq!(DayPart::from_hour(11), DayPart::Morning);
        assert_eq!(DayPart::from_hour(12), DayPart::Afternoon);
        assert_eq!(DayPart::from_hour(17), DayPart::Afternoon);
        assert_eq!(DayPart::from_hour(18), DayPart::Evening);
        assert_eq!(DayPart::from_hour(23), DayPart::Evening);
        assert_eq!(DayPart::from_hour(29), DayPart::Morning);
    }

    #[test]
    fn greeting_names_the_person_when_known() {
        assert_eq!(
            greeting(DayPart::Morning, Some("Alex")),
            "Good morning, Alex"
        );
        assert_eq!(greeting(DayPart::Evening, Some("  ")), "Good evening");
        assert_eq!(greeting(DayPart::Afternoon, None), "Good afternoon");
    }

    #[test]
    fn ages_read_in_the_short_form() {
        let minute = 60_000;
        let day = 24 * 60 * minute;
        assert_eq!(short_age(30_000), "now");
        assert_eq!(short_age(5 * minute), "5m");
        assert_eq!(short_age(2 * 60 * minute + 5 * minute), "2h");
        assert_eq!(short_age(3 * day), "3d");
        assert_eq!(short_age(15 * day), "2w");
        assert_eq!(short_age(130 * day), "4mo");
        assert_eq!(short_age(400 * day), "1y");
    }

    #[test]
    fn titles_come_from_the_first_line_and_stop_at_a_word() {
        assert_eq!(title_from("\n  Hello there\nmore", 40), "Hello there");
        assert_eq!(title_from("   \n ", 40), NEW_CHAT);
        assert_eq!(
            title_from(
                "Explain how public-key cryptography works in plain terms",
                32
            ),
            "Explain how public-key…"
        );
        assert!(title_from(&"x".repeat(100), 10).chars().count() <= 10);
    }
}
