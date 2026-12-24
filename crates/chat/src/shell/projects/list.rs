// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Projects (design CH-07): a search field, the sort, New project, and a
//! card for each project, pinned ones first. The archived ones are behind
//! a button at the end.

use std::cmp::Reverse;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::empty::{Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyTitle};
use ui::component::input::{Input, InputEvent, InputState};
use ui::component::menu::{DropdownMenu as _, PopupMenuItem};
use ui::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use ui::extra::card::{Card, CardFooter, CardHeader};
use ui::prelude::*;
use ui::{AnyElement, SharedString, Window, div};

use crate::copy::projects as copy;
use crate::store::projects::{Project, ProjectChange};
use crate::{ChatShell, clock, icons, metrics};

impl ChatShell {
    /// The search field, once Projects was drawn.
    pub fn projects_search(&self) -> Option<&ui::Entity<InputState>> {
        self.projects.search.as_ref()
    }

    /// Sort the projects by name, or the one used last first.
    pub fn sort_projects(&mut self, by_name: bool, cx: &mut Context<Self>) {
        self.projects.by_name = by_name;
        cx.notify();
    }

    /// The projects the screen shows, in its order.
    pub fn shown_projects(&self, archived: bool, cx: &ui::App) -> Vec<&Project> {
        let search = self.projects.search.as_ref();
        let words = search.map(|field| field.read(cx).value().trim().to_lowercase());
        let words = words.unwrap_or_default();
        let mut shown: Vec<_> = (self.projects.all.iter())
            .filter(|project| project.archived == archived)
            .filter(|p| {
                format!("{}\n{}", p.name, p.about)
                    .to_lowercase()
                    .contains(&words)
            })
            .collect();
        match self.projects.by_name {
            true => shown.sort_by_key(|project| project.name.to_lowercase()),
            false => shown.sort_by_key(|project| Reverse(self.activity(project).1)),
        }
        // Pinned first, in pin order; the rest keep their order.
        shown.sort_by_key(|project| project.pinned_at.unwrap_or(u64::MAX));
        shown
    }

    pub(in crate::shell) fn render_projects(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let search = match &self.projects.search {
            Some(field) => field.clone(),
            None => {
                let field = cx.new(|cx| InputState::new(window, cx).placeholder(copy::SEARCH));
                let typed = cx.subscribe(&field, |_, _, event, cx| {
                    if matches!(event, InputEvent::Change) {
                        cx.notify();
                    }
                });
                self._subscriptions.push(typed);
                self.projects.search = Some(field.clone());
                field
            }
        };
        let screen = v_flex()
            .id("projects")
            .w_full()
            .max_w(metrics::projects_width())
            .gap_4();
        if self.projects.all.is_empty() {
            let retry = self.projects.error.is_some();
            return screen
                .when(self.projects.loaded || retry, |this| {
                    this.child(match retry {
                        true => failed(cx),
                        false => Empty::new()
                            .header(
                                EmptyHeader::new()
                                    .title(EmptyTitle::new().child(copy::EMPTY_TITLE))
                                    .description(EmptyDescription::new().child(copy::EMPTY)),
                            )
                            .content(EmptyContent::new().child(new_button("project-first", cx)))
                            .into_any_element(),
                    })
                })
                .into_any_element();
        }
        let sort = self.sort_button(cx);
        let bar = h_flex()
            .w_full()
            .gap_2()
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&search)
                        .id("projects-search-field")
                        .aria_label(copy::SEARCH)
                        .prefix(Icon::new(icons::search()).small()),
                ),
            )
            .child(sort)
            .child(new_button("project-new", cx));
        let used = self.shown_projects(false, cx);
        let archived = self.shown_projects(true, cx);
        let nothing = used.is_empty() && archived.is_empty();
        let shown = self.projects.archived_shown;
        let toggle = (!archived.is_empty()).then(|| {
            h_flex().child(
                Button::new("projects-archived")
                    .ghost()
                    .small()
                    .label(copy::archived(archived.len(), shown))
                    .on_click(cx.listener(|shell, _, _, cx| {
                        shell.projects.archived_shown ^= true;
                        cx.notify();
                    })),
            )
        });
        screen
            .child(bar)
            .when(nothing, |this| {
                this.child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child(copy::NONE_MATCH),
                )
            })
            .child(self.cards(&used, cx))
            .children(toggle)
            .when(shown, |this| this.child(self.cards(&archived, cx)))
            .into_any_element()
    }

    fn sort_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (view, by_name) = (cx.entity(), self.projects.by_name);
        let way = |by_name| match by_name {
            true => copy::SORT_NAME,
            false => copy::SORT_RECENT,
        };
        Button::new("projects-sort")
            .outline()
            .label(way(by_name))
            .dropdown_menu(move |menu, _, _| {
                let item = |to: bool| {
                    let view = view.clone();
                    PopupMenuItem::new(way(to))
                        .checked(by_name == to)
                        .on_click(move |_, _, cx| {
                            view.update(cx, |shell, cx| shell.sort_projects(to, cx))
                        })
                };
                menu.item(item(false)).item(item(true))
            })
    }

    fn cards(&self, projects: &[&Project], cx: &mut Context<Self>) -> AnyElement {
        let cards = projects.iter().map(|project| {
            let (chats, at) = self.activity(project);
            let id = project.id.clone();
            let icon = match project.pinned_at {
                Some(_) => icons::unpin(),
                None => icons::project(),
            };
            Card::new(SharedString::from(format!("project-{id}")))
                .w(metrics::project_card_width())
                .header(
                    CardHeader::new()
                        .icon(Icon::new(icon))
                        .title_element(div().truncate().child(project.name.clone()))
                        .description(div().truncate().child(project.about.clone()))
                        .action(self.project_menu(project, cx)),
                )
                .footer(
                    CardFooter::new().child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(copy::card_foot(chats, clock::days_since(at, cx))),
                    ),
                )
                .accessibility_label(project.name.clone())
                .on_click(cx.listener(move |shell, _, _, cx| shell.open_project(&id, cx)))
        });
        let cards: Vec<_> = cards.collect();
        h_flex()
            .w_full()
            .flex_wrap()
            .items_stretch()
            .gap_4()
            .children(cards)
            .into_any_element()
    }

    /// A project's menu: rename, pin, archive, delete.
    pub(super) fn project_menu(
        &self,
        project: &Project,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (view, id) = (cx.entity(), project.id.clone());
        let (pinned, archived) = (project.pinned_at.is_some(), project.archived);
        Button::new(SharedString::from(format!("project-menu-{id}")))
            .ghost()
            .xsmall()
            .icon(icons::more())
            .tooltip(crate::copy::MORE)
            .accessibility_label(crate::copy::more_for(&project.name))
            .dropdown_menu(move |menu, _, _| {
                let change = |label: &'static str, icon, change: ProjectChange| {
                    let (view, id) = (view.clone(), id.clone());
                    PopupMenuItem::new(label)
                        .icon(icon)
                        .on_click(move |_, _, cx| {
                            view.update(cx, |shell, cx| {
                                shell.change_project(&id, change.clone(), cx)
                            })
                        })
                };
                let (rename, rename_id) = (view.clone(), id.clone());
                let (delete, delete_id) = (view.clone(), id.clone());
                let (pin, pin_icon) = match pinned {
                    true => (crate::copy::UNPIN, icons::unpin()),
                    false => (crate::copy::PIN, icons::pin()),
                };
                let (put, put_icon) = match archived {
                    true => (copy::RESTORE, icons::restore()),
                    false => (copy::ARCHIVE, icons::archive()),
                };
                menu.min_w(metrics::menu_width())
                    .item(change(pin, pin_icon, ProjectChange::Pin(!pinned)).id("project-pin"))
                    .item(
                        PopupMenuItem::new(crate::copy::RENAME)
                            .id("project-rename")
                            .icon(icons::rename())
                            .on_click(move |_, window, cx| {
                                rename.update(cx, |shell, cx| {
                                    shell.ask_rename_project(&rename_id, window, cx)
                                })
                            }),
                    )
                    .item(
                        change(put, put_icon, ProjectChange::Archive(!archived))
                            .id("project-archive"),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(crate::copy::DELETE)
                            .id("project-delete")
                            .destructive()
                            .icon(icons::delete())
                            .on_click(move |_, window, cx| {
                                delete.update(cx, |shell, cx| {
                                    shell.confirm_delete_project(&delete_id, window, cx)
                                })
                            }),
                    )
            })
    }
}

fn new_button(id: &'static str, cx: &mut Context<ChatShell>) -> Button {
    Button::new(id)
        .primary()
        .icon(icons::add())
        .label(copy::NEW)
        .on_click(cx.listener(|shell, _, window, cx| shell.ask_new_project(window, cx)))
}

/// The projects could not be read: say so, and try again when asked.
fn failed(cx: &mut Context<ChatShell>) -> AnyElement {
    v_flex()
        .gap_2()
        .items_start()
        .child(copy::LOAD_FAILED)
        .child(
            Button::new("projects-retry")
                .outline()
                .small()
                .label(crate::copy::TRY_AGAIN)
                .on_click(cx.listener(|shell, _, _, cx| shell.load_projects(cx))),
        )
        .into_any_element()
}
