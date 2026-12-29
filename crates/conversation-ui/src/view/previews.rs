// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The view documents and places a conversation's turns wrote, each drawn
//! live in its frame where its turn shows it: a view document as its view,
//! places as a map. One frame per document lives as long as the view: a
//! new version replaces its source, so what the person typed in nodes still
//! there stays, and a map keeps its frame. At most
//! [`metrics::LIVE_PREVIEWS`] draw live; the others offer a button to draw
//! theirs.

use super::ConversationView;
use crate::ConversationCopy;
use crate::map::MapFrame;
use crate::metrics;
use crate::preview::PreviewFrame;
use conversation_model::ArtifactRef;
use conversation_model::schema::ArtifactId;
use std::collections::HashMap;
use std::rc::Rc;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::{ActiveTheme as _, h_flex};
use ui::prelude::*;
use ui::{AnyElement, App, ElementId, Entity, Task, TestSupportExt as _, WeakEntity, Window, div};

/// A document's frame: a view document's, or a map of places.
#[derive(Clone)]
enum Drawn {
    View(Entity<PreviewFrame>),
    Map(Entity<MapFrame>),
}

impl Drawn {
    /// A frame for the kind of `artifact`.
    fn new(artifact: &ArtifactRef, source: &str, copy: Rc<ConversationCopy>, cx: &mut App) -> Self {
        let (title, version) = (artifact.title.clone(), artifact.version);
        if artifact.is_places() {
            Self::Map(cx.new(|cx| MapFrame::new(title, version, source, copy, cx)))
        } else {
            Self::View(cx.new(|cx| PreviewFrame::new(title, version, source, copy, cx)))
        }
    }

    fn version(&self, cx: &App) -> u32 {
        match self {
            Self::View(frame) => frame.read(cx).version(),
            Self::Map(frame) => frame.read(cx).version(),
        }
    }

    fn set_source(&self, artifact: &ArtifactRef, source: &str, cx: &mut App) {
        let (title, version) = (artifact.title.clone(), artifact.version);
        match self {
            Self::View(frame) => {
                frame.update(cx, |frame, cx| frame.set_source(title, version, source, cx))
            }
            Self::Map(frame) => {
                frame.update(cx, |frame, cx| frame.set_source(title, version, source, cx))
            }
        }
    }

    fn element(&self) -> AnyElement {
        match self {
            Self::View(frame) => frame.clone().into_any_element(),
            Self::Map(frame) => frame.clone().into_any_element(),
        }
    }
}

/// One document's frame and where its reading stands.
#[derive(Default)]
struct Slot {
    frame: Option<Drawn>,
    /// The version being read, and the read.
    reading: Option<(u32, Task<()>)>,
    /// The version that could not be read.
    failed: Option<u32>,
    /// When the person last asked to draw it, to keep it among the live.
    asked: u64,
}

/// Every document's slot, by artifact.
#[derive(Default)]
pub(super) struct Previews {
    slots: HashMap<ArtifactId, Slot>,
    asks: u64,
    /// Where each document showed, and whether live, when last drawn.
    placed: Vec<(ArtifactId, usize, bool)>,
}

/// The element id of the place a document's preview shows in the thread.
pub fn preview_id(artifact: &ArtifactId) -> ElementId {
    ElementId::Name(format!("preview-{}", artifact.as_str()).into())
}

/// The element id of the button that draws a document's preview.
pub fn show_preview_id(artifact: &ArtifactId) -> ElementId {
    ElementId::Name(format!("show-preview-{}", artifact.as_str()).into())
}

impl ConversationView {
    /// The frame drawing a view document, once its body has been read.
    pub fn preview(&self, artifact: &ArtifactId) -> Option<Entity<PreviewFrame>> {
        match self.previews.slots.get(artifact)?.frame.as_ref()? {
            Drawn::View(frame) => Some(frame.clone()),
            Drawn::Map(_) => None,
        }
    }

    /// The map drawing places, once their document has been read.
    pub fn map_preview(&self, artifact: &ArtifactId) -> Option<Entity<MapFrame>> {
        match self.previews.slots.get(artifact)?.frame.as_ref()? {
            Drawn::Map(frame) => Some(frame.clone()),
            Drawn::View(_) => None,
        }
    }

    /// Draw a document's preview live, putting away the one least recently
    /// asked for if too many are.
    pub fn show_preview(&mut self, artifact: &ArtifactId, cx: &mut Context<Self>) {
        self.previews.asks += 1;
        let asks = self.previews.asks;
        let slot = self.previews.slots.entry(artifact.clone()).or_default();
        slot.asked = asks;
        // Asking again tries a read that failed again.
        slot.failed = None;
        self.rows_changed_from(0, cx);
    }

    /// The documents to draw live: those last asked for, then the newest.
    fn live_previews(&self) -> Vec<ArtifactId> {
        let thread = self.thread.borrow();
        let mut order: Vec<ArtifactId> = Vec::new();
        for turn in thread.turns() {
            for artifact in turn.artifacts.iter().filter(|a| a.is_drawn()) {
                order.retain(|id| id != &artifact.id);
                order.push(artifact.id.clone());
            }
        }
        let asked = |id: &ArtifactId| self.previews.slots.get(id).map_or(0, |s| s.asked);
        let mut ranked: Vec<(usize, ArtifactId)> = order.into_iter().enumerate().collect();
        ranked.sort_by_key(|(newest, id)| std::cmp::Reverse((asked(id), *newest)));
        ranked.truncate(metrics::LIVE_PREVIEWS);
        ranked.into_iter().map(|(_, id)| id).collect()
    }

    /// Whether a document moved to another turn, or was drawn or put away,
    /// since this was last asked: rows above the last changed then too.
    pub(super) fn previews_moved(&mut self) -> bool {
        let placed: Vec<(ArtifactId, usize, bool)> = {
            let thread = self.thread.borrow();
            let mut placed: Vec<(ArtifactId, usize, bool)> = Vec::new();
            for (index, turn) in thread.turns().iter().enumerate() {
                for artifact in turn.artifacts.iter().filter(|a| a.is_drawn()) {
                    placed.retain(|(id, _, _)| id != &artifact.id);
                    placed.push((artifact.id.clone(), index, false));
                }
            }
            for (id, _, live) in placed.iter_mut() {
                *live = self
                    .previews
                    .slots
                    .get(id)
                    .is_some_and(|s| s.frame.is_some());
            }
            placed
        };
        let moved = placed != self.previews.placed;
        self.previews.placed = placed;
        moved
    }

    /// Read the newest version of every live document whose frame shows an
    /// older one. A frame that is no longer live is dropped.
    pub(super) fn sync_previews(&mut self, cx: &mut Context<Self>) {
        let live = self.live_previews();
        let session = self.thread.borrow().session().cloned();
        let newest: HashMap<ArtifactId, ArtifactRef> = {
            let thread = self.thread.borrow();
            thread
                .turns()
                .iter()
                .flat_map(|turn| turn.artifacts.iter())
                .filter(|a| a.is_drawn())
                .map(|a| (a.id.clone(), a.clone()))
                .collect()
        };
        for (id, slot) in self.previews.slots.iter_mut() {
            if !live.contains(id) {
                slot.frame = None;
                slot.reading = None;
            }
        }
        let Some(session) = session else {
            return;
        };
        for id in live {
            let Some(artifact) = newest.get(&id).cloned() else {
                continue;
            };
            let slot = self.previews.slots.entry(id.clone()).or_default();
            let shown = slot.frame.as_ref().map(|f| f.version(cx));
            let reading = slot.reading.as_ref().map(|(v, _)| *v);
            if shown >= Some(artifact.version)
                || reading >= Some(artifact.version)
                || slot.failed >= Some(artifact.version)
            {
                continue;
            }
            let (read, version) = (
                self.host.artifact(&session, &id, artifact.version),
                artifact.version,
            );
            let task = cx.spawn(async move |this, cx| {
                let body = read.await;
                let _ = this.update(cx, |this, cx| this.preview_read(artifact, body, cx));
            });
            slot.reading = Some((version, task));
        }
    }

    fn preview_read(
        &mut self,
        artifact: ArtifactRef,
        body: Result<Vec<u8>, conversation_host::HostError>,
        cx: &mut Context<Self>,
    ) {
        let copy = self.copy.clone();
        let Some(slot) = self.previews.slots.get_mut(&artifact.id) else {
            return;
        };
        if slot.reading.as_ref().map(|(v, _)| *v) != Some(artifact.version) {
            return;
        }
        slot.reading = None;
        match body {
            Ok(body) => {
                let source = String::from_utf8_lossy(&body).into_owned();
                match &slot.frame {
                    Some(frame) if matches!(frame, Drawn::Map(_)) == artifact.is_places() => {
                        frame.set_source(&artifact, &source, cx)
                    }
                    _ => slot.frame = Some(Drawn::new(&artifact, &source, copy, cx)),
                }
            }
            Err(_) => slot.failed = Some(artifact.version),
        }
        // A newer version may have come while this one was read: the rows'
        // change reads it.
        self.rows_changed_from(0, cx);
    }

    /// What shows for the documents of the turn at `index`, each where it
    /// was written: drawn live in its frame, or a line with its title and
    /// a button to draw it. A document a later turn wrote again shows there.
    pub(super) fn preview_rows(
        &self,
        index: usize,
        view: &WeakEntity<Self>,
        cx: &App,
    ) -> Vec<AnyElement> {
        let thread = self.thread.borrow();
        let turns = thread.turns();
        let Some(turn) = turns.get(index) else {
            return Vec::new();
        };
        let later = |id: &ArtifactId| {
            turns[index + 1..]
                .iter()
                .any(|t| t.artifacts.iter().any(|a| &a.id == id))
        };
        turn.artifacts
            .iter()
            .filter(|a| a.is_drawn() && !later(&a.id))
            .map(|artifact| {
                let slot = self.previews.slots.get(&artifact.id);
                let frame = slot.and_then(|slot| slot.frame.clone());
                let newest = newest_version(turns, &artifact.id);
                let failed =
                    slot.is_some_and(|slot| slot.failed == Some(newest)) && frame.is_none();
                let place = div().id(preview_id(&artifact.id)).test_support().w_full();
                match frame {
                    Some(frame) => place.child(frame.element()).into_any_element(),
                    None => place
                        .child(placeholder(artifact, failed, view, &self.copy, cx))
                        .into_any_element(),
                }
            })
            .collect()
    }
}

/// A document not drawn live: its title, and a button to draw it, after
/// why it could not be read when that failed.
fn placeholder(
    artifact: &ArtifactRef,
    failed: bool,
    view: &WeakEntity<ConversationView>,
    copy: &crate::ConversationCopy,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let (view, id) = (view.clone(), artifact.id.clone());
    let row =
        h_flex()
            .w_full()
            .gap_2()
            .px_4()
            .py_2()
            .border_1()
            .border_color(theme.border)
            .rounded(theme.radius)
            .child(div().text_sm().text_color(theme.muted_foreground).child(
                if artifact.is_places() {
                    copy.map.clone()
                } else {
                    copy.preview.clone()
                },
            ))
            .child(
                div()
                    .flex_1()
                    .text_sm()
                    .font_weight(ui::FontWeight::SEMIBOLD)
                    .child(artifact.title.clone()),
            );
    let muted = theme.muted_foreground;
    // A read that failed says so; the button tries it again.
    row.when(failed, |row| {
        row.child(
            div()
                .text_sm()
                .text_color(muted)
                .child(copy.preview_failed.clone()),
        )
    })
    .child(
        Button::new(show_preview_id(&artifact.id))
            .ghost()
            .label(copy.show_preview.clone())
            .on_click(move |_, _: &mut Window, cx: &mut App| {
                let _ = view.update(cx, |view, cx| view.show_preview(&id, cx));
            }),
    )
}

/// The newest version of a document any turn holds.
fn newest_version(turns: &[conversation_model::Turn], id: &ArtifactId) -> u32 {
    turns
        .iter()
        .flat_map(|turn| turn.artifacts.iter())
        .filter(|a| &a.id == id)
        .map(|a| a.version)
        .max()
        .unwrap_or(0)
}
