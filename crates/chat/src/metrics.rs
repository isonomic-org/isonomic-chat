// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chat's layout sizes, from the version 0.2 design reference
//! (`docs/design/v0.2/`). Colours, type and spacing come from the theme;
//! the few sizes that belong to Chat's layout live here and nowhere else.

use ui::{Edges, Pixels, px};

/// Width of the sidebar, inside the first panel.
pub(crate) fn sidebar_width() -> Pixels {
    px(236.)
}

/// Width of the rail at the window's left edge.
pub(crate) fn rail_width() -> Pixels {
    px(52.)
}

/// A button on the rail, and the icon in it.
pub(crate) fn rail_button() -> Pixels {
    px(36.)
}

/// See [`rail_button`].
pub(crate) fn rail_icon() -> Pixels {
    px(20.)
}

/// Height of the bar above the panels.
pub(crate) fn title_bar_height() -> Pixels {
    px(44.)
}

/// Where the bar's first button starts, clear of the window's controls.
pub(crate) fn title_bar_inset() -> Pixels {
    px(88.)
}

/// The space between the rail and the first panel, and above the panels.
pub(crate) fn panel_inset() -> Pixels {
    px(4.)
}

/// A panel's border. It counts in the panel's width, so each panel's
/// share starts from both of its borders.
pub(crate) fn panel_border() -> Pixels {
    px(1.)
}

/// The space between the two panels, and around them at the right and
/// the bottom.
pub(crate) fn panel_gap() -> Pixels {
    px(8.)
}

/// From a pane's edge to its title in the bar.
pub(crate) fn pane_title_inset() -> Pixels {
    px(22.)
}

/// Width of the sheet that takes the second pane's place, in a window as
/// wide or wider.
pub(crate) fn sheet_width() -> Pixels {
    px(640.)
}

/// Narrower than this, the second pane closes: two panes beside the rail
/// and the sidebar would each fall under 480.
pub(crate) fn second_pane_breakpoint() -> Pixels {
    px(1280.)
}

/// Width of the settings' own sidebar (design 0.2 `Settings · General`).
pub(crate) fn settings_sidebar_width() -> Pixels {
    px(236.)
}

/// Width of the home column, the thread column and the composer.
pub(crate) fn content_max_width() -> Pixels {
    px(720.)
}

/// Home's bottom padding, which lifts its column above true centre.
pub(crate) fn home_lift() -> Pixels {
    px(140.)
}

/// A session row's status dot.
pub(crate) fn status_dot() -> Pixels {
    px(6.)
}

/// Width of the search palette.
pub(crate) fn palette_width() -> Pixels {
    px(640.)
}

/// Distance of the search palette from the top of the window.
pub(crate) fn palette_top() -> Pixels {
    px(96.)
}

/// Longest generated title, in characters.
pub(crate) const TITLE_MAX_CHARS: usize = 48;

/// Narrower than this, the sidebar closes: the rail, the sidebar and the
/// 720 column, with 16 on each side, no longer fit.
pub(crate) fn sidebar_breakpoint() -> Pixels {
    px(1040.)
}

/// Height of the row under home's composer, which holds the model picker.
pub(crate) fn footer_height() -> Pixels {
    px(28.)
}

/// Width of the model picker's menu (design B).
pub(crate) fn model_picker_width() -> Pixels {
    px(380.)
}

/// Width of an empty state.
pub(crate) fn empty_width() -> Pixels {
    px(360.)
}

/// Width an empty state's description wraps at.
pub(crate) fn empty_text_width() -> Pixels {
    px(300.)
}

/// An empty state's icon tile, and the icon in it.
pub(crate) fn empty_tile() -> Pixels {
    px(44.)
}

/// The icon in an empty state's tile.
pub(crate) fn empty_icon() -> Pixels {
    px(22.)
}

/// An empty state's padding above and below.
pub(crate) fn empty_padding_y() -> Pixels {
    px(28.)
}

/// An icon button in the bar and the sidebar (28 × 28).
pub(crate) fn icon_button() -> Pixels {
    px(28.)
}

/// The box a row's status dot sits in.
pub(crate) fn status_box() -> Pixels {
    px(20.)
}

/// Width of a row's and the title's menu.
pub(crate) fn menu_width() -> Pixels {
    px(220.)
}

/// Width of the dialog that asks before a chat is deleted (design 0.2
/// `SessionMenu/05_DeleteConfirm`).
pub(crate) fn confirm_width() -> Pixels {
    px(440.)
}

/// Width of the inline rename field.
pub(crate) fn rename_width() -> Pixels {
    px(300.)
}

/// How long after something was said its words are read for search: a
/// screen that opens comes first.
pub(crate) fn words_wait() -> std::time::Duration {
    std::time::Duration::from_secs(1)
}

/// The rest between two chats whose words are read.
pub(crate) fn words_rest() -> std::time::Duration {
    std::time::Duration::from_millis(5)
}

/// How long one chat's words may take to read, before the next is.
pub(crate) fn words_limit() -> std::time::Duration {
    std::time::Duration::from_secs(10)
}

/// How long to wait before reading again what the engine could not answer
/// yet: a quarter second, doubling with each try, at most eight seconds.
pub(crate) fn read_again(tries: u32) -> std::time::Duration {
    std::time::Duration::from_millis(250 << tries.min(5))
}

/// How long the window has to say that it could not keep a setting, before
/// the settings of an earlier Chat are noted as moved.
pub(crate) fn settings_kept() -> std::time::Duration {
    std::time::Duration::from_secs(1)
}

/// How often a model on its way is asked for its state.
pub(crate) fn model_poll() -> std::time::Duration {
    std::time::Duration::from_secs(1)
}

/// How old the model list may be when home or the settings are drawn before
/// it is asked for again: long enough that drawing does not ask each time.
pub(crate) fn models_stale() -> std::time::Duration {
    std::time::Duration::from_secs(5)
}

/// The model picker gets a search field past this many models.
pub(crate) const PICKER_SEARCH_FROM: usize = 10;

/// Polls to wait for the window to start a download Chat asked for, before
/// Chat stops asking after it (one minute at `model_poll`).
pub(crate) const ASK_POLLS: u32 = 60;

/// A sidebar row's height (design 0.2 `SidebarNavItem`, `SidebarSessionRow`).
pub(crate) fn row_height() -> Pixels {
    px(32.)
}

/// The space between sidebar rows, and between its groups.
pub(crate) fn row_gap() -> Pixels {
    px(1.)
}

fn edges(top: f32, right: f32, bottom: f32, left: f32) -> Edges<Pixels> {
    Edges {
        top: px(top),
        right: px(right),
        bottom: px(bottom),
        left: px(left),
    }
}

/// The sidebar's header and footer padding: 10 top, 8 sides.
pub(crate) fn header_padding() -> Edges<Pixels> {
    edges(10., 8., 0., 8.)
}

/// The sidebar's content padding: 8 at the sides, 10 under the last row.
pub(crate) fn content_padding() -> Edges<Pixels> {
    edges(0., 8., 10., 8.)
}

/// A sidebar group: 8 above its label. Its rows keep the content's 8
/// from the edge, as the nav rows do; the label's own inset is Isonomic UI's.
pub(crate) fn group_padding() -> Edges<Pixels> {
    edges(8., 0., 0., 0.)
}

/// The most height the search palette's rows take.
pub(crate) fn palette_height() -> Pixels {
    px(420.)
}

/// The height of a search palette row with a line under its name.
pub(crate) fn palette_tall_row() -> Pixels {
    px(52.)
}

/// A search palette row's height.
pub(crate) fn palette_row() -> Pixels {
    px(36.)
}

/// A model picker row's padding: 8 top and bottom, 10 sides.
pub(crate) fn picker_row_padding() -> Edges<Pixels> {
    edges(8., 10., 8., 10.)
}

/// The gap inside a model picker row.
pub(crate) fn picker_row_gap() -> Pixels {
    px(12.)
}

/// The home greeting's size and line height (design 0.2: 34 / 42).
pub(crate) fn greeting_size() -> Pixels {
    px(34.)
}

/// See [`greeting_size`].
pub(crate) fn greeting_line() -> Pixels {
    px(42.)
}

/// How many chats a list shows at first, and how many Show more adds.
pub(crate) const ROWS: usize = 50;

/// How many chats changed lately are asked whether a reply was under way
/// when Chat last stopped.
pub(crate) const WOKEN: usize = 20;

/// Width of Projects and of a project's page.
pub(crate) fn projects_width() -> Pixels {
    px(960.)
}

/// Width of a project's card: three to a row at full width.
pub(crate) fn project_card_width() -> Pixels {
    px(309.)
}

/// How many artifacts are drawn at first, and how many Show more adds.
pub(crate) const TILES: usize = 48;

/// How many lines of its text an artifact's tile shows.
pub(crate) const TILE_LINES: usize = 6;

/// Height of those lines.
pub(crate) fn tile_preview_height() -> Pixels {
    px(120.)
}

/// Width a project's composer and chats start from; they take what is
/// left, and the column beside them goes under when it does not fit.
pub(crate) fn project_middle_width() -> Pixels {
    px(400.)
}

/// Width of the column beside a project's chats.
pub(crate) fn project_side_width() -> Pixels {
    px(260.)
}

/// The most height a project's list of files takes before it scrolls.
pub(crate) fn project_files_height() -> Pixels {
    px(320.)
}

/// Width of the dialog a project's instructions are written in.
pub(crate) fn project_dialog_width() -> Pixels {
    px(560.)
}

/// How often a chat is asked whether its turn is open, while no answer
/// comes.
pub(crate) const LOOKS: u32 = 8;

/// How many chats keep their conversation open out of sight. Each open one
/// holds two of the engine's subscriptions, of the 128 it allows an app.
pub(crate) const KEPT_CHATS: usize = 8;
