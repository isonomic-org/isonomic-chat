// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writing in an artifact by hand: a document in the block editor, any
//! other text in the code editor. What is written is kept as it is
//! written, as a version of the person's. When someone else wrote
//! meanwhile, both are shown and the person chooses.

mod draw;

pub(super) use draw::draw;

use super::{ArtifactShelf, Opened, held};
use crate::metrics;
use conversation_host::kept::{ArtifactKind, CHANGED, KeptArtifact, TOO_LONG};
use isonomic_editor::{Change, Editor as Pages, Options};
use ui::component::input::{EditorState, InputEvent};
use ui::prelude::*;
use ui::{App, Entity, FocusHandle, SharedString, Subscription, Task, Window};

/// Where the text is written.
enum Surface {
    Pages(Pages),
    Code(Entity<EditorState>),
}

impl Surface {
    fn text(&self, cx: &App) -> String {
        match self {
            Self::Pages(pages) => pages.markdown(cx),
            Self::Code(code) => code.read(cx).value().to_string(),
        }
    }
}

/// How what was written is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditState {
    /// All of it is kept.
    Kept,
    /// Some of it is on its way.
    Keeping,
    /// It could not be kept.
    Failed,
    /// Someone else wrote meanwhile: the person chooses.
    Changed,
}

/// Whether an editor begins again from the newest text.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Again {
    No,
    /// Someone else wrote and the person did not.
    Heard,
    /// The person chose the newest text over theirs.
    Chosen,
    /// The person dropped what could not be kept: from what was, which is
    /// written again, since the store may have what they dropped.
    Dropped,
}

/// An artifact being written in.
pub(super) struct Editing {
    surface: Surface,
    /// How many writes the artifact had with the text this began from.
    writes: u32,
    /// The version this writes, once it has one.
    mine: Option<u32>,
    /// The text as it was last kept.
    kept: String,
    /// The same as the store has it: the block editor may write a text it
    /// only read in another way.
    stored: String,
    /// Whether it surely is: not while one is on its way, or its answer
    /// never came.
    sure: bool,
    state: EditState,
    /// Why it could not be kept.
    why: Option<SharedString>,
    /// Whether to begin again from the newest text.
    again: Again,
    /// Close once all of it is kept.
    closing: bool,
    /// Do not wait for more to be written.
    hurry: bool,
    /// A write is on its way: letting go of it could write it unheard.
    writing: bool,
    work: Option<Task<()>>,
    focus: FocusHandle,
    _heard: Subscription,
}

impl Editing {
    /// Whether some of the text is not kept.
    pub(super) fn unkept(&self, cx: &App) -> bool {
        !self.sure || self.surface.text(cx) != self.kept
    }

    /// The artifact was read again: whether someone else wrote.
    pub(super) fn heard_of(&mut self, artifact: &KeptArtifact, cx: &App) {
        // One's own write is being answered.
        if self.writing || artifact.writes <= self.writes {
            return;
        }
        if self.unkept(cx) {
            self.changed();
        } else {
            self.again = Again::Heard;
        }
    }

    /// Whether there is another text to choose, `artifact`'s newest.
    pub(super) fn has_other(&self, artifact: &KeptArtifact) -> bool {
        self.state == EditState::Changed && artifact.writes > self.writes
    }

    /// Someone else wrote meanwhile: the person chooses.
    fn changed(&mut self) {
        (self.state, self.work, self.again) = (EditState::Changed, None, Again::No);
        (self.closing, self.hurry) = (false, false);
    }
}

impl ArtifactShelf {
    /// Set up the editor. Call once at startup, after `ui::init`.
    pub fn init(cx: &mut App) {
        isonomic_editor::init(cx);
    }

    /// Write in the newest version of an artifact that is read, or begin
    /// again from it.
    pub fn edit(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(opened) = self.opened.get(id) else {
            return;
        };
        let Some((artifact, _)) = &opened.read else {
            return;
        };
        let Some(text) = opened.bodies.get(&artifact.latest) else {
            return;
        };
        let (text, writes) = (text.text.to_string(), artifact.writes);
        self.begin(id, text, writes, window, cx);
    }

    /// Put `text` in a new editor.
    fn begin(
        &mut self,
        id: &str,
        text: String,
        writes: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(opened) = self.opened.get(id) else {
            return;
        };
        let Some((artifact, _)) = &opened.read else {
            return;
        };
        let kind = artifact.kind;
        // Nobody who is writing elsewhere is taken from there.
        let again = opened.editing.as_ref();
        let focus = again.is_none_or(|e| e.focus.contains_focused(window, cx));
        let (stored, language) = (text.clone(), language(artifact));
        let shelf = cx.entity().downgrade();
        let key = id.to_owned();
        let touched = move |cx: &mut App| {
            let _ = shelf.update(cx, |shelf, cx| shelf.keep(&key, false, cx));
        };
        let (surface, _heard) = match kind {
            ArtifactKind::Document if let Some(pages) = pages(&text, cx) => {
                let heard = pages.subscribe(cx, move |_, change, cx| {
                    if *change == Change::Edited {
                        touched(cx);
                    }
                });
                if focus {
                    pages.focus(window, cx);
                }
                (Surface::Pages(pages), heard)
            }
            _ => {
                let code = cx.new(|cx| {
                    let code = EditorState::new(window, cx).language(language);
                    code.default_value(text)
                });
                let heard = cx.subscribe(&code, move |_, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        let touched = touched.clone();
                        cx.defer(move |cx| touched(cx));
                    }
                });
                if focus {
                    code.update(cx, |code, cx| code.focus(window, cx));
                }
                (Surface::Code(code), heard)
            }
        };
        let editing = Editing {
            kept: surface.text(cx),
            stored,
            surface,
            writes,
            mine: None,
            sure: true,
            state: EditState::Kept,
            why: None,
            again: Again::No,
            closing: false,
            hurry: false,
            writing: false,
            work: None,
            focus: cx.focus_handle(),
            _heard,
        };
        if let Some(opened) = self.opened.get_mut(id) {
            (opened.editing, opened.picked) = (Some(editing), None);
        }
        cx.notify();
    }

    /// How the writing in an artifact is doing, while it is written in.
    pub fn editing(&self, id: &str) -> Option<EditState> {
        Some(self.opened.get(id)?.editing.as_ref()?.state)
    }

    /// Leave the editor, once what was written is kept.
    pub fn stop_editing(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(editing) = self.editing_mut(id) {
            editing.closing = true;
            self.keep(id, true, cx);
        }
    }

    /// Of two texts, the person chose theirs, or the other.
    pub fn choose(&mut self, id: &str, mine: bool, cx: &mut Context<Self>) {
        let opened = self.opened.get_mut(id);
        let Some(Opened {
            read: Some((artifact, _)),
            editing: Some(editing),
            ..
        }) = opened
        else {
            return;
        };
        // Not before the other one is there to be seen.
        if editing.state == EditState::Changed && !editing.has_other(artifact) {
            return;
        }
        editing.again = Again::No;
        if mine {
            (editing.writes, editing.mine) = (artifact.writes, None);
            // Also when all of it is in an older version.
            (editing.state, editing.sure) = (EditState::Kept, false);
            self.keep(id, true, cx);
        } else if editing.state == EditState::Changed {
            editing.again = Again::Chosen;
            cx.notify();
        } else {
            editing.again = Again::Dropped;
            cx.notify();
        }
    }

    fn editing_mut(&mut self, id: &str) -> Option<&mut Editing> {
        self.opened.get_mut(id)?.editing.as_mut()
    }

    /// Keep what was written: a moment after a change, or now.
    pub(super) fn keep(&mut self, id: &str, now: bool, cx: &mut Context<Self>) {
        let artifacts = self.artifacts.clone();
        let Some(editing) = self.editing_mut(id) else {
            return;
        };
        editing.hurry |= now;
        let waits = editing.work.is_some() && !now;
        if editing.state == EditState::Changed || editing.writing || waits {
            return;
        }
        editing.state = EditState::Keeping;
        let id = id.to_owned();
        editing.work = Some(cx.spawn(async move |this, cx| {
            loop {
                let hurry = this.update(cx, |this, _| this.editing_mut(&id).map(|e| e.hurry));
                if let Ok(Some(false)) = hurry {
                    cx.background_executor().timer(metrics::edit_wait()).await;
                }
                let next = this.update(cx, |this, cx| this.next_text(&id, cx));
                let Ok(Some((writes, mine, text, stored))) = next else {
                    return;
                };
                let answer = artifacts.save(&id, writes, mine, stored.clone()).await;
                let again = this.update(cx, |this, cx| {
                    let editing = this.editing_mut(&id)?;
                    editing.writing = false;
                    match answer {
                        Ok(artifact) => {
                            editing.writes = artifact.writes;
                            editing.mine = Some(artifact.latest);
                            (editing.kept, editing.sure) = (text, true);
                            (editing.stored, editing.why) = (stored, None);
                            return Some(());
                        }
                        Err(error) if error.code == CHANGED => {
                            editing.changed();
                            this.read(&id, cx);
                        }
                        Err(error) => {
                            log::warn!(
                                target: "conversation_ui::shelf",
                                code = error.code.as_str();
                                "an edit could not be kept"
                            );
                            editing.state = EditState::Failed;
                            let said = [TOO_LONG, conversation_host::kept::BAD_INPUT];
                            let said = said.contains(&error.code.as_str());
                            editing.why = said.then(|| error.message.into());
                            (editing.closing, editing.hurry) = (false, false);
                            editing.work = None;
                        }
                    }
                    cx.notify();
                    None
                });
                match again {
                    // What was written meanwhile, or the end.
                    Ok(Some(())) => {}
                    _ => return,
                }
                let more = this.update(cx, |this, cx| this.settle(&id, cx));
                if !more.unwrap_or(false) {
                    return;
                }
            }
        }));
        cx.notify();
    }

    /// The text to keep next, as the editor has it and as the store is to
    /// have it; none when all of it is kept.
    fn next_text(
        &mut self,
        id: &str,
        cx: &mut Context<Self>,
    ) -> Option<(u32, Option<u32>, String, String)> {
        if !self.settle(id, cx) {
            return None;
        }
        let editing = self.editing_mut(id)?;
        (editing.writing, editing.sure) = (true, false);
        let text = editing.surface.text(cx);
        let stored = match text == editing.kept {
            true => editing.stored.clone(),
            false => text.clone(),
        };
        Some((editing.writes, editing.mine, text, stored))
    }

    /// Whether there is more to keep. When not, the work has ended, and the
    /// editor closes if it was asked to.
    fn settle(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let Some(editing) = self.editing_mut(id) else {
            return false;
        };
        let more = editing.unkept(cx);
        editing.state = match more {
            true => EditState::Keeping,
            false => EditState::Kept,
        };
        if !more {
            (editing.work, editing.hurry) = (None, false);
            if editing.closing
                && let Some(opened) = self.opened.get_mut(id)
            {
                (opened.editing, opened.picked) = (None, None);
            }
            // Someone else may have written while this was on its way.
            self.read(id, cx);
        }
        cx.notify();
        more
    }

    /// Before what is open is forgotten: keep what is not kept yet. What
    /// could not be kept stays open.
    pub(super) fn keep_all(&mut self, cx: &mut Context<Self>) {
        let unkept = |opened: &Opened| opened.editing.as_ref().is_some_and(|e| e.unkept(cx));
        self.opened.retain(|_, opened| unkept(opened));
        let ids: Vec<String> = self.opened.keys().cloned().collect();
        for id in ids {
            self.stop_editing(&id, cx);
        }
    }

    /// Begin again from the newest text once it is there, if the editor has
    /// an older one.
    pub(super) fn catch_up(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(opened) = self.opened.get_mut(id) else {
            return;
        };
        let (Some((artifact, _)), Some(editing)) = (&opened.read, &mut opened.editing) else {
            return;
        };
        if editing.again == Again::No || editing.writing {
            return;
        }
        if editing.again == Again::Dropped {
            let (text, writes, mine) = (editing.stored.clone(), editing.writes, editing.mine);
            self.begin(id, text, writes, window, cx);
            if let Some(editing) = self.editing_mut(id) {
                (editing.mine, editing.sure) = (mine, false);
            }
            self.keep(id, true, cx);
            return;
        }
        if !opened.bodies.contains_key(&artifact.latest) {
            return;
        }
        // Their next words would land elsewhere in another text.
        let there = editing.focus.contains_focused(window, cx);
        if editing.again == Again::Heard && (there || editing.unkept(cx)) {
            editing.changed();
            cx.notify();
            return;
        }
        self.edit(id, window, cx);
    }
}

/// The block editor with a text, if it holds all of it.
fn pages(text: &str, cx: &mut App) -> Option<Pages> {
    if text.len() > held::LONGEST {
        return None;
    }
    let pages = Pages::from_markdown(text, Options::new(1), cx);
    held::holds(text, &pages.markdown(cx)).then_some(pages)
}

fn language(artifact: &KeptArtifact) -> SharedString {
    match artifact.kind {
        ArtifactKind::Document => "markdown".into(),
        ArtifactKind::Page => "html".into(),
        ArtifactKind::Code => artifact.language.clone().unwrap_or_default().into(),
        _ => SharedString::default(),
    }
}
