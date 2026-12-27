// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Search (design CH-11): Isonomic UI's searchable list over the shell.
//! Before anything is typed it has the chats, newest first. Then the chats
//! by title and by what was said in them, with the line that has the words,
//! the projects, the artifacts, and what can be done with the words. Enter
//! opens; Escape closes. What is in it is in `results`.

mod results;

use ui::component::key_hint::KeyHint;
use ui::component::list::{List, ListState};
use ui::component::{ActiveTheme as _, FocusTrapElement as _, Sizable as _, Size, h_flex};
use ui::prelude::*;
use ui::{AnyElement, Entity, FocusHandle, Focusable as _, TestSupportExt as _, Window, div};

use super::{ChatShell, Place};
use crate::{copy, metrics};
use results::{Go, Results};

/// The open palette.
pub(super) struct Search {
    list: Entity<ListState<Results>>,
    trap: FocusHandle,
    /// Where focus was before it opened; it goes back there.
    return_focus: Option<FocusHandle>,
}

impl ChatShell {
    /// Whether the search palette is open.
    pub fn is_searching(&self) -> bool {
        self.search.is_some()
    }

    /// The rows of the open palette by id, for a test: not all are drawn.
    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub fn found_ids(&self, cx: &ui::App) -> Vec<ui::SharedString> {
        let search = self.search.as_ref();
        search.map_or_else(Vec::new, |s| s.list.read(cx).delegate().ids())
    }

    /// Open the search palette over the shell, focused.
    pub fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // They may have changed since their screen was open.
        self.load_artifacts(cx);
        let results = Results::new(self, cx);
        let return_focus = window.focused(cx);
        let list = cx.new(|cx| ListState::new(results, window, cx).searchable(true));
        window.focus(&list.focus_handle(cx), cx);
        self.search = Some(Search {
            list,
            trap: cx.focus_handle(),
            return_focus,
        });
        cx.notify();
    }

    /// Close the search palette and give focus back to where it was.
    pub fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(search) = self.search.take() {
            let back = search
                .return_focus
                .unwrap_or_else(|| self.focus_handle.clone());
            window.focus(&back, cx);
            cx.notify();
        }
    }

    /// Do what a row says.
    fn run_found(&mut self, go: Go, window: &mut Window, cx: &mut Context<Self>) {
        self.close_search(window, cx);
        match go {
            Go::Place(Place::Chat(id), Some(turn))
                if self.sessions.iter().any(|chat| chat.id == id) =>
            {
                self.open_session_at(id, &turn, window, cx);
            }
            Go::Place(place, _) => {
                self.go_to(&place, window, cx);
            }
        }
    }

    /// The palette over the whole shell, on a scrim that closes it.
    pub(super) fn render_search(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let search = self.search.as_ref()?;
        let hints = copy::PALETTE_HINTS.map(|(cap, spoken, label)| {
            let cap = KeyHint::text(cap, spoken);
            h_flex().gap_1().child(cap).child(label)
        });
        let typed = search.list.read(cx).delegate().typed();
        let reading = (typed && self.is_reading_words()).then(|| {
            let note = div().id("search-reading").ml_auto();
            note.child(copy::STILL_READING).test_support()
        });
        let theme = cx.theme();
        let palette = div()
            .id("search-palette")
            .w(metrics::palette_width())
            .max_w_full()
            .flex()
            .flex_col()
            .rounded(theme.radius_lg)
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .shadow_lg()
            .overflow_hidden()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                List::new(&search.list)
                    .h_auto()
                    .max_h(metrics::palette_height())
                    .p_1()
                    .with_size(Size::Large)
                    .search_placeholder(copy::SEARCH_PLACEHOLDER),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .px_3()
                    .py_1p5()
                    .border_t_1()
                    .border_color(theme.border)
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .children(hints)
                    .children(reading),
            )
            // Tab stays in it.
            .focus_trap("search-trap", &search.trap)
            .test_support();
        Some(
            div()
                .id("search-scrim")
                .absolute()
                .inset_0()
                .flex()
                .items_start()
                .justify_center()
                .pt(metrics::palette_top())
                .bg(theme.overlay)
                .on_click(cx.listener(|this, _, window, cx| this.close_search(window, cx)))
                .child(palette)
                .into_any_element(),
        )
    }
}
