// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What is asked about a project in a dialog: its name and the line about
//! it, its instructions, and whether to delete it and its chats.

use ui::component::WindowExt as _;
use ui::component::button::{Button, ButtonVariant, ButtonVariants as _};
use ui::component::dialog::{DialogAction, DialogClose, DialogFooter};
use ui::component::input::{Input, InputState, Textarea, TextareaState};
use ui::component::radio::RadioGroup;
use ui::component::v_flex;
use ui::extra::labelled_field::LabelledField;
use ui::prelude::*;
use ui::{Entity, SharedString, Window, div};

use std::cell::Cell;
use std::rc::Rc;

use crate::copy::projects as copy;
use crate::preset::{
    PROJECT_ABOUT_LIMIT, PROJECT_INSTRUCTIONS_LIMIT, PROJECT_NAME_LIMIT, local_reads_all,
};
use crate::store::projects::{Project, ProjectChange};
use crate::{ChatShell, metrics};

/// A field's text as it is kept: the database takes no zero characters.
pub(in crate::shell) fn kept(text: &str) -> String {
    text.replace('\0', "").trim().to_owned()
}

pub(in crate::shell) fn over(text: &str, limit: usize) -> bool {
    text.chars().count() > limit
}

pub(in crate::shell) fn footer(ok: &'static str) -> DialogFooter {
    DialogFooter::new()
        .child(
            DialogClose::new().child(
                Button::new("project-cancel")
                    .outline()
                    .label(crate::copy::CANCEL),
            ),
        )
        .child(DialogAction::new().child(Button::new("project-ok").primary().label(ok)))
}

impl ChatShell {
    /// Ask for a new project's name and one line about it.
    pub fn ask_new_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_project(None, window, cx);
    }

    /// Ask for a project's new name and line.
    pub fn ask_rename_project(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(project) = self.projects.get(id).cloned() {
            self.ask_project(Some(project), window, cx);
        }
    }

    fn ask_project(
        &mut self,
        project: Option<Project>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let known = project.clone().unwrap_or_default();
        let name = cx.new(|cx| InputState::new(window, cx).default_value(known.name));
        let about = cx.new(|cx| InputState::new(window, cx).default_value(known.about));
        let first = name.clone();
        let id = project.map(|project| project.id);
        let shell = cx.entity().downgrade();
        // Whether it was to be saved with no name.
        let unnamed = Rc::new(Cell::new(false));
        window.open_dialog(cx, move |dialog, _, cx| {
            let (title, ok) = match &id {
                Some(_) => (copy::RENAME_TITLE, copy::SAVE),
                None => (copy::NEW, copy::CREATE),
            };
            let field = |key: &'static str, label, state: &Entity<InputState>, limit| {
                let text = kept(&state.read(cx).value());
                let error = over(&text, limit).then(|| copy::TOO_LONG.into());
                LabelledField::new(key, label)
                    .input(Input::new(state).id(SharedString::from(format!("{key}-field"))))
                    .error(error)
            };
            let mut named = field("project-name", copy::NAME, &name, PROJECT_NAME_LIMIT);
            if unnamed.get() && kept(&name.read(cx).value()).is_empty() {
                named = named.error(Some(copy::NAME_NEEDED.into()));
            }
            let fields = v_flex().gap_4().child(named.required(true)).child(
                field("project-about", copy::ABOUT, &about, PROJECT_ABOUT_LIMIT).required(false),
            );
            let (shell, id) = (shell.clone(), id.clone());
            let (name, about) = (name.clone(), about.clone());
            let unnamed = unnamed.clone();
            dialog
                .width(metrics::confirm_width())
                .title(title)
                .child(fields)
                .footer(footer(ok))
                .on_ok(move |_, window, cx| {
                    let name = kept(&name.read(cx).value());
                    let about = kept(&about.read(cx).value());
                    let fits =
                        !over(&name, PROJECT_NAME_LIMIT) && !over(&about, PROJECT_ABOUT_LIMIT);
                    if name.is_empty() || !fits {
                        unnamed.set(name.is_empty());
                        window.refresh();
                        return false;
                    }
                    let _ = shell.update(cx, |shell, cx| match &id {
                        Some(id) => {
                            let change = ProjectChange::Describe { name, about };
                            shell.change_project(id, change, cx);
                        }
                        None => shell.make_project(&name, &about, cx),
                    });
                    true
                })
        });
        // The dialog takes the focus as it opens.
        window.defer(cx, move |window, cx| {
            first.update(cx, |field, cx| field.focus(window, cx))
        });
    }

    /// Ask what a project's new chats are told.
    pub fn ask_instructions(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.projects.get(id).cloned() else {
            return;
        };
        let field = cx.new(|cx| {
            let field = TextareaState::new(window, cx).auto_grow(6, 14);
            field.default_value(project.instructions.clone())
        });
        let first = field.clone();
        let shell = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, cx| {
            let text = kept(&field.read(cx).value());
            let used = text.chars().count();
            let error = over(&text, PROJECT_INSTRUCTIONS_LIMIT).then(|| copy::TOO_LONG.into());
            let written = Project {
                instructions: text,
                ..project.clone()
            };
            let hint = match local_reads_all(&written) {
                true => copy::INSTRUCTIONS_HINT,
                false => copy::INSTRUCTIONS_CUT,
            };
            let content = LabelledField::new("project-instructions", copy::INSTRUCTIONS)
                .textarea(Textarea::new(&field))
                .hint(hint)
                .error(error)
                .count(used, PROJECT_INSTRUCTIONS_LIMIT);
            let (shell, field, id) = (shell.clone(), field.clone(), project.id.clone());
            dialog
                .width(metrics::project_dialog_width())
                .title(project.name.clone())
                .child(content)
                .footer(footer(copy::SAVE))
                .on_ok(move |_, _, cx| {
                    let text = kept(&field.read(cx).value());
                    if over(&text, PROJECT_INSTRUCTIONS_LIMIT) {
                        return false;
                    }
                    let _ = shell.update(cx, |shell, cx| {
                        shell.change_project(&id, ProjectChange::Instruct(text), cx)
                    });
                    true
                })
        });
        // The dialog takes the focus as it opens.
        window.defer(cx, move |window, cx| {
            first.update(cx, |field, cx| field.focus(window, cx))
        });
    }

    /// Ask before deleting a project, and whether its chats stay.
    pub fn confirm_delete_project(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(project) = self.projects.get(id).cloned() else {
            return;
        };
        self.projects.remove_chats = false;
        let shell = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, cx| {
            let asked = shell.read_with(cx, |shell, _| {
                (
                    shell.chats_in(&project.id).len(),
                    shell.projects.remove_chats,
                )
            });
            let (chats, remove) = asked.unwrap_or_default();
            let (choose, delete, id) = (shell.clone(), shell.clone(), project.id.clone());
            let choice = RadioGroup::vertical("project-delete-chats")
                .accessibility_label(copy::CHATS)
                .children([copy::KEEP_CHATS.to_owned(), copy::remove_chats(chats)])
                .selected_index(Some(usize::from(remove)))
                .on_change(move |choice, _, cx| {
                    let _ = choose.update(cx, |shell, cx| {
                        shell.projects.remove_chats = *choice == 1;
                        cx.notify();
                    });
                });
            let body = v_flex()
                .gap_3()
                .child(div().child(copy::delete_body(&project.name)))
                .when(chats > 0, |this| this.child(choice));
            alert
                .width(metrics::confirm_width())
                .centered()
                .title(copy::DELETE_TITLE)
                .description(body)
                .show_cancel(true)
                .cancel_text(crate::copy::CANCEL)
                .ok_text(crate::copy::DELETE)
                .ok_variant(ButtonVariant::Danger)
                .close_button(true)
                .on_ok(move |_, window, cx| {
                    let _ = delete.update(cx, |shell, cx| {
                        let chats = shell.projects.remove_chats;
                        shell.delete_project(&id, chats, cx);
                        shell.focus_back(window, cx);
                    });
                    true
                })
        });
    }
}
