// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! All the artifacts Chat keeps (design CH-09): which there are, and what
//! the person does with a whole one. The screen is in `page`; one opened
//! from it is the shelf's own panel, in the second pane.

mod page;

use conversation_host::kept::{ArtifactKind, Artifacts, KeptArtifact, ListedArtifact};
use conversation_host::{HostError, every_session, origins};
use conversation_ui::ArtifactShelf;
use futures::StreamExt as _;
use std::collections::HashMap;
use ui::component::WindowExt as _;
use ui::component::button::ButtonVariant;
use ui::component::input::{Input, InputState};
use ui::extra::labelled_field::LabelledField;
use ui::prelude::*;
use ui::{AnyElement, Entity, SharedString, Task, Window};

use super::projects::{footer, kept as as_kept, over};
use super::{ChatShell, Place, Route, reads};
use crate::copy::artifacts as copy;
use crate::metrics;

/// Which artifacts the screen shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ArtifactTab {
    /// All but those in the trash.
    #[default]
    All,
    /// Those of one kind.
    Kind(ArtifactKind),
    /// Those in the trash.
    Trash,
}

/// The artifacts, as last read, and the state of their screen.
#[derive(Default)]
pub(super) struct Page {
    all: Vec<ListedArtifact>,
    /// The chat each session belongs to, for those that made one.
    chats: HashMap<String, SharedString>,
    loaded: bool,
    failed: bool,
    /// How many times they were read.
    reads: u64,
    /// How many times one was changed, here or by a model.
    changes: u64,
    tab: ArtifactTab,
    search: Option<Entity<InputState>>,
    /// How many tiles are drawn.
    tiles: usize,
    /// Last column count measured in the library pane.
    columns: u16,
    /// The one open beside the list, as it was when it was opened: it can
    /// leave the list while the person writes in it.
    open: Option<KeptArtifact>,
    _load: Option<Task<()>>,
}

impl Page {
    /// How many times they were read.
    pub(super) fn answers(&self) -> u64 {
        self.reads
    }
}

impl ChatShell {
    /// The artifacts as last read, those in the trash too.
    pub fn all_artifacts(&self) -> &[ListedArtifact] {
        &self.artifacts.all
    }

    /// The one open beside the list, if any.
    pub fn open_artifact_id(&self) -> Option<&str> {
        self.artifacts.open.as_ref().map(|open| open.id.as_str())
    }

    fn listed_artifact(&self, id: &str) -> Option<&ListedArtifact> {
        let mut all = self.artifacts.all.iter();
        all.find(|listed| listed.artifact.id == id)
    }

    /// The chat an artifact was made in, while it is there to open.
    pub fn chat_of_artifact(&self, id: &str) -> Option<&SharedString> {
        let session = self.listed_artifact(id)?.artifact.session.as_ref()?;
        let chat = self.artifacts.chats.get(session.as_str())?;
        let mut listed = self.sessions.iter().chain(self.archived());
        listed.any(|other| other.id == *chat).then_some(chat)
    }

    /// Open the Artifacts screen, reading them again.
    pub fn open_artifacts(&mut self, cx: &mut Context<Self>) {
        self.rename = None;
        self.go(Route::Artifacts, cx);
        self.artifacts.tiles = metrics::TILES;
        self.load_artifacts(cx);
        cx.notify();
    }

    /// Show those of one kind, or those in the trash.
    pub fn show_artifacts(&mut self, tab: ArtifactTab, cx: &mut Context<Self>) {
        self.artifacts.tab = tab;
        self.artifacts.tiles = metrics::TILES;
        cx.notify();
    }

    /// Open one beside the list.
    pub fn open_artifact(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(listed) = self.listed_artifact(id) else {
            return;
        };
        let open = listed.artifact.clone();
        self.leave_artifact(cx);
        self.artifacts.open = Some(open);
        self.set_second_pane_open(true, cx);
    }

    /// Open the one a link names: `false` when it is not known.
    pub(super) fn go_to_artifact(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let Some(listed) = self.listed_artifact(id) else {
            return false;
        };
        let tab = match listed.artifact.trashed {
            true => ArtifactTab::Trash,
            false => ArtifactTab::All,
        };
        self.open_artifacts(cx);
        self.show_artifacts(tab, cx);
        self.open_artifact(id, cx);
        true
    }

    /// Nothing is open beside the list. What is being written is kept.
    fn leave_artifact(&mut self, cx: &mut Context<Self>) {
        self.artifacts.open = None;
        if let Some(shelf) = self.shelf().cloned() {
            shelf.update(cx, |shelf, cx| shelf.forget(cx));
        }
    }

    /// Close the one open beside the list, and its pane.
    pub(super) fn close_artifact(&mut self, cx: &mut Context<Self>) {
        self.leave_artifact(cx);
        self.set_second_pane_open(false, cx);
    }

    /// The panel of the one open beside the list, while the list is shown.
    pub(super) fn artifact_panel(&self) -> Option<AnyElement> {
        if self.route != Route::Artifacts {
            return None;
        }
        let open = self.artifacts.open.as_ref()?;
        // One deleted elsewhere: the panel says so, or shows what the
        // person was writing.
        let listed = self.listed_artifact(&open.id).map(|l| &l.artifact);
        Some(ArtifactShelf::panel(self.shelf()?, listed.unwrap_or(open)))
    }

    /// Hear of every artifact written from now on: the list on screen is
    /// read again.
    pub(super) fn hear_of_artifacts(artifacts: &Artifacts, cx: &mut Context<Self>) -> Task<()> {
        let mut changes = artifacts.changes();
        cx.spawn(async move |this, cx| {
            while changes.next().await.is_some() {
                // One reading for all that came at once.
                while changes.try_recv().is_ok() {}
                let told = this.update(cx, |this, cx| {
                    this.artifacts.changes += 1;
                    if this.route == Route::Artifacts {
                        this.load_artifacts(cx);
                    }
                });
                if told.is_err() {
                    return;
                }
            }
        })
    }

    /// Read them, and again while they cannot be read yet, or one was
    /// changed meanwhile.
    pub(super) fn load_artifacts(&mut self, cx: &mut Context<Self>) {
        let (Some(backend), Some(artifacts)) = (&self.backend, self.kept_artifacts()) else {
            return;
        };
        let host = backend.host.clone();
        self.artifacts._load = Some(cx.spawn(async move |this, cx| {
            for tries in 0.. {
                let from = |this: &Self, _: &_| (this.artifacts.changes, this.is_saving());
                let Ok((changes, saving)) = this.read_with(cx, from) else {
                    return;
                };
                let read = artifacts.all().await;
                // Without the sessions each is its own chat.
                let sessions = every_session(&*host).await.unwrap_or_default();
                let done = this.update(cx, |this, cx| {
                    let current = !saving && !this.is_saving() && this.artifacts.changes == changes;
                    let page = &mut this.artifacts;
                    match read {
                        // What is shown is from before, or newer.
                        Ok(_) if !current => return false,
                        Ok(all) => {
                            let made_in = all.iter().filter_map(|l| l.artifact.session.clone());
                            let mut chats = HashMap::new();
                            for session in made_in {
                                chats.entry(session.0.clone()).or_insert_with(|| {
                                    let from = origins(&sessions, &session);
                                    from.last().map_or_else(Default::default, |first| {
                                        SharedString::from(first.0.clone())
                                    })
                                });
                            }
                            (page.all, page.chats) = (all, chats);
                            (page.loaded, page.failed) = (true, false);
                            page.reads += 1;
                        }
                        Err(error) if reads::may_pass(&error) => return false,
                        Err(_) => {
                            page.failed = true;
                            this.link_refused(super::links::Listing::Artifacts);
                        }
                    }
                    this.look_again(cx);
                    cx.notify();
                    true
                });
                if done.unwrap_or(true) {
                    return;
                }
                let wait = metrics::read_again(tries);
                cx.background_executor().timer(wait).await;
            }
        }));
    }

    /// One open that is no longer listed was deleted elsewhere: its panel
    /// reads it again, to say so.
    fn look_again(&mut self, cx: &mut Context<Self>) {
        let open = self.open_artifact_id().map(str::to_owned);
        let gone = open.filter(|id| self.listed_artifact(id).is_none());
        if let (Some(id), Some(shelf)) = (gone, self.shelf().cloned()) {
            shelf.update(cx, |shelf, cx| shelf.read_again(&id, cx));
        }
    }

    /// Go to a screen. One left open beside the artifacts closes.
    pub(super) fn go(&mut self, route: Route, cx: &mut Context<Self>) {
        if route != Route::Artifacts && self.artifacts.open.is_some() {
            self.close_artifact(cx);
        }
        self.step(&route);
        self.route = route;
        self.rest_others(cx);
    }

    /// Keep a change that is on screen already.
    fn keep_artifact(
        &mut self,
        change: impl Future<Output = Result<(), HostError>> + 'static,
        cx: &mut Context<Self>,
    ) {
        self.artifacts.changes += 1;
        self.save(
            async move { change.await.map_err(|error| (error.message, Vec::new())) },
            cx,
        );
        cx.notify();
    }

    /// Give one another title.
    pub fn rename_artifact(&mut self, id: &str, title: &str, cx: &mut Context<Self>) {
        let Some(artifacts) = self.kept_artifacts() else {
            return;
        };
        let all = &mut self.artifacts.all;
        if let Some(listed) = all.iter_mut().find(|listed| listed.artifact.id == id) {
            listed.artifact.title = title.to_owned();
        }
        let (id, title) = (id.to_owned(), title.to_owned());
        self.keep_artifact(async move { artifacts.rename(&id, &title).await }, cx);
    }

    /// Make a copy of one, as it is now.
    pub fn duplicate_artifact(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(artifacts) = self.kept_artifacts() else {
            return;
        };
        let Some(listed) = self.listed_artifact(id) else {
            return;
        };
        let title = copy::copied(&listed.artifact.title);
        let id = id.to_owned();
        let copied = async move { artifacts.duplicate(&id, &title).await.map(|_| ()) };
        self.keep_artifact(copied, cx);
    }

    /// Put one in the trash, or take it out again.
    pub fn trash_artifact(&mut self, id: &str, trashed: bool, cx: &mut Context<Self>) {
        let Some(artifacts) = self.kept_artifacts() else {
            return;
        };
        if self.open_artifact_id() == Some(id) {
            self.close_artifact(cx);
        }
        let all = &mut self.artifacts.all;
        if let Some(listed) = all.iter_mut().find(|listed| listed.artifact.id == id) {
            listed.artifact.trashed = trashed;
        }
        let id = id.to_owned();
        self.keep_artifact(async move { artifacts.trash(&id, trashed).await }, cx);
    }

    /// Delete one that is in the trash, with every version of it.
    pub fn delete_artifact(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(artifacts) = self.kept_artifacts() else {
            return;
        };
        if self.open_artifact_id() == Some(id) {
            self.close_artifact(cx);
        }
        if let Some(shelf) = self.shelf().cloned() {
            shelf.update(cx, |shelf, cx| shelf.drop_deleted(id, cx));
        }
        self.artifacts.all.retain(|l| l.artifact.id != id);
        let id = id.to_owned();
        self.keep_artifact(async move { artifacts.delete(&id).await }, cx);
    }

    /// Begin a chat that makes one.
    pub fn new_artifact(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.new_chat(window, cx);
        // What the person typed there stays.
        if self.draft(cx).trim().is_empty() {
            self.set_draft(copy::NEW_DRAFT, window, cx);
        }
    }

    /// Open the chat one was made in: an archived one is in the archive.
    pub fn open_chat_of_artifact(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(chat) = self.chat_of_artifact(id).cloned() {
            self.close_artifact(cx);
            self.go_to(&Place::Chat(chat), window, cx);
        }
    }

    /// Ask for one's new title.
    pub fn ask_rename_artifact(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(listed) = self.listed_artifact(id) else {
            return;
        };
        let (id, title) = (id.to_owned(), listed.artifact.title.clone());
        let name = cx.new(|cx| InputState::new(window, cx).default_value(title));
        let first = name.clone();
        let shell = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, cx| {
            let text = as_kept(&name.read(cx).value());
            let error = match text.is_empty() {
                true => Some(copy::NAME_NEEDED),
                false => {
                    over(&text, conversation_host::kept::TITLE_LIMIT).then_some(copy::TOO_LONG)
                }
            };
            let field = LabelledField::new("artifact-name", copy::NAME)
                .input(Input::new(&name).id("artifact-name-field"))
                .error(error.map(SharedString::from))
                .required(true);
            let (shell, id, name) = (shell.clone(), id.clone(), name.clone());
            dialog
                .width(metrics::confirm_width())
                .title(copy::RENAME_TITLE)
                .child(field)
                .footer(footer(copy::SAVE))
                .on_ok(move |_, _, cx| {
                    let title = as_kept(&name.read(cx).value());
                    if title.is_empty() || over(&title, conversation_host::kept::TITLE_LIMIT) {
                        return false;
                    }
                    let _ = shell.update(cx, |shell, cx| shell.rename_artifact(&id, &title, cx));
                    true
                })
        });
        // The dialog takes the focus as it opens.
        window.defer(cx, move |window, cx| {
            first.update(cx, |field, cx| field.focus(window, cx))
        });
    }

    /// Ask before one is deleted for good.
    pub fn confirm_delete_artifact(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(listed) = self.listed_artifact(id) else {
            return;
        };
        let body: SharedString = copy::delete_body(&listed.artifact.title).into();
        let (shell, id) = (cx.entity().downgrade(), id.to_owned());
        window.open_alert_dialog(cx, move |alert, _, _| {
            let (shell, id) = (shell.clone(), id.clone());
            alert
                .width(metrics::confirm_width())
                .centered()
                .title(copy::DELETE_TITLE)
                .description(body.clone())
                .show_cancel(true)
                .cancel_text(crate::copy::CANCEL)
                .ok_text(copy::DELETE)
                .ok_variant(ButtonVariant::Danger)
                .close_button(true)
                .on_ok(move |_, window, cx| {
                    let _ = shell.update(cx, |shell, cx| {
                        shell.delete_artifact(&id, cx);
                        shell.focus_back(window, cx);
                    });
                    true
                })
        });
    }
}
