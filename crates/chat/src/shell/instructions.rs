// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Settings › General › Instructions for every chat: one text box, kept
//! when the person leaves it. New chats get them through Chat's own presets
//! ([`preset`](crate::preset)); a chat begun before keeps its own. Text
//! over the limit stays in the box, marked, and is not kept until it is
//! shorter.

use conversation_sdk::KeptPresets;
use ui::component::input::{InputEvent, Textarea, TextareaState};
use ui::component::setting::{SettingField, SettingItem};
use ui::prelude::*;
use ui::{Axis, Entity, SharedString, Subscription, Window};

use super::ChatShell;
use crate::settings::{INSTRUCTIONS, Told};
use crate::{copy, preset};

/// The text box, and what became of its text.
#[derive(Default)]
pub(super) struct Instructions {
    field: Option<(Entity<TextareaState>, Subscription)>,
    /// The kept text the box was last given.
    shown: SharedString,
    presets: Option<KeptPresets>,
    /// The text the presets are derived from.
    told: Told,
}

impl Instructions {
    /// Derive the presets from `text` from now on.
    pub(super) fn tell(&self, text: String) {
        *self.told.borrow_mut() = Some(text);
    }
}

impl ChatShell {
    /// Run new chats on `presets`, which carry the instructions: they are
    /// derived again, from `told`, when those change.
    pub fn set_presets(&mut self, presets: KeptPresets, told: Told, cx: &mut Context<Self>) {
        let kept = INSTRUCTIONS.get(cx);
        *told.borrow_mut() = (!kept.is_empty()).then_some(kept);
        self.screens.general.instructions.told = told;
        self.screens.general.instructions.presets = Some(presets);
        self.give_presets(cx);
    }

    /// Whether the engine did not take Chat's own presets.
    pub fn instructions_refused(&self) -> bool {
        let presets = self.screens.general.instructions.presets.as_ref();
        presets.is_some_and(KeptPresets::refused)
    }

    /// The text box, once Settings was drawn.
    pub fn instructions_field(&self) -> Option<&Entity<TextareaState>> {
        let field = self.screens.general.instructions.field.as_ref();
        field.map(|(field, _)| field)
    }

    /// The instructions are `text` now.
    pub(super) fn instructions_changed(&mut self, text: &str, cx: &mut Context<Self>) {
        self.screens.general.instructions.tell(text.to_owned());
        self.refresh_presets(cx);
        cx.notify();
    }

    /// What the presets are derived from changed: derive them again.
    pub(super) fn refresh_presets(&self, cx: &mut Context<Self>) {
        if let Some(presets) = &self.screens.general.instructions.presets {
            presets.refresh();
            self.give_presets(cx);
        }
    }

    /// Whether the engine did not take the presets of the chats in a
    /// project.
    pub(super) fn project_refused(&self, id: &str) -> bool {
        let presets = self.screens.general.instructions.presets.as_ref();
        presets.is_some_and(|presets| presets.refused_as(&preset::of_project(id)))
    }

    /// Have the engine take the presets now, and say if it did not.
    fn give_presets(&self, cx: &mut Context<Self>) {
        let Some(presets) = &self.screens.general.instructions.presets else {
            return;
        };
        let ready = presets.ready();
        cx.spawn(async move |this, cx| {
            // An engine that is away is asked again before the next request.
            let _ = ready.await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    /// Before each draw: make the text box when Settings shows, give it the
    /// instructions when they changed elsewhere, and keep what was typed
    /// when Settings closes under it.
    pub(super) fn prepare_instructions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.route != super::Route::Settings {
            return self.keep_instructions(cx);
        }
        let kept = SharedString::from(INSTRUCTIONS.get(cx));
        let state = &mut self.screens.general.instructions;
        if let Some((field, _)) = &state.field {
            if state.shown != kept {
                // What the person is writing is never replaced.
                if field.read(cx).value() == state.shown {
                    field.update(cx, |field, cx| field.set_value(kept.clone(), window, cx));
                }
                state.shown = kept;
            }
            return;
        }
        let field = cx.new(|cx| {
            let field = TextareaState::new(window, cx).auto_grow(3, 10);
            field.default_value(kept.clone())
        });
        let events = cx.subscribe_in(&field, window, |shell, _, event, _, cx| match event {
            InputEvent::Blur => shell.keep_instructions(cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        });
        state.field = Some((field, events));
        state.shown = kept;
    }

    /// Keep the text box's text, unless it is over the limit.
    fn keep_instructions(&mut self, cx: &mut Context<Self>) {
        let Some(field) = self.instructions_field() else {
            return;
        };
        // The database takes no zero characters.
        let text = field.read(cx).value().replace('\0', "");
        let state = &mut self.screens.general.instructions;
        if state.shown == text || text.chars().count() > preset::INSTRUCTIONS_LIMIT {
            return;
        }
        state.shown = text.clone().into();
        let _ = INSTRUCTIONS.set(text, cx);
    }

    pub(super) fn instructions_item(&self, cx: &mut Context<Self>) -> Option<SettingItem> {
        let field = self.instructions_field()?.clone();
        let text = field.read(cx).value();
        let used = text.chars().count();
        let cut = preset::local_part(&text) != text.trim();
        let hint = copy::instructions_hint(used, preset::INSTRUCTIONS_LIMIT, cut);
        let over = used > preset::INSTRUCTIONS_LIMIT;
        let field = SettingField::<SharedString>::render(move |options, _, _| {
            Textarea::new(&field)
                .invalid(over)
                .disabled(options.is_disabled())
                .aria_label(copy::INSTRUCTIONS)
        });
        let item = SettingItem::new(copy::INSTRUCTIONS, field).description(hint);
        Some(item.layout(Axis::Vertical))
    }
}
