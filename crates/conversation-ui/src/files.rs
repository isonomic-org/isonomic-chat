// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The files that go with a message being written: picked, dropped or
//! pasted, read off the main thread, kept in the app's [`FileStore`], and
//! shown on the composer. A file that cannot go says why above the field.

use conversation_host::FileStore;
use conversation_host::files::{Cut, FileText, HOSTED_BUDGET, LOCAL_BUDGET, Refusal, fit};
use conversation_model::Prompt;
use conversation_model::schema::{Attachment, BlobId};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;
use ui::component::attachment::{self as kit, AttachmentStatus};
use ui::component::h_flex;
use ui::extra::prompt_composer::{ComposerAttachment, PromptComposer, PromptComposerEvent};
use ui::prelude::*;
use ui::{AnyElement, App, Window, div};
use ui::{Entity, PathPromptOptions, SharedString, Subscription, TestSupportExt as _, WeakEntity};

mod copy;
mod drafted;
mod keep;
mod sent;
pub use copy::FilesCopy;
use keep::{keep, one_line};
pub(crate) use sent::{FileHandler, sent, text};

/// How many files are read at once: each may take as much memory as the
/// largest file allowed, and more once unpacked.
const AT_ONCE: usize = 3;
/// A file still being read after this long has failed, so that a message is
/// never held for ever.
const PATIENCE: Duration = Duration::from_secs(60);
/// The longest name kept, in characters.
const NAME_LIMIT: usize = 255;
/// The most files on one message: more would leave each a few words.
const COUNT_LIMIT: usize = 50;

/// How far a file on a message being written has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileState {
    /// Being read, or waiting to be. It holds the message.
    Reading,
    /// Goes with the message, whole or cut.
    Ready(Option<Cut>),
    /// Cannot go.
    Refused(Refusal),
    /// Could not be read or kept; it can be tried again.
    Failed,
}

/// What the main thread keeps of a file once it was read.
struct Read {
    media_type: String,
    text: FileText,
    size: u64,
}

enum State {
    /// Waits for its turn to be read.
    Waiting,
    /// Being read and kept, on this attempt.
    Reading,
    Ready(Read, BlobId),
    Refused(Refusal),
    Failed,
}

/// Where the bytes of a file are.
#[derive(Clone)]
enum Source {
    /// On the person's disk, to be read and kept.
    Path(PathBuf),
    /// Kept already, with a message that was not sent.
    Kept(Attachment),
}

struct Item {
    id: u64,
    name: String,
    from: Source,
    state: State,
    /// When it was added or asked for again, against `Attachments::next`.
    since: u64,
    /// How often it was tried: an answer to an earlier try is dropped.
    attempt: u32,
}

/// The files of a message being written, on one composer; or files being
/// collected for something else ([`Self::collecting`]).
pub struct Attachments {
    store: Rc<dyn FileStore>,
    /// None for files that go with no message.
    composer: Option<WeakEntity<PromptComposer>>,
    copy: FilesCopy,
    items: Vec<Item>,
    budget: usize,
    /// The most files at once.
    most: usize,
    next: u64,
    /// How many attempts have come to an end.
    ended: u64,
    /// Whether the app keeps what is on the composer when this goes.
    drafted: bool,
    /// Files the host may have.
    held: Vec<BlobId>,
    /// The attempts being made, until they end or are given up on.
    running: Vec<(u64, u32)>,
    _composer_events: Option<Subscription>,
}

impl Attachments {
    /// Let `composer` take files, kept in `store`.
    pub fn new(
        store: Rc<dyn FileStore>,
        copy: FilesCopy,
        composer: &Entity<PromptComposer>,
        cx: &mut App,
    ) -> Entity<Self> {
        composer.update(cx, |composer, cx| composer.set_attach(true, cx));
        cx.new(|cx| {
            let events = cx.subscribe(composer, |this: &mut Self, _, event, cx| match event {
                PromptComposerEvent::Attach(_) => this.pick(cx),
                PromptComposerEvent::DropFiles(paths) => this.add(paths.clone(), cx),
                PromptComposerEvent::PasteImages(images) => {
                    for _ in images {
                        this.push(this.copy.pasted.to_string(), Source::Path(PathBuf::new()));
                        if let Some(item) = this.items.last_mut() {
                            item.state = State::Refused(Refusal::Picture);
                        }
                    }
                    this.changed(cx);
                }
                PromptComposerEvent::RemoveAttachment(id) => {
                    if let Ok(id) = id.parse() {
                        this.remove(id, cx);
                    }
                }
                _ => {}
            });
            Self::empty(store, copy, Some((composer.downgrade(), events)), cx)
        })
    }

    /// Files read and kept for the app, not for a message: it takes each
    /// with [`Self::take_each`] once it is ready, and shows this where the
    /// person sees those that cannot be kept.
    pub fn collecting(store: Rc<dyn FileStore>, copy: FilesCopy, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self::empty(store, copy, None, cx))
    }

    fn empty(
        store: Rc<dyn FileStore>,
        copy: FilesCopy,
        on: Option<(WeakEntity<PromptComposer>, Subscription)>,
        cx: &mut Context<Self>,
    ) -> Self {
        // What was never sent is kept by nobody.
        cx.on_release(|this, cx| {
            let items = std::mem::take(&mut this.items).into_iter();
            if !this.drafted {
                this.let_go(items.filter_map(Item::kept), cx);
            }
        })
        .detach();
        let (composer, events) = on.unzip();
        Self {
            store,
            composer,
            copy,
            items: Vec::new(),
            budget: LOCAL_BUDGET,
            most: COUNT_LIMIT,
            next: 1,
            ended: 0,
            drafted: false,
            held: Vec::new(),
            running: Vec::new(),
            _composer_events: events,
        }
    }

    /// Never delete these from here: the host may have them.
    pub(crate) fn hold(&mut self, blobs: impl IntoIterator<Item = BlobId>) {
        self.held.extend(blobs);
    }

    /// Delete files kept for a message that was never sent.
    pub(crate) fn let_go(&self, blobs: impl IntoIterator<Item = BlobId>, cx: &mut App) {
        for blob in blobs.into_iter().filter(|b| !self.held.contains(b)) {
            let gone = self.store.delete(&blob);
            cx.spawn(async move |_| drop(gone.await)).detach();
        }
    }

    /// How many characters the files share: what the model has room for.
    pub fn set_budget(&mut self, budget: usize, cx: &mut Context<Self>) {
        if self.budget != budget {
            self.budget = budget;
            self.changed(cx);
        }
    }

    /// Take no more than `most` files at once.
    pub fn set_most(&mut self, most: usize) {
        self.most = most;
    }

    /// Ask the person for files, and add them.
    pub fn pick(&mut self, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await {
                let _ = this.update(cx, |this, cx| this.add(paths, cx));
            }
        })
        .detach();
    }

    /// Add these files, and begin to read them.
    pub fn add(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        for path in paths {
            let name = path.file_name().unwrap_or(path.as_os_str());
            let name = one_line(&name.to_string_lossy());
            let full = self.items.iter().filter(|item| !item.is_refused()).count() >= self.most;
            self.push(name, Source::Path(path));
            if let Some(item) = self.items.last_mut().filter(|_| full) {
                item.state = State::Refused(Refusal::TooMany);
            }
        }
        self.pump(cx);
        self.changed(cx);
    }

    fn push(&mut self, name: String, from: Source) {
        self.items.push(Item {
            id: self.next,
            since: self.next,
            name,
            from,
            state: State::Waiting,
            attempt: 0,
        });
        self.next += 1;
    }

    /// Take a file off the message. Its bytes go too, now or once kept.
    pub fn remove(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(at) = self.items.iter().position(|item| item.id == id) else {
            return;
        };
        let kept = self.items.remove(at).kept();
        self.let_go(kept, cx);
        self.changed(cx);
    }

    /// Read a file again that failed.
    pub fn retry(&mut self, id: u64, cx: &mut Context<Self>) {
        let item = self.items.iter_mut().find(|item| item.id == id);
        if let Some(item) = item.filter(|item| matches!(item.state, State::Failed)) {
            item.state = State::Waiting;
            item.since = self.next;
            self.next += 1;
            self.pump(cx);
            self.changed(cx);
        }
    }

    /// The files on the message, in order: each by the id that
    /// [`Self::remove`] and [`Self::retry`] take, with its name.
    pub fn files(&self) -> Vec<(u64, String, FileState)> {
        let mut cuts = self.fitted().into_iter().map(|(_, cut)| cut);
        let state = |item: &Item| match &item.state {
            State::Waiting | State::Reading => FileState::Reading,
            State::Ready(..) => FileState::Ready(cuts.next().flatten()),
            State::Refused(why) => FileState::Refused(*why),
            State::Failed => FileState::Failed,
        };
        let states: Vec<_> = self.items.iter().map(state).collect();
        let items = self.items.iter().zip(states);
        items
            .map(|(item, state)| (item.id, item.name.clone(), state))
            .collect()
    }

    /// The message: `text` with the files that are ready, which leave the
    /// composer, as do those that could never go. One that failed stays, to
    /// be tried again.
    pub fn take(&mut self, text: String, cx: &mut Context<Self>) -> Prompt {
        let fitted = self.fitted();
        let mut fitted = fitted.into_iter();
        let mut files = Vec::new();
        for item in std::mem::take(&mut self.items) {
            match item.state {
                State::Ready(read, blob) => files.push(Attachment {
                    blob,
                    name: item.name,
                    media_type: read.media_type,
                    bytes: read.size,
                    text: fitted.next().map(|(text, _)| text),
                }),
                State::Refused(_) => {}
                _ => self.items.push(item),
            }
        }
        self.changed(cx);
        Prompt { text, files }
    }

    /// The files that are ready, which leave here: each with as much of its
    /// text as any message could carry, whatever the others take.
    pub fn take_each(&mut self, cx: &mut Context<Self>) -> Vec<Attachment> {
        let is_ready = |item: &mut Item| matches!(item.state, State::Ready(..));
        let ready: Vec<Item> = self.items.extract_if(.., is_ready).collect();
        if !ready.is_empty() {
            self.changed(cx);
        }
        let ready = ready.into_iter().filter_map(|item| match item.state {
            State::Ready(read, blob) => Some(Attachment {
                text: fit(&[&read.text], HOSTED_BUDGET)
                    .pop()
                    .map(|(text, _)| text),
                blob,
                name: item.name,
                media_type: read.media_type,
                bytes: read.size,
            }),
            _ => None,
        });
        ready.collect()
    }

    /// Put files back that were taken but not sent.
    pub fn put_back(&mut self, files: Vec<Attachment>, cx: &mut Context<Self>) {
        for file in files {
            self.push(file.name, Source::Path(PathBuf::new()));
            if let Some(item) = self.items.last_mut() {
                let text = file.text.unwrap_or_default();
                let read = Read {
                    media_type: file.media_type,
                    text: FileText::again(&text),
                    size: file.bytes,
                };
                item.state = State::Ready(read, file.blob);
            }
        }
        self.changed(cx);
    }

    /// Cut the texts of `files`, already cut once, to the budget together.
    pub(crate) fn fit_again(&self, files: &mut [Attachment]) {
        let texts = files.iter_mut().filter_map(|file| file.text.as_mut());
        let mut texts: Vec<_> = texts.collect();
        let whole: Vec<_> = texts.iter().map(|text| FileText::again(text)).collect();
        let fitted = fit(&whole.iter().collect::<Vec<_>>(), self.budget);
        for (text, (cut, _)) in texts.iter_mut().zip(fitted) {
            **text = cut;
        }
    }

    /// The texts of the files that are ready, cut to the budget.
    fn fitted(&self) -> Vec<(String, Option<Cut>)> {
        let ready = self.items.iter().filter_map(|item| match &item.state {
            State::Ready(read, _) => Some(&read.text),
            _ => None,
        });
        fit(&ready.collect::<Vec<_>>(), self.budget)
    }

    /// Begin to read what waits, a few at once.
    fn pump(&mut self, cx: &mut Context<Self>) {
        while self.running.len() < AT_ONCE {
            let waits = |item: &&mut Item| matches!(item.state, State::Waiting);
            let Some(item) = self.items.iter_mut().find(waits) else {
                return;
            };
            item.state = State::Reading;
            item.attempt += 1;
            let (id, attempt) = (item.id, item.attempt);
            self.running.push((id, attempt));
            let (name, from, store) = (item.name.clone(), item.from.clone(), self.store.clone());
            let (next, ended) = (self.next, self.ended);
            let late = cx.background_executor().timer(PATIENCE);
            let patience = cx.spawn(async move |this, cx| {
                late.await;
                let _ = this.update(cx, |this, cx| {
                    this.settle(id, attempt, State::Failed);
                    // Nothing came of any file in that time: those that
                    // waited through it would each hold the message as long.
                    let stuck = this.ended == ended;
                    for item in &mut this.items {
                        if stuck && item.since < next && matches!(item.state, State::Waiting) {
                            item.state = State::Failed;
                        }
                    }
                    this.pump(cx);
                    this.changed(cx);
                });
            });
            // Goes on by itself: a file given up on may still be kept in the
            // end, and must then be let go.
            cx.spawn(async move |this, cx| {
                let kept = match &from {
                    Source::Path(path) => keep(&store, name, path.clone(), cx).await,
                    Source::Kept(file) => drafted::read(&store, file, cx).await,
                };
                let blob = match (&kept, &from) {
                    // One kept before goes when it is taken off, not here.
                    (State::Ready(_, blob), Source::Path(_)) => Some(blob.clone()),
                    _ => None,
                };
                let wanted = this.update(cx, |this, cx| {
                    drop(patience);
                    this.ended += 1;
                    let wanted = this.settle(id, attempt, kept);
                    this.pump(cx);
                    this.changed(cx);
                    wanted
                });
                if let Some(blob) = blob.filter(|_| !wanted.unwrap_or(false)) {
                    let _ = store.delete(&blob).await;
                }
            })
            .detach();
        }
    }

    /// Set the outcome of an attempt, if it is still waited for. Another
    /// file may be read in its place.
    fn settle(&mut self, id: u64, attempt: u32, state: State) -> bool {
        self.running.retain(|run| *run != (id, attempt));
        let item = self.items.iter_mut().find(|item| item.id == id);
        let waits =
            |item: &&mut Item| item.attempt == attempt && matches!(item.state, State::Reading);
        let Some(item) = item.filter(waits) else {
            return false;
        };
        item.state = state;
        true
    }

    /// Show the files on the composer, and above it those that cannot go.
    fn changed(&mut self, cx: &mut Context<Self>) {
        // A whole file's chip says its kind and size (CH06.1).
        let size = |item: &Item| match &item.state {
            State::Ready(read, _) => kit::file_meta(&item.name, read.size),
            _ => SharedString::default(),
        };
        let chip = |((id, name, state), size): ((u64, String, FileState), SharedString)| {
            let chip = ComposerAttachment::new(id.to_string(), name);
            match state {
                FileState::Reading => Some(chip.loading(true)),
                FileState::Ready(Some(cut)) => Some(chip.detail(self.copy.cut(cut))),
                FileState::Ready(None) => Some(chip.detail(size)),
                FileState::Refused(_) | FileState::Failed => None,
            }
        };
        let sizes = self.items.iter().map(size);
        let chips = self
            .files()
            .into_iter()
            .zip(sizes)
            .filter_map(chip)
            .collect();
        let trouble = self.items.iter().any(Item::is_trouble);
        let above = trouble.then(|| cx.entity().into());
        if let Some(composer) = &self.composer {
            let _ = composer.update(cx, |composer, cx| {
                composer.set_attachments(chips, cx);
                composer.set_above_slot(above, cx);
            });
        }
        cx.notify();
    }

    fn trouble(&self, item: &Item, cx: &Context<Self>) -> Option<AnyElement> {
        let (words, again) = match &item.state {
            State::Refused(why) => (self.copy.refused(*why), false),
            State::Failed => (self.copy.failed.clone(), true),
            _ => return None,
        };
        let id = item.id;
        let mut card = kit::Attachment::new()
            .id("file")
            .label(format!("{}, {words}", item.name))
            .status(AttachmentStatus::Failed)
            .media(kit::AttachmentMedia::file(&item.name))
            .content(
                kit::AttachmentContent::new()
                    .title(kit::AttachmentTitle::new(item.name.clone()))
                    .description(kit::AttachmentDescription::new(words)),
            )
            .on_remove(cx.listener(move |this, _, _, cx| this.remove(id, cx)));
        if again {
            card = card.on_retry(cx.listener(move |this, _, _, cx| this.retry(id, cx)));
        }
        // No wider than the column, so that a long line ends in an ellipsis.
        let frame = div()
            .id(SharedString::from(format!("file-trouble-{id}")))
            .max_w_full();
        Some(frame.child(card).test_support().into_any_element())
    }
}

impl Item {
    /// The bytes kept for it.
    fn kept(self) -> Option<BlobId> {
        match (self.state, self.from) {
            (State::Ready(_, blob), _) => Some(blob),
            (_, Source::Kept(file)) => Some(file.blob),
            _ => None,
        }
    }

    fn is_refused(&self) -> bool {
        matches!(self.state, State::Refused(_))
    }

    fn is_trouble(&self) -> bool {
        matches!(self.state, State::Refused(_) | State::Failed)
    }
}

impl Render for Attachments {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cards: Vec<_> = self
            .items
            .iter()
            .filter_map(|i| self.trouble(i, cx))
            .collect();
        h_flex()
            .id("file-troubles")
            .w_full()
            // Many at once scroll, and leave the field on screen.
            .max_h(crate::metrics::troubles_height())
            .overflow_y_scroll()
            .flex_wrap()
            .gap_2()
            .children(cards)
            .test_support()
    }
}
