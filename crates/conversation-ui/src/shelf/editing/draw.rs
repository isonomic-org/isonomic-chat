// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The editor of an artifact in its panel.

use super::{EditState, Editing, Surface};
use crate::metrics;
use crate::shelf::{ArtifactShelf, ShelfCopy, file_words};
use conversation_host::kept::KeptArtifact;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::input::Editor;
use ui::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use ui::prelude::*;
use ui::{AnyElement, App, Entity, TestSupportExt as _, Window};

/// The editor, with what it is, how it is doing and Done over it. `other`
/// draws the newest text, for when someone else wrote it.
pub(in crate::shelf) fn draw(
    shelf: &Entity<ArtifactShelf>,
    artifact: &KeptArtifact,
    editing: &Editing,
    copy: &ShelfCopy,
    other: Option<AnyElement>,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let button = &shelf.read(cx).button;
    let act = |act: fn(&mut ArtifactShelf, &str, &mut Context<ArtifactShelf>)| {
        let (shelf, id) = (shelf.clone(), artifact.id.clone());
        move |_: &ui::ClickEvent, _: &mut Window, cx: &mut App| {
            shelf.update(cx, |shelf, cx| act(shelf, &id, cx));
        }
    };
    let said = match editing.state {
        EditState::Kept => copy.kept.clone(),
        EditState::Keeping => copy.keeping.clone(),
        EditState::Failed => editing.why.clone().unwrap_or(copy.not_kept.clone()),
        EditState::Changed => copy.changed.clone(),
    };
    let buttons = match editing.state {
        // The other text is on its way, or could not be read.
        EditState::Changed if !editing.has_other(artifact) => vec![
            Button::new("edit-read-again")
                .label(copy.try_again.clone())
                .track_focus(button)
                .on_click(act(|shelf, id, cx| shelf.read(id, cx))),
        ],
        EditState::Changed => vec![
            Button::new("edit-keep-mine")
                .label(copy.keep_mine.clone())
                .track_focus(button)
                .on_click(act(|shelf, id, cx| shelf.choose(id, true, cx))),
            Button::new("edit-take-other")
                .label(copy.take_other.clone())
                .on_click(act(|shelf, id, cx| shelf.choose(id, false, cx))),
        ],
        EditState::Failed => vec![
            Button::new("edit-again")
                .label(copy.try_again.clone())
                .track_focus(button)
                .on_click(act(|shelf, id, cx| shelf.keep(id, true, cx))),
            Button::new("edit-discard")
                .label(copy.discard.clone())
                .on_click(act(|shelf, id, cx| shelf.choose(id, false, cx))),
        ],
        _ => {
            let (stop, button) = (
                act(|shelf, id, cx| shelf.stop_editing(id, cx)),
                button.clone(),
            );
            vec![
                Button::new("edit-done")
                    .primary()
                    .label(copy.done.clone())
                    .track_focus(&button)
                    .on_click(move |event, window, cx| {
                        // The button that opens the editor takes its place.
                        button.focus(window, cx);
                        stop(event, window, cx);
                    }),
            ]
        }
    };
    let words = file_words(&copy.kind(artifact.kind), &said);
    let head = h_flex()
        .w_full()
        .gap_2()
        .justify_between()
        .child(
            v_flex()
                .min_w_0()
                .child(div_title(artifact.title.clone()))
                .child(
                    ui::div()
                        .id("edit-state")
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(words.clone())
                        .test_support(),
                ),
        )
        .child(h_flex().flex_none().gap_2().children(buttons));
    let name = ShelfCopy::filled(&copy.edit_label, "title", &artifact.title);
    // Both editors scroll by themselves, and fill what they are given.
    let height = match other {
        Some(_) => metrics::artifact_height(),
        None => metrics::editor_height(window.viewport_size().height),
    };
    let surface = match &editing.surface {
        Surface::Pages(pages) => ui::div()
            .id("edit-document")
            .w_full()
            .h(height)
            .child(pages.element(cx))
            .test_support()
            .into_any_element(),
        Surface::Code(code) => Editor::new(code)
            .h(height)
            .accessibility_label(name)
            .into_any_element(),
    };
    // The editors keep Tab for themselves: the way out by keyboard.
    let leave = {
        let (keep, button) = (
            act(|shelf, id, cx| shelf.keep(id, true, cx)),
            button.clone(),
        );
        move |event: &ui::KeyDownEvent, window: &mut Window, cx: &mut App| {
            let stroke = &event.keystroke;
            if stroke.modifiers.secondary(cx) && stroke.key == "s" {
                keep(&ui::ClickEvent::default(), window, cx);
                button.focus(window, cx);
                cx.stop_propagation();
            }
        }
    };
    let other = other.map(|other| {
        v_flex()
            .w_full()
            .gap_2()
            .pt_4()
            .border_t_1()
            .border_color(theme.border)
            .child(ui::div().text_sm().font_medium().child(copy.newest.clone()))
            .child(other)
    });
    v_flex()
        .id("artifact-editor")
        .w_full()
        .gap_4()
        .child(head)
        .child(
            ui::div()
                .w_full()
                .id("artifact-editor-text")
                .track_focus(&editing.focus)
                .on_key_down(leave)
                .child(surface)
                .test_support(),
        )
        .children(other)
        .into_any_element()
}

fn div_title(title: String) -> impl IntoElement {
    ui::div().font_medium().truncate().child(title)
}
