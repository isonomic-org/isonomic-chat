// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The kit's few timings and layout sizes. Colours, type and spacing come
//! from the theme.

use std::time::Duration;
use ui::{Pixels, px};

/// The longest a session's log is read when opening a conversation, before
/// the load fails with Try again.
pub(crate) fn fold_limit() -> Duration {
    Duration::from_secs(10)
}

/// How long to wait for the event after a fork point, which may not exist.
pub(crate) fn glance() -> Duration {
    Duration::from_millis(250)
}

/// Widest the column of turns, the status bar and the composer grow.
pub(crate) fn column_width() -> Pixels {
    px(720.)
}

/// How far below the top of the conversation a gate the person asked to
/// see comes to rest.
pub(crate) fn gate_margin() -> Pixels {
    px(32.)
}

/// Widest a dashboard of several columns grows, such as the workers'.
pub(crate) fn wide_width() -> Pixels {
    px(1080.)
}

/// Widest a prompt's bubble grows before its text wraps.
pub(crate) fn bubble_width() -> Pixels {
    px(560.)
}

/// A prompt bubble's corner radius (design 0.2: 18).
pub(crate) fn bubble_radius() -> Pixels {
    px(18.)
}

/// A prompt bubble's side padding (design 0.2: 16, less its 1 px border).
pub(crate) fn bubble_pad_x() -> Pixels {
    px(15.)
}

/// See [`bubble_pad_x`].
pub(crate) fn bubble_pad_y() -> Pixels {
    px(9.)
}

/// Line height of body text (16 / 24).
pub(crate) fn text_line() -> Pixels {
    px(24.)
}

/// Every heading in a reply (design 0.2 has one level, 18 / 28).
pub(crate) fn heading_size() -> Pixels {
    px(18.)
}

/// How far a bulleted item's text is set in (design 0.2: 21).
pub(crate) fn bullet_indent() -> Pixels {
    px(21.)
}

/// The space between a bullet and its text: with the bullet's own width,
/// it starts 4 in (design 0.2: 4, a 7 wide bullet, 10).
pub(crate) fn bullet_gap() -> Pixels {
    px(10.)
}

/// How far a numbered item's text is set in (design 0.2: 28).
pub(crate) fn ordered_indent() -> Pixels {
    px(28.)
}

/// The space between a number and its text (design 0.2: 10).
pub(crate) fn ordered_gap() -> Pixels {
    px(10.)
}

/// An icon button under a prompt or a reply (28 x 28).
pub(crate) fn icon_button() -> Pixels {
    px(28.)
}

/// The icon in such a button.
pub(crate) fn icon_size() -> Pixels {
    px(16.)
}

/// Width of the field that edits a sent prompt.
pub(crate) fn edit_width() -> Pixels {
    px(560.)
}

/// At most this many characters of one value on an approval card.
const DETAIL_CHARS: usize = 160;

/// A value cut to fit one line of an approval card, with an ellipsis.
pub(crate) fn clip(value: &str) -> String {
    let value = value.trim();
    match value.char_indices().nth(DETAIL_CHARS) {
        Some((cut, _)) => format!("{}…", value[..cut].trim_end()),
        None => value.to_owned(),
    }
}

/// How many times in a row a session the engine cannot serve now is asked
/// for again before the person is told: about half a minute, longer than an
/// engine takes to stop.
pub(crate) const FAULTS_IN_A_ROW: u32 = 7;

/// How long to wait before following a session again after its stream
/// ended: a quarter second, doubling with each try, at most eight seconds.
pub(crate) fn reconnect_wait(tries: u32) -> Duration {
    let millis = 250u64.saturating_mul(1 << tries.min(5));
    Duration::from_millis(millis.min(8_000))
}

/// How long after a change to it a draft is kept.
pub(crate) fn draft_wait() -> Duration {
    Duration::from_millis(500)
}

/// How long until a message being sent elsewhere is looked at again: by
/// then it went, or nobody knows.
pub(crate) fn unsure_wait() -> Duration {
    Duration::from_secs(conversation_host::unsent::UNSURE_AFTER + 1)
}

/// The most updates folded into a thread in one step. Updates that
/// already wait, as a long session's do when it opens, are folded
/// together up to this many.
pub(crate) const UPDATE_BATCH: usize = 512;

/// How tall a chart the model shows is drawn, at full column width.
pub(crate) fn widget_chart_height() -> Pixels {
    px(220.)
}

/// Tallest a preview of a view document grows in the thread; taller
/// content scrolls inside it.
pub(crate) fn preview_max_height() -> Pixels {
    px(640.)
}

/// How long after a change by hand an artifact is kept.
pub(crate) fn edit_wait() -> std::time::Duration {
    std::time::Duration::from_secs(1)
}

/// The least height of an artifact's text in its panel.
pub(crate) fn artifact_height() -> Pixels {
    px(480.)
}

/// The height of an artifact's editor in a window this tall: what is left
/// under the bars and its own head.
pub(crate) fn editor_height(window: Pixels) -> Pixels {
    (window - px(200.)).max(px(320.))
}

/// How many previews in one conversation draw their view live at once;
/// the others offer to show theirs.
pub(crate) const LIVE_PREVIEWS: usize = 4;

/// How many lines of a file's text show before the rest is asked for.
pub(crate) const FILE_LINES: usize = 200;

/// How long a turn that was gone to is marked.
pub(crate) fn mark_time() -> Duration {
    Duration::from_secs(3)
}

/// The most height the files that cannot go take over the composer: two
/// rows of them, and a part of the third.
pub(crate) fn troubles_height() -> Pixels {
    px(148.)
}

#[cfg(test)]
mod tests {
    use super::reconnect_wait;
    use std::time::Duration;

    #[test]
    fn the_wait_doubles_and_stops_growing() {
        assert_eq!(reconnect_wait(0), Duration::from_millis(250));
        assert_eq!(reconnect_wait(1), Duration::from_millis(500));
        assert_eq!(reconnect_wait(5), Duration::from_millis(8_000));
        assert_eq!(reconnect_wait(30), Duration::from_millis(8_000));
    }
}
