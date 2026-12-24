// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chat's general settings: the model new chats run on, how reasoning
//! shows, and whether chats may know where the person is. Kept in Chat's
//! store; each turn reads them through [`turn_context`]. A response style
//! is not among them until the SDK carries one (requests O25): a setting
//! that changes no reply is not shown.

use conversation_sdk::{TurnContext, TurnContextSource};
use conversation_ui::ReasoningDisplay;
use std::cell::RefCell;
use std::rc::Rc;

/// Chat's general settings. The defaults share nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GeneralSettings {
    /// The model new chats run on; `None` is the recommended one.
    pub default_model: Option<String>,
    /// How a written reply's reasoning shows.
    pub reasoning: ReasoningDisplay,
    /// Whether new chats may use the person's location. Off until they
    /// turn it on.
    pub share_location: bool,
    /// What the person wants every new chat told, in their own words.
    pub instructions: String,
}

impl GeneralSettings {
    /// These settings laid over `stored`: each one that is not its default
    /// replaces the stored one. For a change made before the stored
    /// settings could be read.
    pub fn over(self, mut stored: Self) -> Self {
        let defaults = Self::default();
        if self.default_model != defaults.default_model {
            stored.default_model = self.default_model;
        }
        if self.reasoning != defaults.reasoning {
            stored.reasoning = self.reasoning;
        }
        if self.share_location != defaults.share_location {
            stored.share_location = self.share_location;
        }
        if self.instructions != defaults.instructions {
            stored.instructions = self.instructions;
        }
        stored
    }
}

/// The settings as the host reads them for each turn.
pub type Shared = Rc<RefCell<GeneralSettings>>;

/// The context of each turn: today's date and the person's language, with
/// the location opt-in from `settings` as it is now.
pub fn turn_context(settings: Shared) -> TurnContextSource {
    Rc::new(move || {
        let settings = settings.borrow();
        TurnContext {
            date: Some(chrono::Local::now().format("%Y-%m-%d").to_string()),
            language: language(),
            location: settings.share_location,
        }
    })
}

/// The person's language from the system locale (`LC_ALL`, then
/// `LC_MESSAGES`, then `LANG`), as a language tag: `en_GB.UTF-8` is
/// `en-GB`. None for the C locale or none set.
pub fn language() -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty())
        .and_then(|value| language_tag(&value))
}

/// A POSIX locale name as a language tag.
pub fn language_tag(locale: &str) -> Option<String> {
    let name = locale.split(['.', '@']).next().unwrap_or_default();
    if name.is_empty() || name == "C" || name == "POSIX" {
        return None;
    }
    Some(name.replace('_', "-"))
}
