// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The person's projects: which there are, which chats are in them, and
//! what the person does to them. A new chat in a project runs the
//! project's own preset ([`preset`](crate::preset)); one moved into it goes
//! on with the instructions it began with. The screens are in `list` and
//! `page`, what is asked in dialogs in `ask`, a chat's menu in `place`.

mod ask;
pub(super) mod files;
mod list;
mod page;
mod place;

pub(super) use ask::{footer, kept, over};
pub(super) use place::Places;

use conversation_host::kept::new_id;
use conversation_model::schema::SessionId;
use futures::FutureExt as _;
use std::collections::{BTreeMap, HashMap};
use ui::component::WindowExt as _;
use ui::component::input::InputState;
use ui::component::notification::Notification;
use ui::prelude::*;
use ui::{Entity, SharedString, Subscription, Task, Window};

use super::archive::{forget, stop_deleted};
use super::writes::Change;
use super::{ChatShell, Route, reads};
use crate::composer::Composer;
use crate::copy::projects as copy;
use crate::demo::SessionSummary;
use crate::metrics;
use crate::store::projects::{Project, ProjectChange};

/// A project's own composer, and the project's name as it says it.
struct PageComposer {
    composer: Entity<Composer>,
    name: String,
    _sent: Subscription,
}

/// The projects, as last read, and the state of their screens.
#[derive(Default)]
pub(super) struct Projects {
    all: Vec<Project>,
    /// The project a chat is in, by the chat's id in the sidebar.
    chats: BTreeMap<String, String>,
    loaded: bool,
    /// How many times they were read.
    reads: u64,
    error: Option<SharedString>,
    /// How many times something was changed here.
    changes: u64,
    search: Option<Entity<InputState>>,
    by_name: bool,
    archived_shown: bool,
    /// Each project's own composer, with what was typed in it.
    composers: HashMap<String, PageComposer>,
    /// The files of each project whose page was opened.
    files: HashMap<String, files::ProjectFiles>,
    /// The sessions of the chats begun here, by their local ids: a menu
    /// opened before a chat had one still names it so.
    named: HashMap<SharedString, SharedString>,
    /// Focus the open page's composer when it is next drawn.
    focus: bool,
    /// Whether the delete dialog's choice is to remove the chats too.
    remove_chats: bool,
    _load: Option<Task<()>>,
}

impl Projects {
    /// A chat begins in a project, under its local id.
    pub(super) fn begin(&mut self, chat: String, project: String) {
        self.changes += 1;
        self.chats.insert(chat, project);
    }

    /// A chat goes before it had a session.
    pub(super) fn leave(&mut self, chat: &str) {
        self.chats.remove(chat);
    }

    /// Open the page without giving its composer the keyboard.
    pub(super) fn leave_keyboard(&mut self) {
        self.focus = false;
    }

    /// A project's own composer, once its page was drawn.
    pub(super) fn composer(&self, id: &str) -> Option<&Entity<Composer>> {
        self.composers.get(id).map(|page| &page.composer)
    }

    /// How many times they were read.
    pub(super) fn answers(&self) -> u64 {
        self.reads
    }

    pub(super) fn get(&self, id: &str) -> Option<&Project> {
        self.all.iter().find(|project| project.id == id)
    }

    /// What the presets are derived from.
    fn words(&self) -> Vec<[&str; 4]> {
        let used = self.all.iter().filter(|project| !project.archived);
        used.map(|p| [&p.id, &p.name, &p.about, &p.instructions].map(String::as_str))
            .collect()
    }
}

impl ChatShell {
    /// The person's projects, oldest first, the archived ones too.
    pub fn projects(&self) -> &[Project] {
        &self.projects.all
    }

    /// The project a chat is in, if any.
    pub fn project_of(&self, chat: &str) -> Option<&Project> {
        self.projects.get(self.projects.chats.get(chat)?)
    }

    /// The chats in a project, in the sidebar's order.
    pub fn chats_in(&self, project: &str) -> Vec<&SessionSummary> {
        let of = |chat: &str| self.projects.chats.get(chat).map(String::as_str);
        let chats = self.sessions.iter();
        chats.filter(|s| of(&s.id) == Some(project)).collect()
    }

    /// Read the projects, and again while they cannot be read yet. An
    /// answer from before a change made here was kept is out of date.
    pub(super) fn load_projects(&mut self, cx: &mut Context<Self>) {
        let Some(backend) = &self.backend else {
            return;
        };
        let store = backend.store.projects();
        self.projects._load = Some(cx.spawn(async move |this, cx| {
            for tries in 0.. {
                let from = |this: &Self, _: &_| (this.projects.changes, this.is_saving());
                let Ok((changes, saving)) = this.read_with(cx, from) else {
                    return;
                };
                let read = match store.all().await {
                    Ok(all) => store.chats().await.map(|chats| (all, chats)),
                    Err(error) => Err(error),
                };
                let done = this.update(cx, |this, cx| match read {
                    Ok(_) if saving || this.is_saving() || this.projects.changes != changes => {
                        false
                    }
                    Ok((all, chats)) => {
                        this.projects_read(all, chats, cx);
                        true
                    }
                    Err(error) if reads::may_pass(&error) => false,
                    Err(error) => {
                        this.link_refused(super::links::Listing::Projects);
                        this.projects.error = Some(error.message.into());
                        cx.notify();
                        true
                    }
                });
                if done.unwrap_or(true) {
                    return;
                }
                let wait = metrics::read_again(tries);
                cx.background_executor().timer(wait).await;
            }
        }));
    }

    fn projects_read(
        &mut self,
        all: Vec<Project>,
        chats: BTreeMap<String, String>,
        cx: &mut Context<Self>,
    ) {
        let projects = &mut self.projects;
        let before = (projects.loaded).then(|| projects.words().concat().join("\n"));
        projects.all = all;
        // A chat with no session yet is only known here.
        projects
            .chats
            .retain(|chat, _| self.unnamed.contains(chat.as_str()));
        projects.chats.extend(chats);
        projects.loaded = true;
        projects.reads += 1;
        projects.error = None;
        let after = projects.words().concat().join("\n");
        if before.is_some_and(|before| before != after) {
            self.refresh_presets(cx);
        }
        if matches!(&self.route, Route::Project(id) if self.projects.get(id).is_none()) {
            self.go(Route::Projects, cx);
        }
        cx.notify();
    }

    /// Open a project's page, ready to type a new chat there.
    pub fn open_project(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.projects.get(id).is_none() {
            return;
        }
        self.rename = None;
        self.go(Route::Project(id.to_owned().into()), cx);
        self.projects.focus = true;
        self.load_project_files(cx);
        cx.notify();
    }

    /// Make a project and, once it is kept, open its page. A chat cannot
    /// begin in it before: its preset is derived from what is kept.
    pub fn make_project(&mut self, name: &str, about: &str, cx: &mut Context<Self>) {
        let Some(backend) = &self.backend else {
            return;
        };
        let project = Project {
            id: new_id(),
            name: name.to_owned(),
            about: about.to_owned(),
            updated_at: crate::clock::kept_ms(),
            ..Project::default()
        };
        let made = (backend.store.projects()).make(&project.id, name, about);
        self.save_then(
            async move { made.await.map_err(|error| (error.message, Vec::new())) },
            |this, cx| {
                let id = project.id.clone();
                this.projects.changes += 1;
                this.projects.all.push(project);
                this.refresh_presets(cx);
                this.open_project(&id, cx);
            },
            cx,
        );
    }

    /// Change a project, on screen at once.
    pub fn change_project(&mut self, id: &str, change: ProjectChange, cx: &mut Context<Self>) {
        let Some(backend) = &self.backend else {
            return;
        };
        let projects = backend.store.projects();
        let request = match change {
            ProjectChange::Delete => {
                let page = self.projects.composers.get(id);
                if let Some(page) = page.map(|page| page.composer.clone()) {
                    page.update(cx, |page, cx| page.stop_keeping(cx));
                }
                let (store, files) = (backend.store.clone(), self.files.clone());
                files::delete_project(store, files, id.to_owned()).boxed_local()
            }
            _ => projects.change(id, change.clone()),
        };
        let left = self.route == Route::Project(id.to_owned().into());
        if change == ProjectChange::Delete && left {
            self.go(Route::Projects, cx);
        }
        let projects = &mut self.projects;
        projects.changes += 1;
        if change == ProjectChange::Delete {
            projects.all.retain(|project| project.id != id);
            projects.chats.retain(|_, project| project != id);
            projects.composers.remove(id);
            projects.files.remove(id);
        } else if let Some(project) = projects.all.iter_mut().find(|project| project.id == id) {
            project.apply(&change);
        }
        let told = !matches!(change, ProjectChange::Pin(_));
        self.save_then(
            async move { request.await.map_err(|error| (error.message, Vec::new())) },
            move |this, cx| {
                if told {
                    this.refresh_presets(cx);
                }
            },
            cx,
        );
        cx.notify();
    }

    /// Delete a project. Its chats stay, in no project, unless the person
    /// asked to remove them too: then they are deleted first, as one chat's
    /// delete does, and the project stays if the host refuses.
    pub fn delete_project(&mut self, id: &str, chats: bool, cx: &mut Context<Self>) {
        if self.route == Route::Project(id.to_owned().into()) {
            self.go(Route::Projects, cx);
        }
        let inside: Vec<SharedString> = match chats {
            true => self.chats_in(id).iter().map(|s| s.id.clone()).collect(),
            false => Vec::new(),
        };
        // One with no session yet goes once the host took the others.
        let (unnamed, named): (Vec<_>, Vec<_>) =
            (inside.iter().cloned()).partition(|chat| self.unnamed.contains(chat));
        let Some(backend) = self.backend.clone().filter(|_| !inside.is_empty()) else {
            return self.change_project(id, ProjectChange::Delete, cx);
        };
        self.sessions.retain(|session| !named.contains(&session.id));
        self.deleted.extend(named.iter().cloned());
        for chat in &named {
            self.drop_thread(chat, cx);
        }
        let sessions: Vec<_> = (named.iter())
            .map(|chat| SessionId::new(chat.to_string()))
            .collect();
        let project = id.to_owned();
        let files = self.files.clone();
        self.marks_changed(cx);
        let (before, done) = self.next_write();
        self.save_then(
            async move {
                let _done = done;
                let _ = before.await;
                if let Err(error) = forget(&backend.store, files.as_ref(), &named).await {
                    return Err((error.message, named));
                }
                if let Err(refused) = backend.host.archive_many(&sessions).await {
                    return Err((refused.message, named));
                }
                stop_deleted(&backend.host, &sessions).await;
                for chat in &named {
                    // An archived chat is not listed, pinned or not.
                    let _ = backend.store.set_pinned(chat, false).await;
                }
                Ok(())
            },
            move |this, cx| {
                for chat in &unnamed {
                    let chat = this.now_named(chat);
                    if this.project_of(&chat).is_none_or(|p| p.id != project) {
                        continue; // Moved out meanwhile.
                    }
                    if this.route == Route::Session(chat.clone()) {
                        this.rename = None;
                        this.go(Route::Projects, cx);
                    }
                    this.sessions.retain(|session| session.id != chat);
                    this.deleted.insert(chat.clone());
                    if this.drop_thread(&chat, cx) {
                        this.sync(&chat, Change::Delete, cx);
                    }
                }
                this.marks_changed(cx);
                this.change_project(&project, ProjectChange::Delete, cx);
            },
            cx,
        );
        cx.notify();
    }

    /// Put a chat in a project, or in none, and say what that means.
    pub fn move_chat(
        &mut self,
        chat: &SharedString,
        project: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let chat = &self.now_named(chat);
        let place = project.and_then(|id| self.projects.get(id)).cloned();
        let gone = !self.sessions.iter().any(|session| session.id == *chat);
        if gone || (place.is_none() && project.is_some()) {
            return;
        }
        self.projects.changes += 1;
        match &place {
            Some(place) => (self.projects.chats).insert(chat.to_string(), place.id.clone()),
            None => self.projects.chats.remove(chat.as_ref()),
        };
        self.files_of_moved(chat, project, cx);
        // One with no session yet is placed when it has one.
        if !self.unnamed.contains(chat) {
            self.keep_place(chat, project, cx);
        }
        let said = place.map_or_else(|| copy::MOVED_OUT.to_owned(), |p| copy::moved(&p.name));
        window.push_notification(Notification::info(said), cx);
        cx.notify();
    }

    /// The host named a chat's session: keep the project it began in.
    pub(super) fn place_named(
        &mut self,
        local: &SharedString,
        named: &SharedString,
        cx: &mut Context<Self>,
    ) {
        (self.projects.named).insert(local.clone(), named.clone());
        if let Some(project) = self.projects.chats.remove(local.as_ref()) {
            (self.projects.chats).insert(named.to_string(), project.clone());
            self.projects.changes += 1;
            self.keep_place(named, Some(&project), cx);
        }
    }

    /// A chat's id now, for one it had before the host named its session.
    fn now_named(&self, chat: &SharedString) -> SharedString {
        self.projects.named.get(chat).unwrap_or(chat).clone()
    }

    fn keep_place(&mut self, chat: &SharedString, project: Option<&str>, cx: &mut Context<Self>) {
        let Some(backend) = &self.backend else {
            return;
        };
        let request = backend.store.projects().place(chat, project);
        self.save(
            async move { request.await.map_err(|error| (error.message, Vec::new())) },
            cx,
        );
    }

    /// A project's chats, and when anything in it last changed.
    fn activity(&self, project: &Project) -> (usize, u64) {
        let chats = self.chats_in(&project.id);
        let newest = chats.iter().filter_map(|chat| chat.active_at).max();
        (
            chats.len(),
            project.updated_at.max(newest.unwrap_or_default()),
        )
    }
}
