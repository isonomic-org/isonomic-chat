// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The artifacts a conversation made, on screen: a card where the turn
//! made or changed one, and a panel the person opens beside the
//! conversation, with every version.
//!
//! An [`ArtifactShelf`] is one for the app. Its [rows](ArtifactShelf::rows)
//! go to each view's tool registry; what the panel asks of the app, to
//! close or to save a file, comes as a [`ShelfEvent`].

mod copy;
mod editing;
mod held;
mod panel;
mod table;

pub use copy::ShelfCopy;
pub use editing::EditState;
pub use panel::file_name;
pub use table::read_csv;

use conversation_host::HostError;
use conversation_host::kept::{
    ArtifactKind, Artifacts, CHANGE_ARTIFACT, KeptArtifact, KeptVersion, MAKE_ARTIFACT, Made,
    READ_ARTIFACT,
};
use conversation_model::ToolUse;
use futures::StreamExt as _;
use std::collections::HashMap;
use std::rc::Rc;
use ui::component::attachment::{
    Attachment, AttachmentContent, AttachmentDescription, AttachmentMedia, AttachmentTitle,
};
use ui::prelude::*;
use ui::{AnyElement, App, Entity, EventEmitter, FocusHandle, SharedString, Task};

use crate::{ConversationCopy, SurfaceContext, ToolBinding, ToolRegistry, ToolRow, ToolSurface};

/// What the panel asks of the app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShelfEvent {
    /// The person closed the panel.
    Close,
    /// The person wants a file of a version, with a name to offer.
    Save {
        /// The name to offer.
        file_name: SharedString,
        /// Its text.
        text: SharedString,
    },
}

/// One artifact as the panel shows it.
#[derive(Default)]
struct Opened {
    /// It and its versions, once read.
    read: Option<(KeptArtifact, Vec<KeptVersion>)>,
    /// The texts read, by version.
    bodies: HashMap<u32, Text>,
    /// How the person sorted its table.
    sort: Option<(usize, bool)>,
    /// The newest version a call told of that was asked for.
    wanted: u32,
    /// An older version is being brought back.
    restoring: bool,
    /// The version the person went to; the newest when none.
    picked: Option<u32>,
    failed: bool,
    gone: bool,
    reading: Option<Task<()>>,
    /// The person writes in it.
    editing: Option<editing::Editing>,
}

/// The text of a version, and the table it is, if it is one.
#[derive(Clone)]
struct Text {
    text: SharedString,
    sheet: Option<Rc<table::Sheet>>,
}

impl Text {
    fn new(kind: ArtifactKind, text: String) -> Self {
        let sheet = (kind == ArtifactKind::Table).then(|| table::Sheet::read(&text));
        Self {
            sheet: sheet.flatten().map(Rc::new),
            text: text.into(),
        }
    }
}

impl Opened {
    fn shown(&self) -> Option<u32> {
        let (artifact, _) = self.read.as_ref()?;
        Some(self.picked.unwrap_or(artifact.latest))
    }
}

/// The artifacts opened in an app's window.
pub struct ArtifactShelf {
    artifacts: Artifacts,
    copy: Rc<ShelfCopy>,
    opened: HashMap<String, Opened>,
    /// Of the button that opens the editor, and the one that leaves it.
    button: FocusHandle,
    _changes: Task<()>,
}

impl EventEmitter<ShelfEvent> for ArtifactShelf {}

impl ArtifactShelf {
    /// A shelf for these artifacts.
    pub fn new(artifacts: Artifacts, copy: ShelfCopy, cx: &mut Context<Self>) -> Self {
        let mut changes = artifacts.changes();
        let _changes = cx.spawn(async move |this, cx| {
            while let Some(id) = changes.next().await {
                let told = this.update(cx, |this, cx| {
                    if this.opened.contains_key(&id) {
                        this.read(&id, cx);
                    }
                });
                if told.is_err() {
                    return;
                }
            }
        });
        Self {
            artifacts,
            copy: Rc::new(copy),
            opened: HashMap::new(),
            button: cx.focus_handle(),
            _changes,
        }
    }

    /// `rows` and the rows of the artifact tools, for a view's
    /// [`set_tool_rows`](crate::ConversationView::set_tool_rows).
    pub fn rows(shelf: &Entity<Self>, rows: ToolRegistry, cx: &App) -> ToolRegistry {
        let copy = shelf.read(cx).copy.clone();
        [MAKE_ARTIFACT, CHANGE_ARTIFACT, READ_ARTIFACT]
            .into_iter()
            .fold(rows, |rows, name| {
                rows.with(Row {
                    name,
                    shelf: shelf.clone(),
                    copy: copy.clone(),
                })
            })
    }

    /// The panel of an artifact, for a place beside a list of them: the
    /// same one a call opens.
    pub fn panel(shelf: &Entity<Self>, artifact: &KeptArtifact) -> AnyElement {
        panel::Panel {
            id: SharedString::from(format!("artifact-{}", artifact.id)).into(),
            made: Made {
                id: artifact.id.clone(),
                version: artifact.latest,
                title: artifact.title.clone(),
                kind: artifact.kind,
            },
            shelf: shelf.clone(),
        }
        .into_any_element()
    }

    /// Let go of one that is deleted, with what is being written in it.
    pub fn drop_deleted(&mut self, id: &str, cx: &mut Context<Self>) {
        self.opened.remove(id);
        cx.notify();
    }

    /// Take one out of the trash.
    fn untrash(&mut self, id: &str, cx: &mut Context<Self>) {
        let (artifacts, id) = (self.artifacts.clone(), id.to_owned());
        cx.spawn(async move |this, cx| {
            // When it is out, the change it tells of reads it again.
            let Err(error) = artifacts.trash(&id, false).await else {
                return;
            };
            log::warn!(
                target: "conversation_ui::shelf",
                code = error.code.as_str();
                "an artifact could not be taken out of the trash"
            );
            let _ = this.update(cx, |this, cx| {
                if let Some(opened) = this.opened.get_mut(&id) {
                    opened.failed = true;
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The version of an artifact the panel shows, and its text once read.
    pub fn shown(&self, id: &str) -> Option<(u32, Option<SharedString>)> {
        let opened = self.opened.get(id)?;
        let version = opened.shown()?;
        let body = opened.bodies.get(&version).map(|body| body.text.clone());
        Some((version, body))
    }

    /// How the person sorted an artifact's table: the column, and whether
    /// it goes up.
    pub fn sorted(&self, id: &str) -> Option<(usize, bool)> {
        self.opened.get(id)?.sort
    }

    /// Go to a version, or to the newest.
    pub fn pick(&mut self, id: &str, version: Option<u32>, cx: &mut Context<Self>) {
        let Some(opened) = self.opened.get_mut(id) else {
            return;
        };
        let latest = opened.read.as_ref().map(|(artifact, _)| artifact.latest);
        opened.picked = version.filter(|version| Some(*version) != latest);
        let shown = opened.shown();
        if shown.is_some_and(|shown| !opened.bodies.contains_key(&shown)) {
            self.read(id, cx);
        }
        cx.notify();
    }

    /// Read each again when it is next shown: another window may have
    /// changed it. For when the person opens or closes a panel.
    pub fn forget(&mut self, cx: &mut Context<Self>) {
        self.keep_all(cx);
        cx.notify();
    }

    /// Read one that is open again: it may be gone.
    pub fn read_again(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.opened.contains_key(id) {
            self.read(id, cx);
        }
    }

    /// Sort a table by a column; the same one again turns it round.
    fn sort(&mut self, id: &str, column: usize, cx: &mut Context<Self>) {
        if let Some(opened) = self.opened.get_mut(id) {
            opened.sort = Some(crate::widgets::next_sort(opened.sort, column));
            cx.notify();
        }
    }

    /// Make a version the newest again.
    pub fn restore(&mut self, id: &str, version: u32, cx: &mut Context<Self>) {
        let opened = self.opened.entry(id.to_owned()).or_default();
        // A second click while the first is on its way.
        if std::mem::replace(&mut opened.restoring, true) {
            return;
        }
        let note = ShelfCopy::numbered(&self.copy.restored, version);
        let (artifacts, id) = (self.artifacts.clone(), id.to_owned());
        cx.spawn(async move |this, cx| {
            let restored = artifacts.restore(&id, version, &note).await;
            let _ = this.update(cx, |this, cx| {
                let Some(opened) = this.opened.get_mut(&id) else {
                    return;
                };
                opened.restoring = false;
                match restored {
                    // The change it tells of reads it again.
                    Ok(_) => opened.picked = None,
                    Err(error) => {
                        log::warn!(
                            target: "conversation_ui::shelf",
                            code = error.code.as_str();
                            "a version could not be restored"
                        );
                        opened.failed = true;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Read an artifact again, with the version it shows.
    fn read(&mut self, id: &str, cx: &mut Context<Self>) {
        let (artifacts, key) = (self.artifacts.clone(), id.to_owned());
        let opened = self.opened.entry(key.clone()).or_default();
        opened.failed = false;
        let picked = opened.picked;
        // A reading still on its way gives way to this one.
        opened.reading = Some(cx.spawn(async move |this, cx| {
            let answer = read(&artifacts, &key, picked).await;
            let _ = this.update(cx, |this, cx| {
                let Some(opened) = this.opened.get_mut(&key) else {
                    return;
                };
                opened.reading = None;
                match answer {
                    Ok(Some((artifact, versions, body))) => {
                        // The newest version's text may be another now.
                        let latest = artifact.latest;
                        opened.bodies.retain(|version, _| *version < latest);
                        let shown = picked.unwrap_or(latest);
                        opened.bodies.insert(shown, Text::new(artifact.kind, body));
                        if let Some(editing) = &mut opened.editing {
                            editing.heard_of(&artifact, cx);
                        }
                        opened.read = Some((artifact, versions));
                        opened.gone = false;
                    }
                    Ok(None) => {
                        opened.gone = true;
                        // Only words that are nowhere else stay.
                        opened.editing.take_if(|editing| !editing.unkept(cx));
                    }
                    Err(error) => {
                        log::warn!(
                            target: "conversation_ui::shelf",
                            code = error.code.as_str();
                            "an artifact could not be read"
                        );
                        opened.failed = true;
                    }
                }
                // They went to another version while this one was read.
                let shown = opened.shown();
                let bare = shown.is_some_and(|shown| !opened.bodies.contains_key(&shown));
                if bare && !opened.failed && !opened.gone {
                    this.read(&key, cx);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Read what a call made if the shelf does not have it yet.
    fn want(&mut self, made: &Made, cx: &mut Context<Self>) {
        let opened = self.opened.entry(made.id.clone()).or_default();
        // Once a version: a store may never have it.
        if opened.wanted < made.version {
            opened.wanted = made.version;
            self.read(&made.id, cx);
        }
    }
}

type Reading = Option<(KeptArtifact, Vec<KeptVersion>, String)>;

async fn read(artifacts: &Artifacts, id: &str, picked: Option<u32>) -> Result<Reading, HostError> {
    let Some(artifact) = artifacts.get(id).await? else {
        return Ok(None);
    };
    let versions = artifacts.versions(id).await?;
    let version = picked.unwrap_or(artifact.latest);
    let body = artifacts.body(id, version).await?;
    Ok(Some((artifact, versions, body)))
}

fn file_words(one: &str, other: &str) -> SharedString {
    format!("{one} \u{b7} {other}").into()
}

/// One of the tools' rows, with the card and the panel.
struct Row {
    name: &'static str,
    shelf: Entity<ArtifactShelf>,
    copy: Rc<ShelfCopy>,
}

impl ToolBinding for Row {
    fn name(&self) -> &'static str {
        self.name
    }
    fn headed(&self, surface: ToolSurface) -> bool {
        // The artifact's panel has its name, versions and close.
        surface == ToolSurface::Detail
    }

    fn row(&self, call: &ToolUse, _: &ConversationCopy) -> ToolRow {
        let title = Made::read(call).map(|made| made.title);
        let title = title.or_else(|| call.input_text_field("title").map(str::to_owned));
        ToolRow {
            label: match self.name {
                MAKE_ARTIFACT => self.copy.make.clone(),
                CHANGE_ARTIFACT => self.copy.change.clone(),
                _ => self.copy.read.clone(),
            },
            target: title.map(SharedString::from),
            open_on_error: false,
        }
    }

    fn offers(&self, surface: ToolSurface, call: &ToolUse) -> bool {
        surface != ToolSurface::Output && Made::read(call).is_some()
    }

    fn surface(
        &self,
        surface: ToolSurface,
        call: &ToolUse,
        cx: &SurfaceContext,
        _: &App,
    ) -> Option<AnyElement> {
        let made = Made::read(call)?;
        match surface {
            ToolSurface::Output => None,
            ToolSurface::Result => {
                let kind = self.copy.kind(made.kind);
                let version = ShelfCopy::numbered(&self.copy.version, made.version);
                let words = file_words(&kind, &version);
                let file = panel::file_name(&made.title, made.kind, None);
                let card = Attachment::new()
                    .id(cx.id.clone())
                    .label(format!("{}, {words}", made.title))
                    .media(AttachmentMedia::file(&file))
                    .content(
                        AttachmentContent::new()
                            .title(AttachmentTitle::new(made.title))
                            .description(AttachmentDescription::new(words)),
                    );
                Some(card.into_any_element())
            }
            ToolSurface::Detail => Some(
                panel::Panel {
                    id: cx.id.clone(),
                    made,
                    shelf: self.shelf.clone(),
                }
                .into_any_element(),
            ),
        }
    }
}
