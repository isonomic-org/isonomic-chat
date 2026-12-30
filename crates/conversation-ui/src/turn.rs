// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! One turn as a row of the conversation list: the prompt's bubble on the
//! trailing side, then the reply, unboxed, with its actions.
//!
//! How the last turn ended (stopped, cut short, failed) is said by the status
//! bar above the composer, with its continue and try again; earlier turns say
//! it in a quiet note under their reply.

use conversation_model::{Turn, TurnState};
use std::hash::{Hash as _, Hasher as _};
use std::rc::Rc;
use ui::assets::IconName;
use ui::component::copy_button::CopyButton;
use ui::component::input::TextareaState;
use ui::component::text::{TextView, TextViewState};
use ui::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use ui::extra::chat_thread::reply_text;
use ui::extra::message_action_bar::{MessageAction, MessageActionBar, MessageActionLabel};
use ui::extra::thinking_indicator::{OrbState, ThinkingIndicator};
use ui::prelude::*;
use ui::{AnyElement, App, ElementId, Entity, FocusHandle, SharedString, Window, div};

use crate::ConversationCopy;
use crate::contained::Contained as _;
use crate::spoken::Spoken as _;

mod prompt;

use prompt::{edit_box, prompt};

/// A click handler.
pub(crate) type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A handler for picking a version, counted from zero.
pub(crate) type VersionHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// What a reply offers besides copy: trying it again, and its versions.
#[derive(Default)]
pub(crate) struct ReplyControls {
    /// Write the reply again, as a new version.
    pub(crate) on_regenerate: Option<Handler>,
    /// How many versions there are and which shows, with a handler to
    /// pick another; only with more than one.
    pub(crate) versions: Option<(usize, usize, VersionHandler)>,
    /// Open the edit field on the prompt.
    pub(crate) on_edit: Option<Handler>,
    /// The prompt's edit field, open, with save and cancel.
    pub(crate) editing: Option<EditBox>,
    /// Shows the prompt's actions while one of them has focus.
    pub(crate) prompt_focus: Option<FocusHandle>,
    /// Answer an approval the turn waits on.
    pub(crate) on_decide: Option<crate::tools::DecideHandler>,
    /// Approvals whose answer is on its way.
    pub(crate) deciding: Vec<conversation_model::schema::ApprovalId>,
    /// Approvals whose last answer did not go, each with why.
    pub(crate) refused: Vec<crate::view::RefusedDecision>,
    /// The typed confirm dialogs of the gates waiting.
    pub(crate) typed: Option<std::rc::Rc<crate::view::TypedDialogs>>,
    /// The built-in tools' rows.
    pub(crate) tool_rows: Option<std::rc::Rc<crate::ToolRegistry>>,
    /// The gates' cards.
    pub(crate) gates: std::rc::Rc<crate::GateRegistry>,
    /// The gate the dock points to, to frame its card.
    pub(crate) spot: Option<crate::view::pointer::GateSpot>,
    /// Open or close a call's detail beside the conversation; `None` when
    /// the layout has no room, and the detail shows in the turn.
    pub(crate) on_detail: Option<crate::tools::DetailHandler>,
    /// Open or close the text of a file that went with the prompt.
    pub(crate) on_file: Option<crate::files::FileHandler>,
    /// The call whose detail is open.
    pub(crate) opened: Option<conversation_model::schema::CallId>,
    /// The display widgets the view knows, and how the person sorted them.
    pub(crate) widgets: Option<crate::widgets::Shelf>,
    /// The view documents the turn wrote, drawn.
    pub(crate) previews: Vec<AnyElement>,
    /// How a written reply's reasoning shows.
    pub(crate) reasoning: crate::ReasoningDisplay,
}

/// An open edit field on a prompt.
pub(crate) struct EditBox {
    pub(crate) field: Entity<TextareaState>,
    pub(crate) on_save: Handler,
    pub(crate) on_cancel: Handler,
}

/// Render one turn. `last` is whether it is the newest, whose ending the
/// status bar shows instead of a note.
pub(crate) fn render_turn(
    index: usize,
    turn: &Turn,
    last: bool,
    copy: &ConversationCopy,
    mut controls: ReplyControls,
    text: Option<Entity<TextViewState>>,
    cx: &App,
) -> AnyElement {
    let mut row = v_flex()
        .id(ElementId::NamedInteger("turn".into(), index as u64))
        .w_full()
        .min_w_0()
        .gap_4();
    if turn.has_prompt() {
        let (on_edit, editing) = (controls.on_edit.take(), controls.editing.take());
        let focus = controls.prompt_focus.take();
        let files = crate::files::sent(index, turn, &copy.files, controls.on_file.take());
        row = row.children(files).child(match editing {
            Some(editing) => edit_box(index, editing, copy, cx).into_any_element(),
            // Files alone have no words to copy or edit.
            None if turn.prompt.is_empty() => div().into_any_element(),
            None => prompt(index, turn, copy, on_edit, focus).into_any_element(),
        });
    }
    let open = turn.state.is_open();
    let said = !shown(&turn.reply()).is_empty()
        || !turn.notices.is_empty()
        || turn.incomplete
        || !controls.previews.is_empty()
        || !turn.tools.is_empty()
        || controls.versions.is_some();
    let noted = turn.refusal.is_some()
        || matches!(turn.state, TurnState::Refused(_))
        || (!last && ending(turn, copy).is_some());
    if open || said || noted {
        row = row.child(reply(index, turn, last, copy, controls, text, cx));
    }
    if let Some(note) = &turn.divider_after {
        row = row.child(
            div()
                .id("turn-divider")
                .w_full()
                .pt_2()
                .border_t_1()
                .border_color(cx.theme().border)
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(note.clone())
                .spoken(ui::Role::Splitter, note.clone()),
        );
    }
    row.into_any_element()
}

/// The reply: thinking while nothing is written, the Markdown, notes, and
/// the action row once it has ended.
fn reply(
    index: usize,
    turn: &Turn,
    last: bool,
    copy: &ConversationCopy,
    mut controls: ReplyControls,
    shown: Option<Entity<TextViewState>>,
    cx: &App,
) -> impl IntoElement {
    let muted = cx.theme().muted_foreground;
    let mut column = v_flex()
        .id(ElementId::NamedInteger("reply".into(), index as u64))
        .w_full()
        .min_w_0()
        .gap_3();
    let text = turn.reply();
    let reasoning = turn.thinking();
    let display = controls.reasoning;
    if shown.is_some() && !reasoning.is_empty() && display != crate::ReasoningDisplay::Hidden {
        // Design 0.2: once the words come, the row says how long it thought
        // and opens to the reasoning. Its id is the reply's, so the open
        // state stays with this reply, per display ([`row_id`]).
        column = column.child(
            div().id("thought").child(
                ThinkingIndicator::new(
                    ElementId::NamedInteger(display.row_id().into(), index as u64),
                    OrbState::Reasoning,
                )
                .finished(true)
                .default_expanded(display == crate::ReasoningDisplay::Expanded)
                .label(copy.thought_for(turn.thought_ms))
                .reasoning(
                    div()
                        .w_full()
                        .min_w_0()
                        .text_sm()
                        .text_color(muted)
                        .whitespace_normal()
                        .child(reasoning.trim().to_owned()),
                ),
            ),
        );
    }
    let tool_controls = crate::tools::ToolControls {
        registry: controls.tool_rows.as_deref(),
        gates: &controls.gates,
        on_decide: controls.on_decide.as_ref(),
        deciding: &controls.deciding,
        refused: &controls.refused,
        on_detail: controls.on_detail.as_ref(),
        opened: controls.opened.as_ref(),
        typed: controls.typed.as_deref(),
        spot: controls.spot.as_ref(),
    };
    let tools = crate::tools::render_tools(turn, copy, &tool_controls, cx);
    column = column.children(tools);
    if turn.state.is_open()
        && shown.is_none()
        && turn.pending_approval().is_none()
        && turn.open_ask().is_none()
    {
        // A short "Thinking" while it works; the reasoning itself opens
        // from the row once the reply comes (CH02.8), never as raw text
        // running past the window's edge.
        let label = copy.thinking.clone();
        column = column.child(
            div()
                .id("thinking")
                .child(ThinkingIndicator::new("thinking-orb", OrbState::Reasoning).label(label)),
        );
    }
    let copy_code = copy.copy_code.clone();
    if let Some(shown) = &shown {
        column = column.child(
            // The kit's text view, set as the kit's thread sets a reply.
            div().w_full().min_w_0().child(
                reply_text(TextView::new(shown), cx)
                    .contained()
                    .code_block_actions(move |block, _, _| {
                        let code = block.code();
                        CopyButton::new(ElementId::Name(
                            format!("code-copy-{}", fingerprint(&code)).into(),
                        ))
                        .tooltip(copy_code.clone())
                        .accessibility_label(copy_code.clone())
                        .value(code)
                        .small()
                    }),
            ),
        );
    }
    // Display widgets sit at full column width under the reply's words,
    // in call order.
    if let Some(shelf) = &controls.widgets {
        column = column.children(shelf.render(turn, last, copy, cx));
    }
    column = column.children(std::mem::take(&mut controls.previews));
    for (n, notice) in turn.notices.iter().enumerate() {
        let words = SharedString::from(format!("{} ({})", copy.unknown, notice.kind));
        column = column.child(
            div()
                .id(ElementId::NamedInteger("turn-notice".into(), n as u64))
                .text_sm()
                .text_color(muted)
                .child(words.clone())
                .note(words),
        );
    }
    if turn.incomplete {
        let incomplete = copy.incomplete.clone();
        column = column.child(
            div()
                .id("turn-incomplete")
                .text_sm()
                .text_color(muted)
                .child(incomplete.clone())
                .note(incomplete),
        );
    }
    if let Some(refusal) = &turn.refusal {
        column = column.child(note("turn-note", None, refusal.clone().into(), muted));
    } else if let TurnState::Refused(message) = &turn.state {
        column = column.child(note("turn-note", None, or(message, &copy.refused), muted));
    } else if turn.state == TurnState::Stopped && !last {
        let stopped = copy.stopped.clone();
        column = column.child(note("turn-note", Some(IconName::Stop), stopped, muted));
    } else if !last && let Some(ending) = ending(turn, copy) {
        column = column.child(note("turn-note", None, ending, muted));
    }
    let ended = !turn.state.is_open();
    if ended && (shown.is_some() || controls.versions.is_some()) {
        let mut actions = vec![MessageAction::Copy];
        let mut bar = MessageActionBar::new(ElementId::NamedInteger(
            "reply-actions".into(),
            index as u64,
        ))
        // The kit's bar as it comes, in the app's own words (CHAT-29).
        .label(MessageActionLabel::Regenerate, copy.try_again.clone())
        .label(MessageActionLabel::Copy, copy.copy.clone())
        .text(text);
        if controls.on_regenerate.is_some() || controls.versions.is_some() {
            actions.push(MessageAction::Regenerate);
        }
        if let Some(on_regenerate) = controls.on_regenerate {
            bar = bar.on_regenerate(move |window, cx| on_regenerate(window, cx));
        }
        if let Some((count, current, on_version)) = controls.versions {
            bar = bar
                .versions(count)
                .version(current)
                .on_version_change(move |version, window, cx| on_version(version, window, cx));
        }
        column = column.child(bar.actions(actions));
    }
    column
}

/// Whether the model was asked something, and its whole reply shows nothing.
fn says_nothing(turn: &Turn) -> bool {
    turn.has_prompt()
        && shown(&turn.reply()).is_empty()
        && turn.tools.is_empty()
        && turn.asks.is_empty()
        && turn.approvals.is_empty()
        && turn.artifacts.is_empty()
        && turn.notices.is_empty()
        && !turn.incomplete
        && turn.refusal.is_none()
}

/// How a turn ended, in words, when it did not simply finish. The status
/// bar uses it for the last turn.
pub(crate) fn ending(turn: &Turn, copy: &ConversationCopy) -> Option<SharedString> {
    match &turn.state {
        _ if turn.retrying.is_some() => Some(copy.retrying.clone()),
        TurnState::Stopped => Some(copy.stopped.clone()),
        TurnState::Truncated => Some(copy.truncated.clone()),
        TurnState::Done if says_nothing(turn) => Some(copy.empty_reply.clone()),
        TurnState::Limited => Some(copy.limited.clone()),
        TurnState::Failed(message) => Some(session_failure(message, &copy.failed)),
        TurnState::Rejected(message) => Some(failure(message, &copy.failed)),
        _ => None,
    }
}

fn note(
    id: &'static str,
    icon: Option<IconName>,
    text: SharedString,
    color: ui::Hsla,
) -> impl IntoElement {
    h_flex()
        .id(id)
        .gap_1p5()
        .items_center()
        .text_sm()
        .text_color(color)
        .children(icon.map(|icon| Icon::new(icon).small().text_color(color)))
        .child(text.clone())
        .note(text)
}

pub(crate) const MISSING_MODEL: &str =
    "This model is unavailable. Choose another in New chat or install one in Settings.";
pub(crate) const PROVIDER_DOWN: &str =
    "The model didn’t respond. Check your connection or choose another model in New chat.";

pub(crate) fn failure(message: &str, fallback: &SharedString) -> SharedString {
    mapped_failure(message, || or(message, fallback))
}

pub(crate) fn session_failure(message: &str, fallback: &SharedString) -> SharedString {
    mapped_failure(message, || fallback.clone())
}

fn mapped_failure(message: &str, unknown: impl FnOnce() -> SharedString) -> SharedString {
    let lower = message.to_ascii_lowercase();
    if lower.contains("no space left") || lower.contains("disk is full") {
        "There’s no room to save this reply. Free up space before sending again.".into()
    } else if lower.contains("session failed and takes no more input") {
        "This conversation can’t accept messages. Start a new chat.".into()
    } else if lower.contains("no chat model")
        || lower.contains("is not installed")
        || lower.contains("is not available on this computer")
    {
        MISSING_MODEL.into()
    } else if lower.contains("provider unavailable") {
        PROVIDER_DOWN.into()
    } else if lower.contains("protocol error") || lower.contains("stream ended") {
        "The reply was interrupted. Check your connection and try again.".into()
    } else {
        unknown()
    }
}

fn or(message: &str, fallback: &SharedString) -> SharedString {
    if message.is_empty() {
        fallback.clone()
    } else {
        SharedString::from(message.to_owned())
    }
}

/// A short, stable key for a code block's copy button.
fn fingerprint(text: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

/// The reply as drawn: without an emphasis or code marker at its very end
/// that can only open a span, such as a reply stopped at `**`, which would
/// otherwise show as raw markup.
pub(crate) fn shown(text: &str) -> &str {
    let text = text.trim_end();
    let markers = text
        .bytes()
        .rev()
        .take_while(|byte| matches!(byte, b'*' | b'_' | b'~' | b'`'))
        .count();
    if markers == 0 {
        return text;
    }
    let rest = &text[..text.len() - markers];
    // A marker after a word can close a span; one at the start or after a
    // space can only open one.
    if rest.chars().next_back().is_none_or(char::is_whitespace) {
        rest.trim_end()
    } else {
        text
    }
}

/// An ended reply as drawn. "12." alone is an empty item of a numbered list
/// to Markdown, which draws nothing: "What is 7 plus 5?" would have no
/// answer. Such a mark in the last paragraph, with nothing after it, is
/// meant as words.
pub(crate) fn ended(text: &str) -> String {
    let start = text.rfind('\n').map_or(0, |at| at + 1);
    let (before, line) = text.split_at(start);
    let mark = line.trim();
    let digits = mark.trim_start_matches(|c: char| c.is_ascii_digit());
    let number = digits.len() < mark.len() && matches!(digits, "." | ")");
    let alone = before
        .lines()
        .next_back()
        .is_none_or(|l| l.trim().is_empty());
    if !alone || !(number || matches!(mark, "-" | "+")) {
        return text.to_owned();
    }
    let kept = &mark[..mark.len() - 1];
    let last = &mark[mark.len() - 1..];
    format!("{before}{kept}\\{last}")
}

#[cfg(test)]
mod tests {
    use super::{ended, failure, shown};

    #[test]
    fn unknown_session_diagnostics_use_the_supplied_copy() {
        for label in ["Closed", "Failed"] {
            assert_eq!(
                super::session_failure("unknown /private/detail", &label.into()).as_str(),
                label
            );
        }
    }

    #[test]
    fn internal_failures_keep_diagnostics_out_of_the_reply() {
        for reason in [
            "protocol error: stream ended before its closing frame",
            "provider unavailable: /private/details",
            "no chat model is installed",
            "The model secret/id is not available on this computer.",
            "No space left on device",
        ] {
            let text = failure(reason, &"Failed".into());
            assert_ne!(text.as_str(), reason);
            assert!(!text.contains('/'));
        }
    }

    #[test]
    fn a_number_alone_is_words_and_no_empty_list() {
        assert_eq!(ended("12."), "12\\.");
        assert_eq!(ended("7)"), "7\\)");
        assert_eq!(ended("-"), "\\-");
        assert_eq!(ended("The answer is:\n\n12."), "The answer is:\n\n12\\.");
        for kept in [
            "",
            "12",
            "1. One\n2.",
            "It is 12.",
            "1. One",
            "a\n-",
            "v1.2.",
        ] {
            assert_eq!(ended(kept), kept);
        }
    }

    #[test]
    fn an_opening_marker_at_the_end_is_not_drawn() {
        assert_eq!(shown("**"), "");
        assert_eq!(shown("Here is **"), "Here is");
        assert_eq!(shown("Run `"), "Run");
        assert_eq!(shown("a list\n\n*"), "a list");
        assert_eq!(shown("** "), "");
    }

    #[test]
    fn a_closing_marker_and_plain_text_are_kept() {
        assert_eq!(shown("**bold**"), "**bold**");
        assert_eq!(shown("Plain text."), "Plain text.");
        assert_eq!(shown(""), "");
    }
}
