// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Isonomic Chat: the assistant you talk to.
//!
//! Chat is thin. It owns its screens, navigation, home, settings and preset;
//! the conversation kit (`crates/conversation-*`) owns what a conversation
//! means and how it binds to Isonomic UI. Chat never matches on session
//! events, renders a tool call or decides an approval.
//!
//! A chat sent from home runs on the [`ConversationHost`] Chat is given,
//! through the kit's `ConversationView`. The example chats in the sidebar
//! come from [`demo`]; the session list, home composer and context rows are
//! placeholders until the kit's bindings exist (see `docs/name-map.md`).

extern crate ui as gpui;

mod app;
mod clock;
mod composer;
pub mod copy;
pub mod demo;
mod home;
pub mod icons;
mod metrics;
mod picker;
pub mod preset;
pub mod settings;
mod shell;
pub mod store;

pub use app::{APP_ICON, APP_ID, Chat, LINK_PREFIX};
pub use conversation_host::ConversationHost;

use std::rc::Rc;

/// What Chat runs on: the host for sessions, and the store for Chat's own
/// state.
#[derive(Clone)]
pub struct Backend {
    /// Sessions, titles and history.
    pub host: Rc<dyn ConversationHost>,
    /// Pins.
    pub store: Rc<dyn store::Store>,
    /// Ask the window to install a model; `true` if it took the request.
    pub install_model: Option<InstallModel>,
}

/// The window's model install step, as Chat asks for it.
pub type InstallModel = Rc<dyn Fn(&str) -> bool>;
pub use shell::{
    ArtifactTab, ChatShell, Facts, Link, Mark, OnWaiting, Place, Route, SettingsPage, Waiting,
};

use ui::{App, KeyBinding};

ui::actions!(
    chat,
    [
        /// Start a new chat: go home and focus the composer.
        NewChat,
        /// Open or close the sidebar.
        ToggleSidebar,
        /// Open or close the second pane.
        ToggleSecondPane,
        /// Open the search palette.
        SearchChats,
        /// Open the chat above the open one in the sidebar.
        PreviousChat,
        /// Open the chat below the open one in the sidebar.
        NextChat,
        /// Find words in the open chat.
        FindInChat,
        /// Go to the screen before this one.
        GoBack,
        /// Go to the screen the person came back from.
        GoForward
    ]
);

/// The preset every new chat runs.
pub const PRESET: &str = "chat";

/// The key context of Chat's root view.
pub(crate) const KEY_CONTEXT: &str = "ChatShell";

/// Keystrokes for new chat, toggle sidebar, search (Mod-Shift-K: the window
/// keeps Mod-K for its own search), the chat above and below
/// (design 0.2 keyboard shortcuts), a second toggle for the sidebar, the
/// second pane's toggle, find in the open chat, and back and forward.
#[cfg(target_os = "macos")]
const KEYS: [&str; 10] = [
    "cmd-shift-o",
    "cmd-.",
    "cmd-shift-k",
    "alt-up",
    "alt-down",
    "cmd-b",
    "cmd-\\",
    "cmd-f",
    "cmd-[",
    "cmd-]",
];
#[cfg(not(target_os = "macos"))]
const KEYS: [&str; 10] = [
    "ctrl-shift-o",
    "ctrl-.",
    "ctrl-shift-k",
    "alt-up",
    "alt-down",
    "ctrl-b",
    "ctrl-\\",
    "ctrl-f",
    "alt-left",
    "alt-right",
];

/// The new-chat keystroke, as the search palette shows it.
pub(crate) const NEW_CHAT_KEY: &str = KEYS[0];

/// Registers Chat's key bindings. Call once at startup, after `ui::init`.
pub fn init(cx: &mut App) {
    conversation_ui::ArtifactShelf::init(cx);
    let [
        new_chat,
        sidebar,
        search,
        previous,
        next,
        sidebar_too,
        second_pane,
        find,
        back,
        forward,
    ] = KEYS;
    cx.bind_keys([
        KeyBinding::new(new_chat, NewChat, Some(KEY_CONTEXT)),
        KeyBinding::new(sidebar, ToggleSidebar, Some(KEY_CONTEXT)),
        // Mod-. is the design's key, but on macOS Cmd-. also means cancel;
        // Mod-B toggles the sidebar too.
        KeyBinding::new(sidebar_too, ToggleSidebar, Some(KEY_CONTEXT)),
        KeyBinding::new(search, SearchChats, Some(KEY_CONTEXT)),
        KeyBinding::new(previous, PreviousChat, Some(KEY_CONTEXT)),
        KeyBinding::new(next, NextChat, Some(KEY_CONTEXT)),
        KeyBinding::new(second_pane, ToggleSecondPane, Some(KEY_CONTEXT)),
        KeyBinding::new(find, FindInChat, Some(KEY_CONTEXT)),
        KeyBinding::new(back, GoBack, Some(KEY_CONTEXT)),
        KeyBinding::new(forward, GoForward, Some(KEY_CONTEXT)),
    ]);
    // In the message box the kit's text field takes these keys to indent,
    // which a message has no use for: there they go back and forward too.
    #[cfg(target_os = "macos")]
    cx.bind_keys([
        KeyBinding::new(back, GoBack, Some(IN_COMPOSER)),
        KeyBinding::new(forward, GoForward, Some(IN_COMPOSER)),
    ]);
}

/// Where the message box's own text field has the keyboard.
#[cfg(target_os = "macos")]
const IN_COMPOSER: &str = "ChatShell > PromptComposer > Input";
