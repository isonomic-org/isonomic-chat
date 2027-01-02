// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What every chat shares: one tool desk, so a chat that is not on screen
//! can use Chat's tools too, and the artifacts those tools make, which open
//! in the second pane.

use conversation_host::found::Texts;
use conversation_host::kept::{Artifacts, Reach};
use conversation_host::library::PlaceOf;
use conversation_host::{
    ClientChannel, ConversationHost, HostChannel, SessionEntry, SessionTools, every_session,
    origins,
};
use conversation_model::schema::SessionId;
use conversation_ui::{ArtifactShelf, ConversationView, ShelfCopy, ShelfEvent, ToolRegistry};
use futures::FutureExt as _;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use ui::prelude::*;
use ui::{Entity, SharedString, Subscription, Task};

use super::found::Words;
use super::project_access::ProjectAccess;
use super::projects::files::{READ_PROJECT_FILE, reader};
use super::{ChatShell, Route};
use crate::store::projects::ProjectStore;
use crate::{Backend, copy};

/// A call left open by an app that stopped is answered when its chat
/// changed this recently: a day, as long as an approval waits.
const CATCH_UP_MS: u64 = 86_400_000;

/// The desk and the shelf, for as long as the shell lives.
pub(super) struct Kept {
    desk: SessionTools,
    pub(super) access: ProjectAccess,
    shelf: Entity<ArtifactShelf>,
    artifacts: Artifacts,
    rows: ToolRegistry,
    /// What was said in every chat, for search.
    pub(super) words: Words,
    /// Whether the calls left open were looked for.
    caught_up: bool,
    _serving: Task<()>,
    _asked: Subscription,
    _heard: Task<()>,
}

impl Kept {
    pub(super) fn new(backend: &Backend, cx: &mut Context<ChatShell>) -> Self {
        let host = backend.host.clone();
        let channel: Rc<dyn ClientChannel> = Rc::new(HostChannel(host.clone()));
        let (desk, _serving) = conversation_ui::session_tools(host.clone(), channel, cx);
        let reach = project_reach(host, backend.store.projects());
        let artifacts = Artifacts::new(backend.store.artifacts(), reach);
        desk.set_asks(conversation_ui::ask_tool_specs());
        desk.add_tools(artifacts.tools());
        let access = ProjectAccess::default();
        let project_of = project_of(
            backend.host.clone(),
            backend.store.projects(),
            access.clone(),
        );
        desk.add_tools([reader(backend.store.projects().files(), project_of)]);
        let _heard = ChatShell::hear_of_artifacts(&artifacts, cx);
        let shelf = cx.new(|cx| ArtifactShelf::new(artifacts.clone(), ShelfCopy::default(), cx));
        let _asked = cx.subscribe(&shelf, |this, _, event, cx| match event {
            ShelfEvent::Close => this.close_panel(cx),
            ShelfEvent::Save { file_name, text } => {
                this.save_file(file_name.clone(), text.clone(), cx);
            }
        });
        let rows =
            ToolRegistry::standard().with_reader(READ_PROJECT_FILE, copy::projects::FILE_READ);
        let words = Words::new(Texts::new(backend.host.clone(), backend.store.texts()));
        Self {
            words,
            access,
            desk,
            rows: ArtifactShelf::rows(&shelf, rows, cx),
            caught_up: false,
            shelf,
            artifacts,
            _serving,
            _asked,
            _heard,
        }
    }

    /// Answer the calls left open when Chat last stopped, once, from the
    /// first list of the sessions: forks too, as a chat goes on in one.
    pub(super) fn catch_up(&mut self, entries: &[SessionEntry]) {
        if std::mem::replace(&mut self.caught_up, true) {
            return;
        }
        let since = crate::clock::kept_ms().saturating_sub(CATCH_UP_MS);
        let recent = entries.iter().filter(|entry| entry.updated_at >= since);
        self.desk.catch_up_on(recent.map(|entry| entry.id.clone()));
    }

    /// Give a conversation the desk and the rows of Chat's own tools.
    pub(super) fn equip(&self, view: &mut ConversationView, cx: &mut Context<ConversationView>) {
        view.set_session_tools(self.desk.clone());
        view.set_tool_rows(self.rows.clone(), cx);
    }
}

impl ChatShell {
    /// The artifacts opened in this window, on a backend.
    pub fn shelf(&self) -> Option<&Entity<ArtifactShelf>> {
        self.kept.as_ref().map(|kept| &kept.shelf)
    }

    /// The artifacts themselves, on a backend.
    pub(super) fn kept_artifacts(&self) -> Option<Artifacts> {
        self.kept.as_ref().map(|kept| kept.artifacts.clone())
    }

    /// Close the detail open beside the conversation or the artifacts, and
    /// its pane.
    fn close_panel(&mut self, cx: &mut Context<Self>) {
        if self.route == Route::Artifacts {
            return self.close_artifact(cx);
        }
        if let Some(thread) = self.shown_thread().cloned() {
            thread.update(cx, |thread, cx| thread.close_detail(cx));
        }
        self.set_second_pane_open(false, cx);
    }

    /// Ask the person where, and write the file there.
    pub(super) fn save_file(
        &mut self,
        name: SharedString,
        text: SharedString,
        cx: &mut Context<Self>,
    ) {
        // In Desktop the window owns the picker, write and outcome. A
        // refusal must not open a second picker or bypass the size limit.
        if let Some(window) = &self.save_window {
            if text.len() > isonomic_app::MAX_OPENED_FILE
                || !window.request(isonomic_app::WindowRequest::SaveFile(
                    isonomic_app::SaveFile {
                        content_type: media_type(&name).into(),
                        name: name.to_string(),
                        data: text.as_bytes().to_vec(),
                    },
                ))
            {
                self.save_error = Some(copy::FILE_NOT_SAVED.into());
                cx.notify();
            }
            return;
        }
        // Standalone shells have no Desktop to take a file request.
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
        let home = home.map(PathBuf::from).unwrap_or_default();
        let asked = cx.prompt_for_new_path(&home, Some(&name));
        cx.spawn(async move |this, cx| {
            let path = match asked.await {
                Ok(Ok(Some(path))) => path,
                // They thought better of it.
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(_)) => return Self::not_saved(&this, cx),
            };
            let write = async move { std::fs::write(path, text.as_bytes()) };
            if cx.background_executor().spawn(write).await.is_err() {
                Self::not_saved(&this, cx);
            }
        })
        .detach();
    }

    fn not_saved(this: &ui::WeakEntity<Self>, cx: &mut ui::AsyncApp) {
        let _ = this.update(cx, |this, cx| {
            this.save_error = Some(copy::FILE_NOT_SAVED.into());
            cx.notify();
        });
    }
}

/// Exports are UTF-8. Keep unfamiliar code extensions as plain text.
fn media_type(name: &str) -> &'static str {
    let extension = name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase());
    match extension.as_deref() {
        Some("md") => "text/markdown",
        Some("csv") => "text/csv",
        Some("html") => "text/html",
        Some("json") => "application/json",
        Some("css") => "text/css",
        Some("js") => "text/javascript",
        _ => "text/plain",
    }
}

/// Lets a chat reach what its own earlier versions made, and what any chat
/// in the same project made. Which project a chat is in is looked up at
/// each call: a chat can be moved while it runs.
fn project_reach(host: Rc<dyn ConversationHost>, projects: Rc<dyn ProjectStore>) -> Reach {
    Rc::new(move |session, made_in| {
        let (host, projects) = (host.clone(), projects.clone());
        async move {
            let sessions = every_session(&*host).await?;
            let from = origins(&sessions, &session);
            if from.contains(&made_in) {
                return Ok(true);
            }
            let chats = projects.chats().await?;
            let project = placed(&chats, &from);
            Ok(project.is_some() && project == placed(&chats, &origins(&sessions, &made_in)))
        }
        .boxed_local()
    })
}

/// The project of the first of a chat's versions that is in one.
fn placed(chats: &BTreeMap<String, String>, versions: &[SessionId]) -> Option<String> {
    let mut placed = versions.iter().filter_map(|id| chats.get(id.as_str()));
    placed.next().cloned()
}

/// The project a chat is in now, by any of its versions.
fn project_of(
    host: Rc<dyn ConversationHost>,
    projects: Rc<dyn ProjectStore>,
    access: ProjectAccess,
) -> PlaceOf {
    Rc::new(move |session| {
        let (host, projects) = (host.clone(), projects.clone());
        let route = access.route(session.as_str(), false);
        async move {
            let chats = projects.chats().await?;
            let project = match chats.get(session.as_str()) {
                Some(project) => Some(project.clone()),
                None => {
                    let sessions = every_session(&*host).await?;
                    placed(&chats, &origins(&sessions, &session))
                }
            };
            if project.is_some() {
                if let Some(route) = route
                    && route.current(&*host).await
                {
                    return Ok(project);
                }
                return Err(conversation_host::HostError::new(
                    "permission_denied",
                    "Choose a model and start a new chat to read project files.",
                ));
            }
            Ok(None)
        }
        .boxed_local()
    })
}
