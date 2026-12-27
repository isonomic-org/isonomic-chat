// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A project's page (design CH-08): where it is, its name and line, a
//! composer that starts a chat in it, its chats, and beside them what its
//! chats are told.

use ui::component::alert::Alert;
use ui::component::breadcrumb::{Breadcrumb, BreadcrumbItem};
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::separator::Separator;
use ui::component::{ActiveTheme as _, Sizable as _, StyledExt as _, h_flex, v_flex};
use ui::extra::media_list_row::MediaListRow;
use ui::prelude::*;
use ui::{AnyElement, Entity, SharedString, TestSupportExt as _, Window, div};

use super::PageComposer;
use crate::composer::{Composer, ComposerEvent};
use crate::copy::projects as copy;
use crate::preset::local_reads_all;
use crate::shell::states;
use crate::store::projects::{Project, ProjectChange};
use crate::{ChatShell, clock, home, icons, metrics};

/// Where the draft on a project's page is kept.
pub(super) fn place(project: &str) -> String {
    format!("project:{project}")
}

impl ChatShell {
    /// A project's composer, once its page was drawn.
    pub fn project_composer(&self, id: &str) -> Option<&Entity<Composer>> {
        self.projects.composers.get(id).map(|page| &page.composer)
    }

    fn page_composer(
        &mut self,
        project: &Project,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Composer> {
        let made = self.project_composer(&project.id).cloned();
        let composer = made.unwrap_or_else(|| {
            let composer = cx.new(|cx| Composer::new(window, cx));
            crate::picker::ModelSlot::fill(&composer, cx.weak_entity(), cx);
            self.give_files(&composer, cx);
            if let Some(backend) = &self.backend {
                let (store, place) = (backend.store.unsent(), place(&project.id));
                composer.update(cx, |composer, cx| {
                    composer.keep_draft(store, &place, window, cx)
                });
            }
            let id = project.id.clone();
            let sent = cx.subscribe_in(&composer, window, move |this, _, event, window, cx| {
                let ComposerEvent::Submit(prompt) = event;
                this.start_session(prompt.clone(), Some(id.clone()), window, cx);
            });
            let page = PageComposer {
                composer: composer.clone(),
                name: String::new(),
                _sent: sent,
            };
            self.projects.composers.insert(project.id.clone(), page);
            composer
        });
        let page = self.projects.composers.get_mut(&project.id);
        if let Some(page) = page.filter(|page| page.name != project.name) {
            page.name.clone_from(&project.name);
            composer.update(cx, |composer, cx| {
                composer.set_placeholder(copy::composer(&project.name), window, cx)
            });
        }
        if std::mem::take(&mut self.projects.focus) {
            composer.update(cx, |composer, cx| composer.focus(window, cx));
        }
        composer
    }

    pub(in crate::shell) fn render_project(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(project) = self.projects.get(id).cloned() else {
            return div().into_any_element();
        };
        let start = match project.archived {
            true => self.restore_row(&project, cx),
            false => self.start_here(&project, window, cx),
        };
        let quiet = cx.theme().muted_foreground;
        let trail = Breadcrumb::new()
            .child(
                BreadcrumbItem::new(crate::copy::PROJECTS)
                    .on_click(cx.listener(|shell, _, _, cx| shell.open_projects(cx))),
            )
            .child(BreadcrumbItem::new(project.name.clone()));
        let title = h_flex()
            .gap_2()
            .child(
                div()
                    .min_w_0()
                    .text_xl()
                    .font_medium()
                    .child(project.name.clone()),
            )
            .child(self.project_menu(&project, cx));
        let chats = self.chats_in(&project.id);
        let rows = chats.iter().map(|chat| {
            let id = chat.id.clone();
            let when = chat
                .active_at
                .map(|at| copy::days_ago(clock::days_since(at, cx)));
            let name = SharedString::from(format!("project-chat-{}", chat.id));
            let row = MediaListRow::new("row", chat.title.clone())
                .icon(icons::chat())
                .trailing(
                    div()
                        .text_sm()
                        .text_color(quiet)
                        .child(when.unwrap_or_default()),
                )
                .on_click(cx.listener(move |shell, _, window, cx| {
                    shell.open_session(id.clone(), window, cx)
                }));
            div().id(name).w_full().test_support().child(row)
        });
        let rows: Vec<_> = rows.collect();
        let middle = v_flex()
            .flex_grow(1.)
            .flex_basis(metrics::project_middle_width())
            .min_w_0()
            .gap_4()
            .child(start)
            .child(match rows.is_empty() {
                true => states::fresh(
                    "project-no-chats",
                    copy::NO_CHATS_TITLE,
                    copy::NO_CHATS,
                    None,
                    cx,
                )
                .compact(true)
                .into_any_element(),
                false => v_flex().children(hairlines(rows)).into_any_element(),
            });
        let side = self.project_side(&project, cx);
        v_flex()
            .id("project")
            .w_full()
            .max_w(metrics::projects_width())
            .gap_4()
            .child(trail)
            .child(
                v_flex()
                    .gap_1()
                    .child(title)
                    .when(!project.about.is_empty(), |this| {
                        this.child(div().text_color(quiet).child(project.about.clone()))
                    }),
            )
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .items_start()
                    .gap_6()
                    .child(middle)
                    .child(side),
            )
            .into_any_element()
    }

    /// The composer with the model picker in it, or what to install
    /// first when no model can answer.
    fn start_here(
        &mut self,
        project: &Project,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some(model) = self.missing_model().cloned() {
            return home::install_card(&model, cx).into_any_element();
        }
        let composer = self.page_composer(project, window, cx);
        v_flex()
            .w_full()
            .gap_2()
            .child(composer)
            .child(home::composer_footer(self, cx))
            .into_any_element()
    }

    fn restore_row(&self, project: &Project, cx: &mut Context<Self>) -> AnyElement {
        let id = project.id.clone();
        h_flex()
            .w_full()
            .gap_4()
            .child(div().flex_1().min_w_0().child(copy::IS_ARCHIVED))
            .child(
                Button::new("project-restore")
                    .outline()
                    .label(copy::RESTORE)
                    .on_click(cx.listener(move |shell, _, _, cx| {
                        shell.change_project(&id, ProjectChange::Archive(false), cx);
                        shell.open_project(&id, cx);
                    })),
            )
            .into_any_element()
    }

    /// The right column: what the project's chats are told.
    fn project_side(&mut self, project: &Project, cx: &mut Context<Self>) -> AnyElement {
        let files = self.files_section(project, cx);
        let id = project.id.clone();
        let told = project.instructions.lines().next().unwrap_or_default();
        let (value, action) = match told.is_empty() {
            true => (copy::INSTRUCTIONS_NONE.to_owned(), copy::ADD),
            false => (told.to_owned(), copy::EDIT),
        };
        let quiet = cx.theme().muted_foreground;
        let cut = !local_reads_all(project);
        let refused = !project.archived && self.project_refused(&project.id);
        v_flex()
            .id("project-side")
            .w(metrics::project_side_width())
            .gap_2()
            .child(
                MediaListRow::new("project-instructions-row", copy::INSTRUCTIONS)
                    .secondary(value)
                    .trailing(
                        Button::new("project-instructions-edit")
                            .outline()
                            .small()
                            .label(action)
                            .on_click(cx.listener(move |shell, _, window, cx| {
                                shell.ask_instructions(&id, window, cx)
                            })),
                    ),
            )
            .when(cut, |this| {
                this.child(Alert::info("project-cut", copy::CUT))
            })
            .when(refused, |this| {
                this.child(Alert::error("project-refused", copy::REFUSED))
            })
            .child(Separator::horizontal())
            .children(
                files.map(|files| v_flex().gap_2().child(files).child(Separator::horizontal())),
            )
            .child(
                div()
                    .px_2()
                    .text_sm()
                    .text_color(quiet)
                    .child(copy::PRIVATE),
            )
            .into_any_element()
    }
}

/// Rows with a kit hairline between each two.
fn hairlines(rows: Vec<impl IntoElement>) -> Vec<AnyElement> {
    let mut out = Vec::with_capacity(rows.len() * 2);
    for (at, row) in rows.into_iter().enumerate() {
        if at > 0 {
            out.push(Separator::horizontal().into_any_element());
        }
        out.push(row.into_any_element());
    }
    out
}
