// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How the workers view draws: each workspace's repositories, its thread
//! and "New worker" buttons, the form, and Isonomic UI's dashboard of its
//! workers' tiles ([`super::tiles`]), on theme tokens.

use super::start::{StartField, StartForm};
use super::tiles::WorkerStatus;
use super::{WORKERS_ID, WorkersView};
use conversation_host::workers::{Placement, Workspace};
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::checkbox::Checkbox;
use ui::component::empty::{Empty, EmptyDescription, EmptyHeader};
use ui::component::input::Textarea;
use ui::component::radio::{Radio, RadioGroup};
use ui::component::tag::Tag;
use ui::component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};
use ui::extra::card::{Card, CardFooter, CardHeader};
use ui::extra::common::Tone;
use ui::extra::labelled_field::LabelledField;
use ui::extra::multi_agent_dashboard::MultiAgentDashboard;
use ui::extra::status_badge::StatusBadge;
use ui::prelude::*;
use ui::{AnyElement, ElementId, SharedString, Window, div};

use crate::inference::fill;
use crate::metrics;

/// Element id of a part of the view.
pub fn worker_part_id(part: &str) -> ElementId {
    (ElementId::from(WORKERS_ID), part.to_string()).into()
}

impl WorkersView {
    fn placement_words(&self, placement: Placement) -> SharedString {
        match placement {
            Placement::Local => self.copy.place_local.clone(),
            Placement::Remote => self.copy.place_remote.clone(),
        }
    }

    pub(super) fn render_workspace(
        &self,
        workspace: &Workspace,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let repositories = workspace.repositories.iter().map(|repo| {
            let words = match &repo.branch {
                Some(branch) => format!("{} · {branch}", repo.name),
                None => repo.name.clone(),
            };
            Tag::secondary().small().child(words)
        });
        let key = workspace.id.clone();
        let tiles = workspace.workers.iter().map(|w| self.tile(w, cx)).collect();
        let filter_key = key.clone();
        let view = cx.entity().downgrade();
        let actions = view.clone();
        let board = MultiAgentDashboard::new(
            ElementId::from((ElementId::from(WORKERS_ID), key.clone())),
            tiles,
        )
        .title(workspace.name.clone())
        .filter(self.filter(&key).map(WorkerStatus::fleet))
        .on_filter(move |state, _, cx| {
            let status = state.map(WorkerStatus::of_fleet);
            let _ = view.update(cx, |this, cx| this.set_filter(&filter_key, status, cx));
        })
        .on_action(move |id, action, _, cx| {
            let _ = actions.update(cx, |this, cx| this.press(id, action, cx));
        });
        let open = self.start.as_ref().filter(|f| f.workspace == workspace.id);
        let form = open.map(|form| self.render_form(form, workspace, cx));
        let adder = (open.is_none() && !self.placements.is_empty()).then(|| {
            let id = workspace.id.clone();
            Button::new(worker_part_id(&format!("new-{id}")))
                .outline()
                .small()
                .label(self.copy.new_worker.clone())
                .on_click(cx.listener(move |this, _, window, cx| this.new_worker(&id, window, cx)))
        });
        let thread = workspace.thread.is_some().then(|| {
            let id = workspace.id.clone();
            Button::new(worker_part_id(&format!("thread-{id}")))
                .outline()
                .small()
                .label(self.copy.thread.clone())
                .on_click(cx.listener(move |this, _, _, cx| this.open_thread(&id, cx)))
        });
        v_flex()
            .id(ElementId::from((ElementId::from("workspace"), key)))
            .w_full()
            .gap_2()
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .text_sm()
                            .text_color(muted)
                            .child(self.copy.repositories.clone()),
                    )
                    .children(repositories)
                    .children(thread)
                    .children(adder),
            )
            .child(board)
            .children(form)
            .into_any_element()
    }

    fn render_form(
        &self,
        form: &StartForm,
        workspace: &Workspace,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let danger = cx.theme().danger;
        let missing =
            |field: StartField| (form.missing == Some(field)).then(|| self.copy.required.clone());
        let repositories =
            h_flex()
                .flex_wrap()
                .gap_4()
                .children(workspace.repositories.iter().enumerate().map(|(i, repo)| {
                    let name = repo.name.clone();
                    let view = cx.entity().downgrade();
                    Checkbox::new(worker_part_id(&format!("new-repository-{i}")))
                        .label(repo.name.clone())
                        .checked(form.repositories.contains(&repo.name))
                        .disabled(form.starting)
                        .on_click(move |chosen, _, cx| {
                            let _ =
                                view.update(cx, |this, cx| this.set_repository(&name, *chosen, cx));
                        })
                }));
        let waits: Vec<_> = workspace
            .workers
            .iter()
            .filter(|w| WorkerStatus::of(w) != WorkerStatus::Done)
            .enumerate()
            .map(|(i, worker)| {
                let id = worker.id.clone();
                let view = cx.entity().downgrade();
                Checkbox::new(worker_part_id(&format!("new-after-{i}")))
                    .label(worker.task.clone())
                    .checked(form.after.contains(&worker.id))
                    .disabled(form.starting)
                    .on_click(move |chosen, _, cx| {
                        let _ = view.update(cx, |this, cx| this.set_after(&id, *chosen, cx));
                    })
            })
            .collect();
        let after = (!waits.is_empty()).then(|| {
            LabelledField::new(worker_part_id("field-after"), self.copy.after.clone())
                .hint(self.copy.after_hint.clone())
                .child(v_flex().gap_2().children(waits))
        });
        let placements = self.placements.clone();
        let chosen = form
            .placement
            .and_then(|p| placements.iter().position(|o| *o == p));
        let view = cx.entity().downgrade();
        let placed = RadioGroup::horizontal(worker_part_id("new-placement"))
            .children(placements.iter().enumerate().map(|(i, placement)| {
                Radio::new(worker_part_id(&format!("new-placement-{i}")))
                    .label(self.placement_words(*placement))
                    .disabled(form.starting)
            }))
            .selected_index(chosen)
            .on_click(move |index, _, cx| {
                if let Some(placement) = placements.get(*index).copied() {
                    let _ = view.update(cx, |this, cx| this.pick_placement(placement, cx));
                }
            });
        let footer = CardFooter::new().end(
            h_flex()
                .gap_2()
                .child(
                    Button::new(worker_part_id("new-cancel"))
                        .ghost()
                        .label(self.copy.cancel.clone())
                        .on_click(cx.listener(|this, _, _, cx| this.cancel_new_worker(cx))),
                )
                .child(
                    Button::new(worker_part_id("new-start"))
                        .primary()
                        .label(self.copy.start.clone())
                        .loading(form.starting)
                        .on_click(cx.listener(|this, _, _, cx| this.start_worker(cx))),
                ),
        );
        Card::new(worker_part_id("new-worker"))
            .w_full()
            .max_w(metrics::column_width())
            .header(CardHeader::new().title(fill(
                &self.copy.new_worker_title,
                "name",
                &workspace.name,
            )))
            .child(
                v_flex()
                    .gap_4()
                    .child(
                        LabelledField::new(
                            worker_part_id("field-repository"),
                            self.copy.repositories.clone(),
                        )
                        .required(true)
                        .hint(self.copy.repositories_hint.clone())
                        .error(missing(StartField::Repository))
                        .child(repositories),
                    )
                    .children(after)
                    .child(
                        LabelledField::new(
                            worker_part_id("field-placement"),
                            self.copy.placement.clone(),
                        )
                        .required(true)
                        .error(missing(StartField::Placement))
                        .child(placed),
                    )
                    .child(
                        LabelledField::new(worker_part_id("field-brief"), self.copy.brief.clone())
                            .required(true)
                            .hint(self.copy.brief_hint.clone())
                            .error(missing(StartField::Brief))
                            .child(Textarea::new(&form.brief)),
                    )
                    .children(
                        form.error
                            .clone()
                            .map(|words| div().text_sm().text_color(danger).child(words)),
                    ),
            )
            .footer(footer)
            .into_any_element()
    }
}

impl Render for WorkersView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let live = self.live.then(|| {
            StatusBadge::new(worker_part_id("live"), self.copy.live.clone())
                .tone(Tone::Success)
                .live(true)
        });
        let error = self
            .error
            .clone()
            .map(|words| div().text_sm().text_color(theme.danger).child(words));
        let empty = (self.loaded && self.workspaces.is_empty()).then(|| {
            Empty::new().header(
                EmptyHeader::new()
                    .description(EmptyDescription::new().child(self.copy.empty.clone())),
            )
        });
        let workspaces: Vec<AnyElement> = self
            .workspaces
            .iter()
            .map(|w| self.render_workspace(w, cx))
            .collect();
        v_flex()
            .id(WORKERS_ID)
            .w_full()
            .max_w(metrics::wide_width())
            .gap_10()
            .when(live.is_some() || error.is_some(), |this| {
                this.child(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .justify_between()
                        .child(div().children(error))
                        .children(live),
                )
            })
            .children(empty)
            .children(workspaces)
    }
}
