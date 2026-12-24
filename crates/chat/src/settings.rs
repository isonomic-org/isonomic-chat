// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chat's own settings: one constant each, which the window keeps in Chat's
//! scope, and the page they make in the window's Settings
//! (`isonomic_app::settings`). The model new chats run on, what every new
//! chat is told, and how reasoning shows. A response style is not among them
//! until the SDK carries one (requests O25): a setting that changes no reply
//! is not shown.

use conversation_sdk::{TurnContext, TurnContextSource};
use conversation_ui::ReasoningDisplay;
use isonomic_app::settings::{
    AnySetting, ChoiceStyle, Group, Json, Keeper, ModelKind, Page, Row, Setting, Shared, choices,
};
use std::cell::RefCell;
use std::rc::Rc;
use ui::App;

use crate::app::APP_ID;
use crate::{copy, preset};

choices!(
    /// How a written reply's reasoning shows.
    Reasoning {
        Collapsed = "collapsed" "Collapsed",
        Expanded = "expanded" "Expanded",
        Hidden = "hidden" "Hidden",
    }
);

impl From<Reasoning> for ReasoningDisplay {
    fn from(kept: Reasoning) -> Self {
        match kept {
            Reasoning::Collapsed => Self::Collapsed,
            Reasoning::Expanded => Self::Expanded,
            Reasoning::Hidden => Self::Hidden,
        }
    }
}

impl From<ReasoningDisplay> for Reasoning {
    fn from(shown: ReasoningDisplay) -> Self {
        match shown {
            ReasoningDisplay::Collapsed => Self::Collapsed,
            ReasoningDisplay::Expanded => Self::Expanded,
            ReasoningDisplay::Hidden => Self::Hidden,
        }
    }
}

/// The model new chats run on; none is the recommended one.
pub const DEFAULT_MODEL: Setting<Option<String>> =
    Setting::new("chat.default_model", copy::DEFAULT_MODEL, || None)
        .scope(APP_ID)
        .help(copy::DEFAULT_MODEL_HINT);

/// What the person wants every new chat told, in their own words.
pub const INSTRUCTIONS: Setting<String> =
    Setting::new("chat.instructions", copy::INSTRUCTIONS, String::new)
        .scope(APP_ID)
        .help(copy::INSTRUCTIONS_HELP)
        .words(&["prompt", "tone"]);

/// How a written reply's reasoning shows.
pub const REASONING: Setting<Reasoning> =
    Setting::new("chat.reasoning", copy::REASONING, || Reasoning::Collapsed)
        .scope(APP_ID)
        .help(copy::REASONING_HINT)
        .words(&["thinking"]);

/// Every setting Chat keeps.
pub const ALL: &[&dyn AnySetting] = &[&DEFAULT_MODEL, &INSTRUCTIONS, &REASONING];

/// The page's act that deletes every chat.
pub const DELETE_ALL: &str = "delete-all";

/// Chat's page in the window's Settings.
pub fn page() -> Page {
    Page::new(copy::SETTINGS_LINE)
        .group(Group::new(
            copy::NEW_CHATS,
            vec![
                Row::model(&DEFAULT_MODEL, ModelKind::Chat, copy::MODEL_RECOMMENDED),
                Row::text(&INSTRUCTIONS, preset::INSTRUCTIONS_LIMIT),
            ],
        ))
        .group(Group::new(
            copy::REPLIES,
            vec![Row::choice(&REASONING, ChoiceStyle::Segmented)],
        ))
        .shares(&[Shared::Models, Shared::Connectors, Shared::Shortcuts])
        .last(Group::new(
            copy::YOUR_CHATS,
            vec![
                Row::act(DELETE_ALL, copy::DELETE_ALL_ITEM, copy::DELETE_ALL_ASKS)
                    .note(copy::DELETE_ALL_HINT)
                    .ask(
                        copy::DELETE_ALL_TITLE,
                        copy::DELETE_ALL_ANY,
                        copy::DELETE_ALL,
                    ),
            ],
        ))
}

/// Chat's settings as they are at one moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GeneralSettings {
    /// [`DEFAULT_MODEL`].
    pub default_model: Option<String>,
    /// [`REASONING`].
    pub reasoning: ReasoningDisplay,
    /// [`INSTRUCTIONS`].
    pub instructions: String,
}

impl GeneralSettings {
    /// The settings as they are now. Read while drawing, the view draws
    /// again when one changes.
    pub fn now(cx: &App) -> Self {
        Self {
            default_model: DEFAULT_MODEL.get(cx),
            reasoning: REASONING.get(cx).into(),
            instructions: INSTRUCTIONS.get(cx),
        }
    }

    /// Keep those that differ from what is kept now.
    pub fn keep(self, cx: &mut App) {
        let now = Self::now(cx);
        // None has a range or a check, so none is refused here; a keeper
        // that refuses says so in `failed`.
        if self.default_model != now.default_model {
            let _ = DEFAULT_MODEL.set(self.default_model, cx);
        }
        if self.reasoning != now.reasoning {
            let _ = REASONING.set(self.reasoning.into(), cx);
        }
        if self.instructions != now.instructions {
            let _ = INSTRUCTIONS.set(self.instructions, cx);
        }
    }

    /// Keep these where nothing was chosen yet: what an earlier Chat kept
    /// in its own table never goes over a choice made since.
    pub fn keep_unset(self, cx: &mut App) {
        let mut now = Self::now(cx);
        if now.default_model.is_none() {
            now.default_model = self.default_model;
        }
        if now.reasoning == ReasoningDisplay::default() {
            now.reasoning = self.reasoning;
        }
        if now.instructions.is_empty() {
            now.instructions = self.instructions;
        }
        now.keep(cx);
    }
}

/// Whether the last change of any was not kept.
pub fn any_failed(cx: &App) -> bool {
    ALL.iter().any(|setting| setting.failed(cx).is_some())
}

/// Keeps Chat's settings in the store the window gave it, for a window that
/// has not started the settings itself. Of another scope it knows nothing.
struct Own(isonomic_app::Settings);

impl Keeper for Own {
    fn load(&self, scope: &str, key: &str) -> Option<Json> {
        (scope == APP_ID).then(|| self.0.get(key)).flatten()
    }

    fn keep(&self, scope: &str, key: &str, value: Option<Json>) -> isonomic_app::settings::Answer {
        if scope == APP_ID {
            match value {
                Some(value) => self.0.set(key, &value),
                None => self.0.remove(key),
            }
        }
        Box::pin(async { Ok(()) })
    }
}

/// Have Chat's settings kept even in a window that does not start them:
/// one that does later takes over, from the same store.
pub fn start(kept: &isonomic_app::Settings, cx: &mut App) {
    if !isonomic_app::settings::started(cx) {
        isonomic_app::settings::init(Rc::new(Own(kept.clone())), cx);
    }
    isonomic_app::settings::add(ALL, cx);
}

/// The instructions as the presets are derived from them; none until it is
/// known whether an earlier Chat kept some.
pub type Told = Rc<RefCell<Option<String>>>;

/// The context of each turn: today's date and the person's language. The
/// engine has no source for a location, so none is offered.
pub fn turn_context() -> TurnContextSource {
    Rc::new(|| TurnContext {
        date: Some(chrono::Local::now().format("%Y-%m-%d").to_string()),
        language: language(),
        location: false,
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
