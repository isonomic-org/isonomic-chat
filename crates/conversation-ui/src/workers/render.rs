// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How the workers view draws: each workspace's repositories, its thread
//! and "New worker" buttons, the form, and Isonomic UI's dashboard of tiles, on theme
//! tokens.

use super::start::{StartField, StartForm};
use super::{WORKERS_ID, WorkersView, fleet_state};
use conversation_host::workers::{Placement, Worker, WorkerControl, WorkerState, Workspace};
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::empty::{Empty, EmptyDescription, EmptyHeader};
use ui::component::input::Textarea;
use ui::component::radio::{Radio, RadioGroup};
use ui::component::tag::Tag;
use ui::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use ui::extra::card::{Card, CardFooter, CardHeader};
use ui::extra::common::Tone;
use ui::extra::labelled_field::LabelledField;
use ui::extra::multi_agent_dashboard::{FleetAction, FleetAgent, FleetState, MultiAgentDashboard};
use ui::extra::status_badge::StatusBadge;
use ui::prelude::*;
use ui::{AnyElement, ElementId, SharedString, Window, div};

use crate::inference::fill;
use crate::metrics;

/// Element id of a part of the view.
pub fn worker_part_id(part: &str) -> ElementId {
    (ElementId::from(WORKERS_ID), part.to_string()).into()
}

/// A tile's state: a worker at work, or waiting for a cell, that asks the
/// person something waits on them.
fn tile_state(worker: &Worker) -> FleetState {
    match worker.state {
        WorkerState::Running | WorkerState::Queued if worker.question.is_some() => {
            FleetState::Waiting
        }
        state => fleet_state(state),
    }
}

impl WorkersView {
    fn placement_words(&self, placement: Placement) -> SharedString {
        match placement {
            Placement::Local => self.copy.place_local.clone(),
            Placement::Remote => self.copy.place_remote.clone(),
        }
    }

    fn tile(&self, worker: &Worker) -> FleetAgent {
        let mut line = vec![
            worker.repository.clone(),
            self.cell_words(&worker.cell).to_string(),
        ];
        line.extend(worker.error.clone());
        line.extend(
            worker
                .question
                .as_ref()
                .map(|question| fill(&self.copy.asks, "question", question).to_string()),
        );
        let tile = FleetAgent::new(worker.id.clone(), worker.task.clone(), line.join(" · "))
            .state(tile_state(worker))
            .usage(
                worker.steps,
                worker.spent_cents,
                self.ago(worker.reported_at),
            );
        match worker.progress {
            Some(progress) => tile.progress(progress),
            None => tile,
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
        let tiles = workspace.workers.iter().map(|w| self.tile(w)).collect();
        let key = workspace.id.clone();
        let filter_key = key.clone();
        let filter = self.filters.get(&key).copied().flatten();
        let view = cx.entity().downgrade();
        let actions = view.clone();
        let dashboard = MultiAgentDashboard::new(
            ElementId::from((ElementId::from(WORKERS_ID), key.clone())),
            tiles,
        )
        .title(workspace.name.clone())
        .filter(filter)
        .on_filter(move |state, _, cx| {
            let key = filter_key.clone();
            let _ = view.update(cx, |this, cx| this.set_filter(&key, state, cx));
        })
        .on_action(move |id, action, _, cx| {
            let id = id.to_string();
            let _ = actions.update(cx, |this, cx| match action {
                FleetAction::Open => this.open(&id, cx),
                FleetAction::Pause => this.control(&id, WorkerControl::Pause, cx),
                FleetAction::Resume => this.control(&id, WorkerControl::Resume, cx),
                FleetAction::Stop => this.control(&id, WorkerControl::Stop, cx),
            });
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
            .child(dashboard)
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
        let chosen = form
            .repository
            .as_ref()
            .and_then(|name| workspace.repositories.iter().position(|r| &r.name == name));
        let names: Vec<String> = workspace
            .repositories
            .iter()
            .map(|r| r.name.clone())
            .collect();
        let view = cx.entity().downgrade();
        let repositories = RadioGroup::horizontal(worker_part_id("new-repository"))
            .children(names.iter().enumerate().map(|(i, name)| {
                Radio::new(worker_part_id(&format!("new-repository-{i}")))
                    .label(name.clone())
                    .disabled(form.starting)
            }))
            .selected_index(chosen)
            .on_click(move |index, _, cx| {
                if let Some(name) = names.get(*index) {
                    let _ = view.update(cx, |this, cx| this.pick_repository(name, cx));
                }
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
                            self.copy.repository.clone(),
                        )
                        .required(true)
                        .error(missing(StartField::Repository))
                        .child(repositories),
                    )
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
