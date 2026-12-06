// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The coordinator's view: each workspace with its repositories and the
//! workers spawned in it, as tiles: what each is doing, in the app's words
//! for its status, how far it got, whether it runs on this machine or a
//! remote cell. Each tile offers only what applies ([`tiles`]): Answer and
//! Open ask the owner to show a worker's transcript; pause, resume and stop
//! go to the [`WorkerSource`], when it takes them. Each workspace can start a new worker
//! ([`start`]), and the view follows the source's changes as they happen
//! ([`live`]). A workspace whose coordinator has a thread offers to open
//! it ([`WorkersEvent::OpenThread`]).

mod board;
mod live;
mod render;
mod start;
mod tiles;

pub use render::worker_part_id;
pub use start::StartField;
pub use tiles::{WorkerAction, WorkerStatus};

use conversation_host::WorkerSource;
use conversation_host::workers::{Cell, Placement, Worker, WorkerControl, Workspace};
use conversation_model::schema::SessionId;
use std::collections::HashMap;
use std::rc::Rc;
use ui::prelude::*;
use ui::{EventEmitter, SharedString, Task};

use crate::inference::fill;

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
    pub new_worker: SharedString,
    /// The form's title; `{name}` is the workspace's.
    pub new_worker_title: SharedString,
    pub repositories_hint: SharedString,
    /// The workers a new one starts after.
    pub after: SharedString,
    pub after_hint: SharedString,
    pub placement: SharedString,
    pub place_local: SharedString,
    pub place_remote: SharedString,
    pub brief: SharedString,
    pub brief_hint: SharedString,
    pub brief_placeholder: SharedString,
    pub required: SharedString,
    pub start: SharedString,
    pub cancel: SharedString,
    /// The view follows the source's changes.
    pub live: SharedString,
    /// A worker waits on the person; `{question}` is what it asks.
    pub asks: SharedString,
    /// The button that opens a workspace's coordinator thread.
    pub thread: SharedString,
    /// Each [`WorkerStatus`], by name.
    pub queued: SharedString,
    pub running: SharedString,
    pub waiting: SharedString,
    pub paused: SharedString,
    pub done: SharedString,
    pub failed: SharedString,
    /// The filter that shows every worker.
    pub all: SharedString,
    /// No worker of a workspace has the status filtered on.
    pub none_in_status: SharedString,
    /// Each [`WorkerAction`], by name.
    pub answer: SharedString,
    pub open: SharedString,
    pub pause: SharedString,
    pub resume: SharedString,
    pub stop: SharedString,
    /// A workspace's summary; `{n}` is how many are running.
    pub running_now: SharedString,
    /// `{amount}` is what its workers spent.
    pub spent: SharedString,
    /// A worker's steps; `{n}` is the count.
    pub steps: SharedString,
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
            new_worker: "New worker".into(),
            new_worker_title: "New worker in {name}".into(),
            repositories_hint: "Choose one or more.".into(),
            after: "Starts after".into(),
            after_hint: "Optional. It waits until each of these is done.".into(),
            placement: "Runs on".into(),
            place_local: "This machine".into(),
            place_remote: "A remote cell".into(),
            brief: "Brief".into(),
            brief_hint: "What the worker should do. Its first line names the task.".into(),
            brief_placeholder: "Fix the flaky test in the gateway and open a pull request.".into(),
            required: "Required.".into(),
            start: "Start worker".into(),
            cancel: "Cancel".into(),
            live: "Live".into(),
            asks: "Asks: {question}".into(),
            thread: "Open thread".into(),
            queued: "Queued".into(),
            running: "Running".into(),
            waiting: "Waiting".into(),
            paused: "Paused".into(),
            done: "Done".into(),
            failed: "Failed".into(),
            all: "All".into(),
            none_in_status: "No workers with this status.".into(),
            answer: "Answer".into(),
            open: "Open".into(),
            pause: "Pause".into(),
            resume: "Resume".into(),
            stop: "Stop".into(),
            running_now: "{n} running now".into(),
            spent: "{amount} spent".into(),
            steps: "{n} steps".into(),
        }
    }
}

/// What the view asks of its owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkersEvent {
    /// Show this worker's transcript.
    OpenTranscript(SessionId),
    /// Show this worker's transcript to answer what it asks there.
    Answer(SessionId),
    /// A worker was started, by id.
    Started(String),
    /// Show a workspace's coordinator thread, which the person writes in.
    OpenThread {
        /// The workspace, by id.
        workspace: String,
        /// Its thread.
        session: SessionId,
    },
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
    filters: HashMap<String, Option<WorkerStatus>>,
    clock: Clock,
    _load: Option<Task<()>>,
    /// Each pause, resume or stop runs in its own task, keyed by when it
    /// was asked for, so a later one never drops an earlier one; each
    /// leaves the map once answered.
    controls: HashMap<u64, Task<()>>,
    next_control: u64,
    /// Where the source can place new workers.
    placements: Vec<Placement>,
    /// The form to start a worker, if open.
    start: Option<start::StartForm>,
    /// The number the next form opens with, so a late answer finds the
    /// form it belongs to.
    next_start_form: u64,
    /// Each start runs in its own task, keyed by when it was asked for.
    starts: HashMap<u64, Task<()>>,
    next_start: u64,
    /// Whether a read is on its way.
    reading: bool,
    /// Workers changed or started while the read in flight was on its
    /// way, by workspace: that read may predate them.
    landed: Vec<(String, Worker)>,
    /// Whether another read is due once the one in flight lands: a change
    /// asked for one while it was on its way.
    again: bool,
    /// Whether the source's changes are being followed.
    live: bool,
    _changes: Option<Task<()>>,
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
            placements: Vec::new(),
            start: None,
            next_start_form: 0,
            starts: HashMap::new(),
            next_start: 0,
            reading: false,
            landed: Vec::new(),
            again: false,
            live: false,
            _changes: None,
        };
        this.placements = this.source.placements();
        this.follow(cx);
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
        self.reading = true;
        self.landed.clear();
        self.again = false;
        self._load = Some(cx.spawn(async move |this, cx| {
            let answer = request.await;
            let _ = this.update(cx, |this, cx| {
                this.loaded = true;
                this.reading = false;
                let fresh = read > this.error_since || this.error.is_none();
                match answer {
                    Ok(mut workspaces) => {
                        this.lay_landed(&mut workspaces);
                        // A form on a workspace gone closes.
                        if let Some(form) = &this.start
                            && !workspaces.iter().any(|w| w.id == form.workspace)
                        {
                            this.start = None;
                        }
                        this.workspaces = workspaces;
                        if fresh {
                            this.error = None;
                        }
                    }
                    Err(error) => {
                        // What landed meanwhile stays shown, on what was
                        // read before, and is not carried to a later read.
                        let mut shown = std::mem::take(&mut this.workspaces);
                        this.lay_landed(&mut shown);
                        this.workspaces = shown;
                        if fresh {
                            this.show_error(error.message.into(), read);
                        }
                    }
                }
                if std::mem::take(&mut this.again) {
                    this.reload(cx);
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

    /// Ask to show a workspace's coordinator thread. A workspace with none
    /// has no button for it, and asking does nothing.
    pub fn open_thread(&mut self, workspace: &str, cx: &mut Context<Self>) {
        let session = self
            .workspaces
            .iter()
            .find(|w| w.id == workspace)
            .and_then(|w| w.thread.clone());
        if let Some(session) = session {
            cx.emit(WorkersEvent::OpenThread {
                workspace: workspace.to_string(),
                session,
            });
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
    pub fn filter(&self, workspace: &str) -> Option<WorkerStatus> {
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
        state: Option<WorkerStatus>,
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
}

fn system_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}
