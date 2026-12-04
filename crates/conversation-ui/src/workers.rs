// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The coordinator's view: each workspace with its repositories and the
//! workers spawned in it, as Isonomic UI's dashboard of tiles: what each is
//! doing, how far it got, whether it runs on this machine or a remote cell.
//! Open asks the owner to show a worker's transcript; pause, resume and
//! stop go to the [`WorkerSource`].

use conversation_host::WorkerSource;
use conversation_host::workers::{Cell, Worker, WorkerControl, WorkerState, Workspace};
use conversation_model::schema::SessionId;
use std::collections::HashMap;
use std::rc::Rc;
use ui::component::empty::{Empty, EmptyDescription, EmptyHeader};
use ui::component::tag::Tag;
use ui::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use ui::extra::multi_agent_dashboard::{FleetAction, FleetAgent, FleetState, MultiAgentDashboard};
use ui::prelude::*;
use ui::{AnyElement, ElementId, EventEmitter, SharedString, Task, Window, div};

use crate::inference::fill;
use crate::metrics;

/// Element id of the view.
pub const WORKERS_ID: &str = "workers";

/// Every string the view shows. `{name}` and `{n}` are filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkersCopy {
    pub empty: SharedString,
    pub repositories: SharedString,
    pub local: SharedString,
    /// A remote cell; `{name}` is its name.
    pub remote: SharedString,
    pub just_now: SharedString,
    /// `{n}` is the count.
    pub seconds_ago: SharedString,
    pub minutes_ago: SharedString,
    pub hours_ago: SharedString,
    pub not_reported: SharedString,
    pub no_transcript: SharedString,
}

impl Default for WorkersCopy {
    fn default() -> Self {
        Self {
            empty: "Nothing has been handed out yet.".into(),
            repositories: "Repositories".into(),
            local: "Local".into(),
            remote: "Remote: {name}".into(),
            just_now: "just now".into(),
            seconds_ago: "{n}s ago".into(),
            minutes_ago: "{n}m ago".into(),
            hours_ago: "{n}h ago".into(),
            not_reported: "not yet".into(),
            no_transcript: "This worker has no transcript yet.".into(),
        }
    }
}

/// What the view asks of its owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkersEvent {
    /// Show this worker's transcript.
    OpenTranscript(SessionId),
}

/// The milliseconds since the epoch, now.
pub type Clock = Rc<dyn Fn() -> u64>;

/// Workspaces and their workers.
pub struct WorkersView {
    source: Rc<dyn WorkerSource>,
    copy: WorkersCopy,
    workspaces: Vec<Workspace>,
    loaded: bool,
    error: Option<SharedString>,
    /// How many reads have started; each read is known by its count.
    reads: u64,
    /// The newest read started when `error` was set. Only a read started
    /// after it, a later count, clears or replaces the error.
    error_since: u64,
    filters: HashMap<String, Option<FleetState>>,
    clock: Clock,
    _load: Option<Task<()>>,
    /// Each pause, resume or stop runs in its own task, keyed by when it
    /// was asked for, so a later one never drops an earlier one; each
    /// leaves the map once answered.
    controls: HashMap<u64, Task<()>>,
    next_control: u64,
}

impl EventEmitter<WorkersEvent> for WorkersView {}

impl WorkersView {
    /// The view, reading from `source`.
    pub fn new(source: Rc<dyn WorkerSource>, copy: WorkersCopy, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            source,
            copy,
            workspaces: Vec::new(),
            loaded: false,
            error: None,
            reads: 0,
            error_since: 0,
            filters: HashMap::new(),
            clock: Rc::new(system_now),
            _load: None,
            controls: HashMap::new(),
            next_control: 0,
        };
        this.reload(cx);
        this
    }

    /// Tell the time with `clock` (for tests and screenshots).
    pub fn set_clock(&mut self, clock: Clock, cx: &mut Context<Self>) {
        self.clock = clock;
        cx.notify();
    }

    /// Read the workspaces again. An error shown since the read began
    /// stays: only a later read clears it.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let request = self.source.workspaces();
        self.reads += 1;
        let read = self.reads;
        self._load = Some(cx.spawn(async move |this, cx| {
            let answer = request.await;
            let _ = this.update(cx, |this, cx| {
                this.loaded = true;
                let fresh = read > this.error_since || this.error.is_none();
                match answer {
                    Ok(workspaces) => {
                        this.workspaces = workspaces;
                        if fresh {
                            this.error = None;
                        }
                    }
                    Err(error) if fresh => this.show_error(error.message.into(), read),
                    Err(_) => {}
                }
                cx.notify();
            });
        }));
    }

    /// Whether the first read finished.
    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    /// The workspaces, as last read.
    pub fn workspaces(&self) -> &[Workspace] {
        &self.workspaces
    }

    /// What went wrong last, in the source's words.
    pub fn error(&self) -> Option<&SharedString> {
        self.error.as_ref()
    }

    /// The host that opens transcripts, if the source names one.
    pub fn transcripts(&self) -> Option<Rc<dyn conversation_host::ConversationHost>> {
        self.source.transcripts()
    }

    fn worker(&self, id: &str) -> Option<&Worker> {
        self.workspaces
            .iter()
            .flat_map(|w| w.workers.iter())
            .find(|w| w.id == id)
    }

    /// Ask to show a worker's transcript. A worker with none says so.
    pub fn open(&mut self, worker: &str, cx: &mut Context<Self>) {
        match self.worker(worker).and_then(|w| w.session.clone()) {
            Some(session) => cx.emit(WorkersEvent::OpenTranscript(session)),
            None => {
                self.show_error(self.copy.no_transcript.clone(), self.reads);
                cx.notify();
            }
        }
    }

    /// Pause, resume or stop a worker, then read the workspaces again. A
    /// refusal changes nothing: it is shown, and kept, until the next read.
    /// Actions run side by side, on one worker or several.
    pub fn control(&mut self, worker: &str, control: WorkerControl, cx: &mut Context<Self>) {
        let request = self.source.control(worker, control);
        let key = self.next_control;
        self.next_control += 1;
        let task = cx.spawn(async move |this, cx| {
            let answer = request.await;
            let _ = this.update(cx, |this, cx| {
                this.controls.remove(&key);
                cx.notify();
                match answer {
                    Ok(()) => this.reload(cx),
                    Err(error) => {
                        let since = this.reads;
                        this.show_error(error.message.into(), since);
                        cx.notify();
                    }
                }
            });
        });
        self.controls.insert(key, task);
        // What waits shows at once.
        cx.notify();
    }

    /// Show `error`, set while read `since` was the newest started.
    fn show_error(&mut self, error: SharedString, since: u64) {
        self.error = Some(error);
        self.error_since = since;
    }

    /// How many pauses, resumes and stops are still waiting for an answer.
    pub fn pending_controls(&self) -> usize {
        self.controls.len()
    }

    /// The filter on a workspace's workers; `None` shows them all.
    pub fn filter(&self, workspace: &str) -> Option<FleetState> {
        self.filters.get(workspace).copied().flatten()
    }

    /// When a worker last reported, in words.
    pub fn reported_words(&self, at: Option<u64>) -> SharedString {
        self.ago(at)
    }

    /// Show only a workspace's workers in `state`; `None` shows them all.
    pub fn set_filter(
        &mut self,
        workspace: &str,
        state: Option<FleetState>,
        cx: &mut Context<Self>,
    ) {
        self.filters.insert(workspace.to_string(), state);
        cx.notify();
    }

    fn ago(&self, at: Option<u64>) -> SharedString {
        let Some(at) = at else {
            return self.copy.not_reported.clone();
        };
        let secs = (self.clock)().saturating_sub(at) / 1000;
        match secs {
            0..5 => self.copy.just_now.clone(),
            5..60 => fill(&self.copy.seconds_ago, "n", &secs.to_string()),
            60..3600 => fill(&self.copy.minutes_ago, "n", &(secs / 60).to_string()),
            _ => fill(&self.copy.hours_ago, "n", &(secs / 3600).to_string()),
        }
    }

    /// Where a worker runs, in words.
    pub fn cell_words(&self, cell: &Cell) -> SharedString {
        match cell {
            Cell::Local => self.copy.local.clone(),
            Cell::Remote(name) => fill(&self.copy.remote, "name", name),
        }
    }

    fn tile(&self, worker: &Worker) -> FleetAgent {
        let mut line = vec![
            worker.repository.clone(),
            self.cell_words(&worker.cell).to_string(),
        ];
        line.extend(worker.error.clone());
        let tile = FleetAgent::new(worker.id.clone(), worker.task.clone(), line.join(" · "))
            .state(fleet_state(worker.state))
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

    fn render_workspace(&self, workspace: &Workspace, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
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
                            .text_color(theme.muted_foreground)
                            .child(self.copy.repositories.clone()),
                    )
                    .children(repositories),
            )
            .child(dashboard)
            .into_any_element()
    }
}

/// The dashboard's state for a worker's.
pub fn fleet_state(state: WorkerState) -> FleetState {
    match state {
        WorkerState::Queued => FleetState::Waiting,
        WorkerState::Running => FleetState::Working,
        WorkerState::Paused => FleetState::Paused,
        WorkerState::Done => FleetState::Done,
        WorkerState::Failed => FleetState::Failed,
    }
}

fn system_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}

impl Render for WorkersView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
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
            .children(error)
            .children(empty)
            .children(workspaces)
    }
}
