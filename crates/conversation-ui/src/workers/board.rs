// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A workspace's workers as tiles, each with its status in the app's words
//! and only the actions that apply to it, under a summary and a filter by
//! status. Built from Isonomic UI's card, status badge, progress bar,
//! buttons and segmented switcher, on theme tokens: its dashboard fixes its
//! words and actions (design-diffs C1, C2), so this stands in for it.

use super::WorkersView;
use super::render::worker_part_id;
use super::tiles::{WorkerAction, WorkerStatus};
use conversation_host::workers::{Worker, WorkerControl, Workspace};
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::progress::Progress;
use ui::component::{ActiveTheme as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use ui::extra::card::{Card, CardFooter, CardHeader};
use ui::extra::multi_agent_dashboard::dollars;
use ui::extra::segmented_switcher::{Segment, SegmentedSwitcher};
use ui::extra::status_badge::StatusBadge;
use ui::prelude::*;
use ui::{AnyElement, ElementId, div};

use crate::inference::fill;
use crate::metrics;

impl WorkersView {
    /// What a tile's line says: the repository, where it runs, what went
    /// wrong and what it asks.
    fn tile_line(&self, worker: &Worker) -> String {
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
        line.join(" · ")
    }

    pub(super) fn render_board(&self, workspace: &Workspace, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let key = workspace.id.clone();
        let filter = self.filter(&key);
        let count = |status: WorkerStatus| {
            workspace
                .workers
                .iter()
                .filter(|w| WorkerStatus::of(w) == status)
                .count()
        };
        let spent: u32 = workspace.workers.iter().map(|w| w.spent_cents).sum();
        let summary = format!(
            "{} · {}",
            fill(
                &self.copy.running_now,
                "n",
                &count(WorkerStatus::Running).to_string()
            ),
            fill(&self.copy.spent, "amount", &dollars(spent)),
        );

        // All, then each status some worker has, or the one filtered on.
        let choices: Vec<Option<WorkerStatus>> = std::iter::once(None)
            .chain(
                WorkerStatus::ALL
                    .into_iter()
                    .filter(|s| count(*s) > 0 || filter == Some(*s))
                    .map(Some),
            )
            .collect();
        let segments = choices
            .iter()
            .map(|choice| match choice {
                None => Segment::new(self.copy.all.clone()).count(workspace.workers.len()),
                Some(status) => Segment::new(self.status_words(*status)).count(count(*status)),
            })
            .collect();
        let selected = choices.iter().position(|c| *c == filter).unwrap_or(0);
        let view = cx.entity().downgrade();
        let filter_key = key.clone();
        let switcher =
            SegmentedSwitcher::new(worker_part_id(&format!("filter-{key}")), segments, selected)
                .label(workspace.name.clone())
                .on_select(move |index, _, cx| {
                    let status = choices.get(index).copied().flatten();
                    let _ = view.update(cx, |this, cx| this.set_filter(&filter_key, status, cx));
                });

        let tiles: Vec<AnyElement> = workspace
            .workers
            .iter()
            .filter(|w| filter.is_none_or(|f| WorkerStatus::of(w) == f))
            .map(|w| self.render_tile(w, cx))
            .collect();
        // Only a filter can leave nothing to show for workers there are.
        let none = (tiles.is_empty() && filter.is_some()).then(|| {
            div()
                .w_full()
                .py_6()
                .text_center()
                .text_sm()
                .text_color(muted)
                .child(self.copy.none_in_status.clone())
        });
        v_flex()
            .id(ElementId::from((ElementId::from("board"), key)))
            .w_full()
            .gap_3()
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .gap_3()
                    .items_center()
                    .justify_between()
                    .child(
                        v_flex()
                            .child(div().font_medium().child(workspace.name.clone()))
                            .child(div().text_sm().text_color(muted).child(summary)),
                    )
                    .child(switcher),
            )
            .child(
                h_flex()
                    .w_full()
                    .flex_wrap()
                    .items_start()
                    .gap_3()
                    .children(tiles)
                    .children(none),
            )
            .into_any_element()
    }

    fn render_tile(&self, worker: &Worker, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (muted, danger) = (theme.muted_foreground, theme.danger);
        let status = WorkerStatus::of(worker);
        let words = self.status_words(status);
        let line = self.tile_line(worker);
        let part = |name: &str| worker_part_id(&format!("{name}-{}", worker.id));
        let share = match (status, worker.progress) {
            (WorkerStatus::Done, _) => 1.,
            (_, Some(progress)) => progress,
            (_, None) => 0.,
        };
        let buttons: Vec<Button> = self
            .actions(worker)
            .into_iter()
            .map(|action| {
                let (name, icon) = match action {
                    WorkerAction::Answer => ("answer", None),
                    WorkerAction::Open => ("open", Some(IconName::ExternalLink)),
                    WorkerAction::Control(WorkerControl::Pause) => ("pause", Some(IconName::Pause)),
                    WorkerAction::Control(WorkerControl::Resume) => {
                        ("resume", Some(IconName::Play))
                    }
                    WorkerAction::Control(WorkerControl::Stop) => ("stop", Some(IconName::Square)),
                };
                let label = self.action_words(action);
                // Isonomic UI's set has no icon for answering; its label
                // says it.
                let button = Button::new(part(name))
                    .small()
                    .when_some(icon, |this, icon| this.icon(icon))
                    .label(label.clone())
                    .accessibility_label(format!("{label} {}", worker.task));
                let button = match action {
                    WorkerAction::Answer => button.primary(),
                    WorkerAction::Control(WorkerControl::Stop) => button.ghost().danger(),
                    _ => button.ghost(),
                };
                let id = worker.id.clone();
                button.on_click(cx.listener(move |this, _, _, cx| this.act(&id, action, cx)))
            })
            .collect();
        let footer = (!buttons.is_empty())
            .then(|| CardFooter::new().end(h_flex().flex_wrap().gap_1().children(buttons)));
        let card = Card::new(part("tile"))
            .w(metrics::tile_width())
            .flex_grow(1.)
            .max_w(metrics::tile_max_width())
            .accessibility_label(format!("{}, {words}, {line}", worker.task))
            .header(
                CardHeader::new().title(worker.task.clone()).action(
                    StatusBadge::new(part("status"), words)
                        .tone(status.tone())
                        .live(status == WorkerStatus::Running),
                ),
            )
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(if status == WorkerStatus::Failed {
                                danger
                            } else {
                                muted
                            })
                            .child(line),
                    )
                    .child(
                        Progress::new(part("progress"))
                            .value(share * 100.)
                            .color(status.tone().color(cx)),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .text_sm()
                            .text_color(muted)
                            .child(fill(&self.copy.steps, "n", &worker.steps.to_string()))
                            .child(dollars(worker.spent_cents))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_right()
                                    .child(self.ago(worker.reported_at)),
                            ),
                    ),
            );
        match footer {
            Some(footer) => card.footer(footer),
            None => card,
        }
        .into_any_element()
    }
}
