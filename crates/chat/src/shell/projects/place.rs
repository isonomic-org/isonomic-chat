// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! "Move to project" in a chat's menu: every project that is not put away,
//! the chat's own ticked, and a way out of it.

use std::rc::Rc;
use ui::component::menu::{PopupMenu, PopupMenuItem};
use ui::prelude::*;
use ui::{ElementId, Entity, SharedString, Window};

use crate::ChatShell;
use crate::copy::projects as copy;

/// Where a chat can go, and where it is.
#[derive(Clone)]
pub(in crate::shell) struct Places {
    /// The projects, by name.
    all: Rc<[(String, SharedString)]>,
    current: Option<String>,
}

impl ChatShell {
    /// Where any chat can go.
    pub(in crate::shell) fn places(&self) -> Places {
        let used = self.projects.all.iter().filter(|p| !p.archived);
        let mut all: Vec<_> = used
            .map(|project| (project.id.clone(), project.name.clone().into()))
            .collect();
        all.sort_by_key(|(_, name): &(String, SharedString)| name.to_lowercase());
        Places {
            all: all.into(),
            current: None,
        }
    }
}

impl Places {
    /// The same, for `chat`.
    pub(in crate::shell) fn of(&self, chat: &str, shell: &ChatShell) -> Self {
        Self {
            all: self.all.clone(),
            current: shell.project_of(chat).map(|project| project.id.clone()),
        }
    }

    /// Add the submenu to a chat's menu, when there is anywhere to go.
    pub(in crate::shell) fn add(
        &self,
        menu: PopupMenu,
        chat: &SharedString,
        view: &Entity<ChatShell>,
        window: &mut Window,
        cx: &mut Context<PopupMenu>,
    ) -> PopupMenu {
        if self.all.is_empty() && self.current.is_none() {
            return menu;
        }
        let (places, chat, view) = (self.clone(), chat.clone(), view.clone());
        menu.submenu(copy::MOVE, window, cx, move |mut menu, _, _| {
            let item = |label: SharedString, to: Option<String>| {
                let (view, chat) = (view.clone(), chat.clone());
                let id = to.clone().unwrap_or_else(|| "none".to_owned());
                PopupMenuItem::new(label)
                    .id(ElementId::from(SharedString::from(format!(
                        "chat-move-{id}"
                    ))))
                    .checked(places.current == to)
                    .on_click(move |_, window, cx| {
                        view.update(cx, |shell, cx| {
                            shell.move_chat(&chat, to.as_deref(), window, cx)
                        })
                    })
            };
            for (id, name) in places.all.iter() {
                menu = menu.item(item(name.clone(), Some(id.clone())));
            }
            if places.current.is_some() {
                menu = menu.separator().item(item(copy::MOVE_OUT.into(), None));
            }
            menu
        })
    }
}
