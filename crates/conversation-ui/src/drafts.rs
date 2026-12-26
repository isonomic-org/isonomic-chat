// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What is being written in a composer, kept by the app while it is
//! written, and put back when the composer is there again.

use crate::{Attachments, metrics};
use conversation_host::unsent::without_texts;
use conversation_host::{HostFuture, UnsentStore};
use conversation_model::Prompt;
use std::rc::Rc;
use ui::extra::prompt_composer::{PromptComposer, PromptComposerEvent};
use ui::prelude::*;
use ui::{AnyWindowHandle, App, Entity, Subscription, Task, Window};

/// Keeps the draft of one composer.
pub struct DraftKeeper {
    store: Rc<dyn UnsentStore>,
    /// Where it is kept; none for a conversation that has no name yet.
    place: Option<String>,
    composer: Entity<PromptComposer>,
    files: Option<Entity<Attachments>>,
    window: AnyWindowHandle,
    /// Whether what was kept before is back. Until then nothing is written
    /// over it.
    loaded: bool,
    /// What the store holds.
    saved: Prompt,
    /// Whether it surely does.
    sure: bool,
    /// How often a draft was kept ahead of what is on the composer.
    ahead: u32,
    /// Loads or saves, while there is something to.
    work: Option<Task<()>>,
    /// Failures in a row.
    faults: u32,
    _events: Subscription,
    _files: Option<Subscription>,
}

/// What to do next.
enum Step {
    Load(String),
    Save(String, Prompt),
}

impl DraftKeeper {
    /// Keep what `composer` holds in `store`, once [`Self::set_place`] says
    /// where.
    pub fn new(
        store: Rc<dyn UnsentStore>,
        composer: Entity<PromptComposer>,
        files: Option<Entity<Attachments>>,
        window: &Window,
        cx: &mut App,
    ) -> Entity<Self> {
        cx.new(|cx| {
            let events = cx.subscribe(&composer, |this: &mut Self, _, event, cx| {
                use PromptComposerEvent as E;
                match event {
                    E::Submit { .. } => this.sent(cx),
                    E::Changed(_) | E::Queue { .. } => this.touch(cx),
                    _ => {}
                }
            });
            cx.on_release(Self::save_last).detach();
            let mut keeper = Self {
                store,
                place: None,
                composer,
                files: None,
                window: window.window_handle(),
                loaded: false,
                saved: Prompt::default(),
                sure: true,
                ahead: 0,
                work: None,
                faults: 0,
                _events: events,
                _files: None,
            };
            keeper.set_files(files, cx);
            keeper
        })
    }

    /// The files on the composer are part of the draft.
    pub fn set_files(&mut self, files: Option<Entity<Attachments>>, cx: &mut Context<Self>) {
        self._files = files.as_ref().map(|files| {
            files.update(cx, |files, _| files.set_drafted(true));
            cx.observe(files, |this, _, cx| this.touch(cx))
        });
        self.files = files;
    }

    /// Keep the draft at `place`, after putting back what is kept there.
    pub fn set_place(&mut self, place: &str, cx: &mut Context<Self>) {
        if self.place.is_none() {
            self.place = Some(place.to_owned());
            self.run(cx);
        }
    }

    /// Keep nothing from here on: the place is going away, and its files.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        self.place = None;
        self.work = None;
        if let Some(files) = &self.files {
            files.update(cx, |files, _| files.set_drafted(false));
        }
    }

    /// What is on the composer may have changed.
    pub fn touch(&mut self, cx: &mut Context<Self>) {
        if self.step(cx).is_some() {
            self.run(cx);
        }
    }

    /// A message went from the composer: what is left there is kept at
    /// once, not a moment later, so that its words are never both sent and
    /// still a draft when the app is stopped right after.
    fn sent(&mut self, cx: &mut Context<Self>) {
        if let (true, Some(Step::Save(place, now))) = (self.loaded, self.step(cx)) {
            self.sure = false;
            self.ahead += 1;
            let ahead = self.ahead;
            let kept = self.store.keep_draft(&place, &now);
            cx.spawn(async move |this, cx| {
                if kept.await.is_ok() {
                    let _ = this.update(cx, |this, _| {
                        (this.saved, this.sure) = (now, this.ahead == ahead);
                    });
                }
            })
            .detach();
        }
        self.touch(cx);
    }

    /// Keep what is on the composer now, with `more` after it, ahead of its
    /// being put there.
    pub(crate) fn keep_with(&mut self, more: &Prompt, cx: &App) -> Option<HostFuture<()>> {
        let place = self.place.as_ref().filter(|_| self.loaded)?;
        let now = self.now(cx).and(more.clone());
        self.sure = false;
        self.ahead += 1;
        Some(self.store.keep_draft(place, &now))
    }

    fn now(&self, cx: &App) -> Prompt {
        Prompt {
            text: self.composer.read(cx).text(cx).to_string(),
            files: match &self.files {
                Some(files) => files.read(cx).kept(),
                None => Vec::new(),
            },
        }
    }

    fn step(&self, cx: &App) -> Option<Step> {
        let place = self.place.clone()?;
        if !self.loaded {
            return Some(Step::Load(place));
        }
        let now = self.now(cx);
        let same = now == self.saved || (now.is_empty() && self.saved.is_empty());
        (!same || !self.sure).then_some(Step::Save(place, now))
    }

    /// Load, then save a moment after each change, one at a time.
    fn run(&mut self, cx: &mut Context<Self>) {
        if self.work.is_some() {
            return;
        }
        let mut first = !self.loaded;
        self.work = Some(cx.spawn(async move |this, cx| {
            loop {
                let Ok(faults) = this.update(cx, |this, _| this.faults) else {
                    return;
                };
                if !std::mem::take(&mut first) {
                    let wait = metrics::draft_wait().max(metrics::reconnect_wait(faults));
                    cx.background_executor().timer(wait).await;
                }
                let Ok((store, step, ahead)) = this.update(cx, |this, cx| {
                    let step = this.step(cx);
                    if step.is_none() {
                        this.work = None;
                    }
                    (this.store.clone(), step, this.ahead)
                }) else {
                    return;
                };
                let failed = match step {
                    None => return,
                    Some(Step::Load(place)) => match store.draft(&place).await {
                        Ok(draft) => {
                            let Ok(window) = this.update(cx, |this, _| this.window) else {
                                return;
                            };
                            let back = cx.update_window(window, |_, window, cx| {
                                this.update(cx, |this, cx| {
                                    this.put_back(draft.unwrap_or_default(), window, cx)
                                })
                            });
                            if back.is_err() {
                                return;
                            }
                            None
                        }
                        Err(error) => Some(error),
                    },
                    Some(Step::Save(place, now)) => match store.keep_draft(&place, &now).await {
                        Ok(()) => {
                            let _ = this.update(cx, |this, _| {
                                // One kept ahead meanwhile may stand now.
                                (this.saved, this.sure) = (now, this.ahead == ahead);
                            });
                            None
                        }
                        Err(error) => Some(error),
                    },
                };
                let ended = this.update(cx, |this, _| {
                    this.faults = failed.as_ref().map_or(0, |_| this.faults + 1);
                    // The next change tries again.
                    let ended = this.faults > metrics::FAULTS_IN_A_ROW;
                    if ended {
                        (this.faults, this.work) = (0, None);
                    }
                    ended
                });
                if let Some(error) = failed {
                    log::warn!(target: "conversation_ui::drafts", code = error.code; "a draft was not kept or read");
                }
                if ended.unwrap_or(true) {
                    return;
                }
            }
        }));
    }

    /// Put the draft back, before anything written since.
    fn put_back(&mut self, draft: Prompt, window: &mut Window, cx: &mut Context<Self>) {
        self.loaded = true;
        self.saved = without_texts(&draft);
        let Prompt { text, files } = draft;
        if let Some(on) = self.files.clone().filter(|_| !files.is_empty()) {
            on.update(cx, |on, cx| on.restore(files, cx));
        }
        if !text.is_empty() {
            self.composer.update(cx, |composer, cx| {
                let typed = Prompt::from(composer.text(cx).to_string());
                composer.set_text(Prompt::from(text).and(typed).text, window, cx);
            });
        }
    }

    /// The composer goes: keep the last of it, which is not kept yet.
    fn save_last(&mut self, cx: &mut App) {
        if let (true, Some(Step::Save(place, now))) = (self.loaded, self.step(cx)) {
            // One kept ahead has more than the composer: better twice than
            // not at all.
            if now == self.saved {
                return;
            }
            let kept = self.store.keep_draft(&place, &now);
            cx.spawn(async move |_| drop(kept.await)).detach();
        }
    }
}
