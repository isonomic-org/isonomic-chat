// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Back and forward through the screens, on the kit's [`History`]: every
//! screen the person goes to is a step, and a step whose chat, project or
//! worker is gone is dropped before moving.

use ui::base::History;
use ui::{Context, Window};

use super::{ChatShell, Route};
use crate::{GoBack, GoForward};

/// How many screens back the person can go.
const STEPS: usize = 100;

/// A trail that starts on home.
pub(super) fn start() -> History<Route> {
    let mut trail = History::new().max_entries(STEPS);
    trail.push(Route::Home);
    trail
}

impl ChatShell {
    /// Mark a screen as the newest step, unless the person is on it already
    /// (as after going back to it).
    pub(super) fn step(&mut self, route: &Route) {
        if self.trail.current() != Some(route) {
            self.trail.push(route.clone());
        }
    }

    /// Whether going back is possible.
    pub fn can_go_back(&self) -> bool {
        self.trail.can_back()
    }

    /// Whether going forward is possible.
    pub fn can_go_forward(&self) -> bool {
        self.trail.can_forward()
    }

    /// Go to the screen before this one.
    pub fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.forget_gone();
        let mut moved = 0;
        while let Some(route) = self.trail.back() {
            if route != self.route {
                return self.visit(route, window, cx);
            }
            moved += 1;
        }
        // Only this screen was behind: stay on its step.
        (0..moved).for_each(|_| drop(self.trail.forward()));
    }

    /// Go to the screen the person came back from.
    pub fn go_forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.forget_gone();
        let mut moved = 0;
        while let Some(route) = self.trail.forward() {
            if route != self.route {
                return self.visit(route, window, cx);
            }
            moved += 1;
        }
        (0..moved).for_each(|_| drop(self.trail.back()));
    }

    /// A chat the host has just named keeps its steps, under its name.
    pub(super) fn rename_steps(&mut self, was: &Route, named: &Route) {
        let rename = |step: &Route| match step == was {
            true => named.clone(),
            false => step.clone(),
        };
        let behind: Vec<Route> = self.trail.entries().map(rename).collect();
        let ahead: Vec<Route> = self.trail.forward_entries().map(rename).collect();
        self.trail.clear();
        for step in behind.into_iter().chain(ahead.iter().cloned()) {
            self.trail.push(step);
        }
        (0..ahead.len()).for_each(|_| drop(self.trail.back()));
    }

    /// Drop the steps whose chat, project or worker is gone.
    fn forget_gone(&mut self) {
        let sessions = &self.sessions;
        let projects = &self.projects;
        let screens = &self.screens;
        self.trail.retain(|route| match route {
            Route::Session(id) => sessions.iter().any(|chat| &chat.id == id),
            Route::Project(id) => projects.get(id).is_some(),
            Route::Transcript(id) => screens.transcript.as_ref().is_some_and(|(t, _)| t == id),
            Route::Thread(id) => screens.thread.as_ref().is_some_and(|(t, _)| t == id),
            Route::Home
            | Route::Settings
            | Route::Projects
            | Route::Artifacts
            | Route::Archived => true,
        });
    }

    /// Open a step's screen as its own opener does.
    fn visit(&mut self, route: Route, window: &mut Window, cx: &mut Context<Self>) {
        match route {
            Route::Home => self.new_chat(window, cx),
            Route::Session(id) => self.open_session(id, window, cx),
            Route::Settings => self.open_settings_page(self.settings_page(), cx),
            Route::Projects => self.open_projects(cx),
            Route::Project(id) => self.open_project(&id, cx),
            Route::Artifacts => self.open_artifacts(cx),
            Route::Archived => self.open_archived(cx),
            Route::Transcript(_) | Route::Thread(_) => {
                self.go(route, cx);
                cx.notify();
            }
        }
    }

    pub(super) fn on_go_back(&mut self, _: &GoBack, window: &mut Window, cx: &mut Context<Self>) {
        self.go_back(window, cx);
    }

    pub(super) fn on_go_forward(
        &mut self,
        _: &GoForward,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.go_forward(window, cx);
    }
}
