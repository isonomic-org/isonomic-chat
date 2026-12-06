// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Starting a worker in a workspace: a form for the repositories it works
//! in, the workers it starts after, where it runs and its brief, handed to
//! the source as a [`WorkerBrief`]. Nothing starts until a repository and a
//! placement are chosen and the brief has words; a start already on its
//! way is not asked for twice.

use super::{WorkersEvent, WorkersView};
use conversation_host::HostError;
use conversation_host::workers::{Placement, Worker, WorkerBrief, WorkerState};
use ui::component::input::{InputEvent, TextareaState};
use ui::prelude::*;
use ui::{App, Entity, SharedString, Subscription, Window};

/// A part of the form a start found missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartField {
    /// No repository is chosen.
    Repository,
    /// No placement is chosen.
    Placement,
    /// The brief is empty, or spaces only.
    Brief,
}

/// The form open on one workspace.
pub(crate) struct StartForm {
    /// Which form this is: each one opened gets the next number.
    pub(crate) generation: u64,
    pub(crate) workspace: String,
    /// The repositories chosen, by name.
    pub(crate) repositories: Vec<String>,
    /// The workers it starts after, by id.
    pub(crate) after: Vec<String>,
    pub(crate) placement: Option<Placement>,
    pub(crate) brief: Entity<TextareaState>,
    pub(crate) missing: Option<StartField>,
    pub(crate) error: Option<SharedString>,
    pub(crate) starting: bool,
    _events: Subscription,
}

impl WorkersView {
    /// Where the source can place new workers; none means it cannot start
    /// them, and no workspace offers to.
    pub fn placements(&self) -> &[Placement] {
        &self.placements
    }

    /// Open the form to start a worker in `workspace`, in place of any
    /// other. A workspace with one repository has it chosen; the first
    /// placement the source offers is chosen.
    pub fn new_worker(&mut self, workspace: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(found) = self.workspaces.iter().find(|w| w.id == workspace) else {
            return;
        };
        if self.placements.is_empty() {
            return;
        }
        let repositories = match found.repositories.as_slice() {
            [only] => vec![only.name.clone()],
            _ => Vec::new(),
        };
        let placeholder = self.copy.brief_placeholder.clone();
        let brief = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 8)
                .placeholder(placeholder)
        });
        let events = cx.subscribe_in(&brief, window, |this, _, event, _, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(form) = &mut this.start
                && form.missing == Some(StartField::Brief)
            {
                form.missing = None;
                cx.notify();
            }
        });
        brief.update(cx, |brief, cx| brief.focus(window, cx));
        let generation = self.next_start_form;
        self.next_start_form += 1;
        self.start = Some(StartForm {
            generation,
            workspace: workspace.to_string(),
            repositories,
            after: Vec::new(),
            placement: self.placements.first().copied(),
            brief,
            missing: None,
            error: None,
            starting: false,
            _events: events,
        });
        cx.notify();
    }

    /// The workspace the form is open on, if it is.
    pub fn new_worker_in(&self) -> Option<&str> {
        self.start.as_ref().map(|f| f.workspace.as_str())
    }

    /// Choose a repository the new worker works in, by name, or leave it
    /// out. A name the workspace does not hold changes nothing, nor does
    /// any choice while the form's start is on its way.
    pub fn set_repository(&mut self, name: &str, chosen: bool, cx: &mut Context<Self>) {
        let Some(form) = self.start.as_mut().filter(|f| !f.starting) else {
            return;
        };
        let held = self
            .workspaces
            .iter()
            .find(|w| w.id == form.workspace)
            .is_some_and(|w| w.repositories.iter().any(|r| r.name == name));
        if !held {
            return;
        }
        form.repositories.retain(|r| r != name);
        if chosen {
            form.repositories.push(name.to_string());
            if form.missing == Some(StartField::Repository) {
                form.missing = None;
            }
        }
        cx.notify();
    }

    /// Have the new worker start after another of its workspace, by id,
    /// or not. A worker the workspace does not hold, or one already done,
    /// changes nothing, nor does any choice while the start is on its way.
    pub fn set_after(&mut self, worker: &str, chosen: bool, cx: &mut Context<Self>) {
        let Some(form) = self.start.as_mut().filter(|f| !f.starting) else {
            return;
        };
        let waits = self
            .workspaces
            .iter()
            .find(|w| w.id == form.workspace)
            .and_then(|w| w.workers.iter().find(|w| w.id == worker))
            .is_some_and(|w| w.state != WorkerState::Done);
        if !waits {
            return;
        }
        form.after.retain(|id| id != worker);
        if chosen {
            form.after.push(worker.to_string());
        }
        cx.notify();
    }

    /// Choose where the new worker runs. A placement the source does not
    /// offer changes nothing, nor does any choice while the form's start is
    /// on its way.
    pub fn pick_placement(&mut self, placement: Placement, cx: &mut Context<Self>) {
        let offered = self.placements.contains(&placement);
        let Some(form) = self.start.as_mut().filter(|f| offered && !f.starting) else {
            return;
        };
        form.placement = Some(placement);
        if form.missing == Some(StartField::Placement) {
            form.missing = None;
        }
        cx.notify();
    }

    /// Type the brief. While the form's start is on its way, the brief it
    /// sent stays as it is.
    pub fn fill_brief(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(form) = self.start.as_ref().filter(|f| !f.starting) {
            let text = text.to_string();
            form.brief
                .update(cx, |brief, cx| brief.set_value(text, window, cx));
        }
    }

    /// The form as a brief, its words trimmed, once everything is chosen.
    pub fn worker_brief(&self, cx: &App) -> Result<WorkerBrief, StartField> {
        let form = self.start.as_ref().ok_or(StartField::Brief)?;
        let workspace = self.workspaces.iter().find(|w| w.id == form.workspace);
        // In the workspace's order, whatever order they were chosen in.
        let repositories: Vec<String> = workspace
            .into_iter()
            .flat_map(|w| w.repositories.iter())
            .filter(|r| form.repositories.contains(&r.name))
            .map(|r| r.name.clone())
            .collect();
        if repositories.is_empty() {
            return Err(StartField::Repository);
        }
        let after: Vec<String> = workspace
            .into_iter()
            .flat_map(|w| w.workers.iter())
            // One that finished since it was chosen is no longer waited on.
            .filter(|w| form.after.contains(&w.id) && w.state != WorkerState::Done)
            .map(|w| w.id.clone())
            .collect();
        let placement = form.placement.ok_or(StartField::Placement)?;
        let brief = form.brief.read(cx).value().trim().to_string();
        if brief.is_empty() {
            return Err(StartField::Brief);
        }
        Ok(WorkerBrief {
            workspace: form.workspace.clone(),
            repositories,
            after,
            placement,
            brief,
        })
    }

    /// What a start found missing.
    pub fn start_missing(&self) -> Option<StartField> {
        self.start.as_ref().and_then(|f| f.missing)
    }

    /// Why the form's last start failed, in the source's words.
    pub fn start_error(&self) -> Option<&SharedString> {
        self.start.as_ref().and_then(|f| f.error.as_ref())
    }

    /// Whether the form's start is on its way.
    pub fn is_starting(&self) -> bool {
        self.start.as_ref().is_some_and(|f| f.starting)
    }

    /// How many starts are still waiting for an answer.
    pub fn pending_starts(&self) -> usize {
        self.starts.len()
    }

    /// Start the worker the form describes. While its start is on its way,
    /// asking again does nothing.
    pub fn start_worker(&mut self, cx: &mut Context<Self>) {
        if self.is_starting() {
            return;
        }
        let brief = self.worker_brief(cx);
        let Some(form) = &mut self.start else {
            return;
        };
        let brief = match brief {
            Ok(brief) => brief,
            Err(missing) => {
                form.missing = Some(missing);
                cx.notify();
                return;
            }
        };
        form.missing = None;
        form.error = None;
        form.starting = true;
        // What was sent stays on the form until the source answers.
        form.brief
            .update(cx, |brief, cx| brief.set_disabled(true, cx));
        let generation = form.generation;
        let workspace = brief.workspace.clone();
        let request = self.source.start(brief);
        let key = self.next_start;
        self.next_start += 1;
        let task = cx.spawn(async move |this, cx| {
            let answer = request.await;
            let _ = this.update(cx, |this, cx| {
                this.starts.remove(&key);
                this.started(answer, &workspace, generation, cx);
            });
        });
        self.starts.insert(key, task);
        cx.notify();
    }

    /// A start's answer. The workspace takes the new worker whatever form
    /// is open; only the form it came from closes or shows the refusal.
    fn started(
        &mut self,
        answer: Result<Worker, HostError>,
        workspace: &str,
        generation: u64,
        cx: &mut Context<Self>,
    ) {
        let own = self
            .start
            .as_ref()
            .is_some_and(|f| f.generation == generation);
        match answer {
            Ok(worker) => {
                let id = worker.id.clone();
                self.take_worker(workspace, worker, cx);
                if own {
                    self.start = None;
                }
                cx.emit(WorkersEvent::Started(id));
            }
            Err(error) => match self.start.as_mut().filter(|_| own) {
                Some(form) => {
                    form.error = Some(error.message.into());
                    form.starting = false;
                    form.brief
                        .update(cx, |brief, cx| brief.set_disabled(false, cx));
                }
                // Its form was closed or replaced: the refusal is still
                // told, as the view's error.
                None => {
                    let since = self.reads;
                    self.show_error(error.message.into(), since);
                }
            },
        }
        cx.notify();
    }

    /// Close the form and start nothing. A start already on its way still
    /// lands.
    pub fn cancel_new_worker(&mut self, cx: &mut Context<Self>) {
        self.start = None;
        cx.notify();
    }
}
