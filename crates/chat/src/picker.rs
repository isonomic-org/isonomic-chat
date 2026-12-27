// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The model picker of a composer that starts a chat (CH-01, CH-06): the
//! kit's picker at its defaults, in the composer's row of controls just
//! before Send, with the models on this computer, then the hosted ones.

use ui::extra::model_picker::{ModelOption as PickerOption, ModelPicker};
use ui::prelude::*;
use ui::{AnyElement, App, Entity, SharedString, WeakEntity, Window, div};

use crate::composer::Composer;
use crate::{ChatShell, copy, metrics};
use conversation_model::{Availability, ModelCatalog};

/// What sits in a composer's trailing slot: the picker, once there are
/// models to pick from.
pub(crate) struct ModelSlot {
    shell: WeakEntity<ChatShell>,
}

impl ModelSlot {
    /// Puts the model picker in `composer`, for the chats it starts.
    pub(crate) fn fill(composer: &Entity<Composer>, shell: WeakEntity<ChatShell>, cx: &mut App) {
        let slot = cx.new(|_| Self { shell });
        composer.update(cx, |composer, cx| {
            composer.set_trailing(Some(slot.into()), cx)
        });
    }
}

impl Render for ModelSlot {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(shell) = self.shell.upgrade() else {
            return div().into_any_element();
        };
        let shell = shell.read(cx);
        match shell.catalog().filter(|c| !c.options().is_empty()) {
            Some(catalog) if !shell.models_failed() => {
                picker(catalog, shell.model_for_new_chat(), self.shell.clone())
            }
            _ => div().into_any_element(),
        }
    }
}

/// The picker: each model with one line on what it means to pick it.
/// Picking one that is not installed asks the window to install it.
fn picker(
    catalog: &ModelCatalog,
    selected: Option<String>,
    shell: WeakEntity<ChatShell>,
) -> AnyElement {
    let recommended = catalog.recommended().map(|o| o.id.clone());
    let mut picker = ModelPicker::new("model-picker").align_end(true);
    // A provider can list hundreds, and the menu does not scroll (O35): typing
    // narrows it.
    if catalog.options().len() > metrics::PICKER_SEARCH_FROM {
        picker = picker.searchable(copy::MODEL_SEARCH);
    }
    // The menu starts a group wherever the name of the group changes.
    let (away, here): (Vec<_>, Vec<_>) = catalog.options().iter().partition(|o| o.remote);
    for option in here.into_iter().chain(away) {
        let note = match option.availability {
            Availability::NotInstalled => Some(copy::MODEL_NOT_INSTALLED),
            Availability::Downloading => Some(copy::MODEL_DOWNLOADING),
            Availability::Unavailable => Some(copy::MODEL_UNAVAILABLE),
            _ if recommended.as_deref() == Some(option.id.as_str()) => {
                Some(copy::MODEL_RECOMMENDED)
            }
            _ => None,
        };
        let (group, means) = match option.remote {
            true => (copy::HOSTED, copy::sent_to(option.provider()).into()),
            false => (copy::LOCAL, SharedString::from(copy::MODEL_LOCAL)),
        };
        // Where the message goes is said whatever else there is to say.
        let line = match note {
            Some(note) if option.remote => format!("{note} \u{b7} {means}").into(),
            Some(note) => note.into(),
            None => means,
        };
        let entry = PickerOption::new(option.id.clone(), option.name.clone());
        picker = picker.model(entry.provider(group).tagline(line));
    }
    if let Some(selected) = selected {
        picker = picker.value(selected);
    }
    picker
        .on_change(move |id: &SharedString, _, cx| {
            let _ = shell.update(cx, |shell, cx| shell.choose_model(id.to_string(), cx));
        })
        .into_any_element()
}
