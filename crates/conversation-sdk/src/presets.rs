// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's own presets, kept by the app and given back to the engine.
//!
//! An app derives its presets from one of the engine's: the text of that
//! one, with the person's instructions and the app's limits. A preset is
//! only ever added to: when its text changes, a new version is kept, and
//! sessions begun on an older one go on with it. An engine may forget an
//! app's presets when it restarts, so every version ever given to it stays
//! with the app, and [`KeptPresets::ready`] gives back what is missing
//! before anything is asked of a session. An engine that forgets them and
//! also opens stored sessions as it starts has by then put those on its own
//! preset, and nothing the app gives back later changes that.
//!
//! An engine may keep a preset it refuses as that preset's newest, broken
//! version, and then no session of any version of it can go on. So a text
//! is offered once, and never with a version the engine already has.

use crate::host_error;
use conversation_host::{HostError, HostFuture, Wait};
use conversation_model::schema::SessionId;
use futures::FutureExt as _;
use futures::channel::oneshot;
use futures::future::{LocalBoxFuture, Shared};
use isonomic_client::{Agents, AppClient, ClientError, Models};
use isonomic_proto::ErrorCode;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{BuildHasher as _, RandomState};
use std::rc::Rc;
use std::time::{Duration, Instant};
use toml_edit::{DocumentMut, value};

/// One version of a preset, as the app keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptPreset {
    /// The preset's id, never one of the engine's own.
    pub id: String,
    /// Its version, from 1.
    pub version: u32,
    /// Its whole TOML text, with that id and version in it.
    pub text: String,
}

/// A preset as the app wants it now. Its version is set when it is kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresetDraft {
    /// The preset's id.
    pub id: String,
    /// Its TOML text.
    pub text: String,
    /// Whether it is for sessions on a hosted model, or on a local one.
    pub hosted: bool,
}

/// How long a lease lasts when it is not given back.
pub const LEASE: Duration = Duration::from_secs(30);

/// The error code of a version that is kept already.
pub const CONFLICT: &str = "conflict";

/// Where an app keeps its presets.
pub trait PresetStore {
    /// Every version kept, in any order.
    fn kept(&self) -> HostFuture<Vec<KeptPreset>>;
    /// Keep a new version. One kept already is never replaced: refused
    /// with [`CONFLICT`].
    fn keep(&self, preset: KeptPreset) -> HostFuture<()>;
    /// Take the lease for `holder`, for [`LEASE`]: `false` while another
    /// holds it. One window at a time gives presets to the engine.
    fn lease(&self, holder: &str) -> HostFuture<bool>;
    /// Give the lease back, if `holder` has it.
    fn release(&self, holder: &str) -> HostFuture<()>;
}

/// The app's presets, derived from the text of the engine's own.
pub type Drafts = Rc<dyn Fn(String) -> HostFuture<Vec<PresetDraft>>>;

type Run = Shared<LocalBoxFuture<'static, Result<(), HostError>>>;

/// What became of a wanted preset.
struct Wanted {
    id: String,
    hosted: bool,
    accepted: bool,
}

#[derive(Default)]
struct State {
    run: Option<Run>,
    /// What the last run gave may be out of date.
    stale: bool,
    /// The app's store did not answer: asked again, once, at each call.
    unread: bool,
    /// Not before this: as long as the last try took, so a store that
    /// hangs does not hold up every request.
    again: Option<Instant>,
    wanted: Vec<Wanted>,
}

struct Inner {
    agents: Agents,
    /// Whether the connection, or what the engine says of itself, changed
    /// since this was last asked. A quick loss of it shows no other way.
    changed: Box<dyn Fn() -> bool>,
    base: String,
    drafts: Drafts,
    store: Rc<dyn PresetStore>,
    wait: Wait,
    holder: String,
    state: RefCell<State>,
}

/// The app's presets. Clones share them.
#[derive(Clone)]
pub struct KeptPresets(Rc<Inner>);

/// The newest version the engine has of a preset, and whether it can run.
#[derive(Clone, Copy, Default)]
struct Newest {
    version: u32,
    broken: bool,
}

impl KeptPresets {
    /// The presets `drafts` derives from the engine's `base`, kept in
    /// `store`. Nothing happens before [`ready`](Self::ready).
    pub fn new(
        app: &AppClient,
        base: impl Into<String>,
        drafts: Drafts,
        store: Rc<dyn PresetStore>,
        wait: Wait,
    ) -> Self {
        let live = RefCell::new(app.live());
        let changed = move || {
            let mut live = live.borrow_mut();
            let changed = live.has_changed().unwrap_or(true);
            live.borrow_and_update();
            changed
        };
        Self(Rc::new(Inner {
            agents: app.agents(),
            changed: Box::new(changed),
            base: base.into(),
            drafts,
            store,
            wait,
            holder: format!("{:016x}", RandomState::new().hash_one(std::process::id())),
            state: RefCell::default(),
        }))
    }

    /// The preset a new session asked for on `preset` runs: the app's own
    /// for the kind of model it is on, once the engine has taken it.
    pub(crate) async fn pick(
        &self,
        preset: String,
        model: Option<&str>,
        models: Option<Models>,
    ) -> String {
        if preset != self.0.base {
            return preset;
        }
        let hosted = match (model, models) {
            (Some(model), Some(models)) => models.info(model).await.is_ok_and(|m| m.info.remote),
            _ => false,
        };
        let state = self.0.state.borrow();
        let mut wanted = state.wanted.iter().filter(|w| w.accepted);
        match wanted.find(|w| w.hosted == hosted) {
            Some(own) => own.id.clone(),
            None => {
                log::warn!(target: "conversation_sdk::presets", preset = preset.as_str(); "the app's own preset is not there: the session runs the engine's");
                preset
            }
        }
    }

    /// Whether the engine refused a preset the app wants, so new sessions
    /// run without what is in it.
    pub fn refused(&self) -> bool {
        self.0.state.borrow().wanted.iter().any(|w| !w.accepted)
    }

    /// What the drafts are made from changed: derive them again before the
    /// next request.
    pub fn refresh(&self) {
        self.0.state.borrow_mut().stale = true;
    }

    /// Answers once the engine has every version it should. Awaited before
    /// any request about a session but a stop; it asks the engine again only
    /// when the connection or the engine's services may have changed, and
    /// callers share one run. An error is the
    /// connection's: the request would have met it too. What the app keeps
    /// may be out of reach while the engine starts; after some tries the
    /// requests go on without it.
    pub fn ready(&self) -> HostFuture<()> {
        let kept = self.clone();
        async move {
            loop {
                kept.current().await?;
                if !kept.0.state.borrow().stale {
                    return Ok(());
                }
            }
        }
        .boxed_local()
    }

    /// The run on its way, or a new one when the last is out of date.
    fn current(&self) -> Run {
        let changed = (self.0.changed)();
        let mut state = self.0.state.borrow_mut();
        state.stale |= changed;
        let retry = state.unread && state.again.is_none_or(|at| Instant::now() >= at);
        if let Some(run) = &state.run {
            match run.peek() {
                None => return run.clone(),
                Some(Ok(())) if !state.stale && !retry => return run.clone(),
                Some(_) => {}
            }
        }
        state.stale = false;
        let run = self.clone().give().boxed_local().shared();
        state.run = Some(run.clone());
        run
    }

    /// One run. Only an error of the connection is an answer: any other
    /// is logged, and the requests go on without what is missing.
    async fn give(self) -> Result<(), HostError> {
        let started = Instant::now();
        let result = self.give_all().await;
        self.0.state.borrow_mut().unread = false;
        match result {
            Err(error) if matches!(error.code.as_str(), "disconnected" | "timed_out") => Err(error),
            // Another window kept that version first: read it.
            Err(error) if error.code == CONFLICT => {
                self.refresh();
                Ok(())
            }
            Err(error) => {
                log::warn!(target: "conversation_sdk::presets", code = error.code.as_str(); "the app's presets are not all there: sessions go on without them");
                let answer = self.forget_missing().await;
                let mut state = self.0.state.borrow_mut();
                state.unread = true;
                state.again = Some(Instant::now() + started.elapsed());
                answer
            }
            Ok(()) => Ok(()),
        }
    }

    /// After a run that did not end: of the wanted presets, new sessions
    /// may use only those the engine still has, or none if it cannot say.
    async fn forget_missing(&self) -> Result<(), HostError> {
        let engine = match self.newest().await {
            Err(error) if matches!(error.code.as_str(), "disconnected" | "timed_out") => {
                return Err(error);
            }
            engine => engine.unwrap_or_default(),
        };
        for wanted in &mut self.0.state.borrow_mut().wanted {
            wanted.accepted = runs(&engine, &wanted.id);
        }
        Ok(())
    }

    async fn give_all(&self) -> Result<(), HostError> {
        let base = self.0.agents.preset(&self.0.base).await;
        let base = base.map_err(host_error)?.text;
        let tries = if self.0.state.borrow().unread { 1 } else { 8 };
        let (kept, drafts) = self.read(base.clone(), tries).await?;
        if !pending(&kept, &self.newest().await?, &drafts) {
            return self.settle(&drafts).await;
        }
        for _ in 0..(LEASE.as_millis() / 250 + 20) {
            if self.0.store.lease(&self.0.holder).await.map_err(unread)? {
                break;
            }
            (self.0.wait)(Duration::from_millis(250)).await;
        }
        // Another window may have given them meanwhile: read again.
        let given = match self.read(base, 1).await {
            Ok((kept, drafts)) => self.give_missing(kept, &drafts).await.map(|()| drafts),
            Err(error) => Err(error),
        };
        // A lease that cannot be given back runs out.
        let _ = self.0.store.release(&self.0.holder).await;
        self.settle(&given?).await
    }

    /// What is kept, and what is wanted.
    async fn read(
        &self,
        base: String,
        tries: u32,
    ) -> Result<(Vec<KeptPreset>, Vec<PresetDraft>), HostError> {
        let mut tried = 0;
        loop {
            let read = async {
                let kept = self.0.store.kept().await?;
                Ok((kept, (self.0.drafts)(base.clone()).await?))
            };
            tried += 1;
            match read.await {
                Err(HostError { code, .. }) if tried < tries && code == "internal" => {
                    (self.0.wait)(Duration::from_millis(100 << tried.min(5))).await;
                }
                answer => return answer.map_err(unread),
            }
        }
    }

    /// The newest version the engine has of each of the app's presets.
    async fn newest(&self) -> Result<BTreeMap<String, Newest>, HostError> {
        let listed = self.0.agents.presets().await.map_err(host_error)?;
        let own = listed.into_iter().filter(|preset| preset.owner.is_some());
        let broken = |preset: &isonomic_proto::agents::PresetSummary| {
            let mut found = preset.diagnostics.iter();
            found.any(|d| d.severity == "error")
        };
        Ok(own
            .map(|preset| {
                let newest = Newest {
                    version: preset.reference.version,
                    broken: broken(&preset),
                };
                (preset.reference.id.0, newest)
            })
            .collect())
    }

    /// Give the engine every version it lacks, each id's lowest first, then
    /// keep and give what changed.
    async fn give_missing(
        &self,
        kept: Vec<KeptPreset>,
        drafts: &[PresetDraft],
    ) -> Result<(), HostError> {
        let mut engine = self.newest().await?;
        let ids: BTreeSet<&str> = (kept.iter().map(|preset| preset.id.as_str()))
            .chain(drafts.iter().map(|draft| draft.id.as_str()))
            .collect();
        for id in ids {
            let newest = engine.entry(id.to_owned()).or_default();
            let mut versions: Vec<_> = kept.iter().filter(|preset| preset.id == id).collect();
            versions.sort_by_key(|preset| preset.version);
            for preset in &versions {
                if preset.version > newest.version {
                    *newest = self.put(preset).await?;
                }
            }
            let Some(draft) = drafts.iter().find(|draft| draft.id == id) else {
                continue;
            };
            if let Some(version) = next_version(versions.last().copied(), *newest, draft) {
                let preset = KeptPreset {
                    id: id.to_owned(),
                    version,
                    text: stamped(&draft.text, version)?,
                };
                // Kept first: a session never runs a version that is not.
                self.0.store.keep(preset.clone()).await.map_err(unread)?;
                self.put(&preset).await?;
            }
        }
        Ok(())
    }

    /// Give the engine one version, once.
    async fn put(&self, preset: &KeptPreset) -> Result<Newest, HostError> {
        let (id, version) = (preset.id.as_str(), preset.version);
        match self.0.agents.put_preset(&preset.text).await {
            Ok(_) => Ok(Newest {
                version,
                broken: false,
            }),
            Err(ClientError::Engine(error)) if error.code == ErrorCode::InvalidPreset => {
                log::error!(target: "conversation_sdk::presets", preset = id, version = version, reason = error.message.as_str(); "the engine refused a preset");
                Ok(Newest {
                    version,
                    broken: true,
                })
            }
            Err(error) => Err(host_error(error)),
        }
    }

    /// Note which of the wanted presets the engine can run.
    async fn settle(&self, drafts: &[PresetDraft]) -> Result<(), HostError> {
        let engine = self.newest().await?;
        let wanted = drafts.iter().map(|draft| Wanted {
            id: draft.id.clone(),
            hosted: draft.hosted,
            accepted: runs(&engine, &draft.id),
        });
        self.0.state.borrow_mut().wanted = wanted.collect();
        Ok(())
    }
}

/// Whether the engine has a version of `id` that it can run.
fn runs(engine: &BTreeMap<String, Newest>, id: &str) -> bool {
    engine.get(id).is_some_and(|newest| !newest.broken)
}

/// An error of the app's store. One that took too long is not the
/// connection's: the requests go on.
fn unread(error: HostError) -> HostError {
    match error.code.as_str() {
        "timed_out" => HostError::new("store_timed_out", error.message),
        _ => error,
    }
}

/// Whether the engine lacks a version, or a wanted text is not kept yet.
fn pending(kept: &[KeptPreset], engine: &BTreeMap<String, Newest>, drafts: &[PresetDraft]) -> bool {
    let newest = |id: &str| engine.get(id).copied().unwrap_or_default();
    let last = |id: &str| {
        let versions = kept.iter().filter(|preset| preset.id == id);
        versions.max_by_key(|preset| preset.version)
    };
    kept.iter().any(|p| p.version > newest(&p.id).version)
        || (drafts.iter()).any(|d| next_version(last(&d.id), newest(&d.id), d).is_some())
}

/// The version `draft` is kept as, when it must be: its text is not the
/// last one kept, or the engine holds a broken version above that one,
/// which only a higher one gets past.
fn next_version(last: Option<&KeptPreset>, newest: Newest, draft: &PresetDraft) -> Option<u32> {
    let kept = last.map_or(0, |last| last.version);
    let same = last.is_some_and(|last| {
        let (last, draft) = (stamped(&last.text, 1), stamped(&draft.text, 1));
        last.is_ok() && last == draft
    });
    let next = kept.max(newest.version).checked_add(1)?;
    let passed = newest.broken && newest.version > kept;
    (!same || passed).then_some(next)
}

/// `text` with its version set.
fn stamped(text: &str, version: u32) -> Result<String, HostError> {
    let mut preset: DocumentMut = text.parse().map_err(|error: toml_edit::TomlError| {
        HostError::new("invalid_preset", error.message().to_owned())
    })?;
    preset["version"] = value(i64::from(version));
    Ok(preset.to_string())
}

/// The agents interface, once the engine has the app's presets.
#[derive(Clone)]
pub(crate) struct Ready {
    agents: Agents,
    pub(crate) presets: Option<KeptPresets>,
    /// The messages that wait for the presets, by session.
    waiting: Rc<RefCell<Vec<(SessionId, Waited)>>>,
}

/// Ends when a message no longer waits: its sender is dropped.
type Waited = Shared<oneshot::Receiver<()>>;

impl Ready {
    pub(crate) fn new(agents: Agents) -> Self {
        Self {
            agents,
            presets: None,
            waiting: Rc::default(),
        }
    }

    /// At once, for what needs no preset.
    pub(crate) fn now(&self) -> Agents {
        self.agents.clone()
    }

    pub(crate) fn get(&self) -> LocalBoxFuture<'static, Result<Agents, HostError>> {
        let (agents, presets) = (self.agents.clone(), self.presets.clone());
        async move {
            if let Some(presets) = presets {
                presets.ready().await?;
            }
            Ok(agents)
        }
        .boxed_local()
    }

    /// For what starts a reply in `session`: a stop asked for from now on
    /// goes out after it.
    pub(crate) fn before_stop(
        &self,
        session: &SessionId,
    ) -> LocalBoxFuture<'static, Result<Agents, HostError>> {
        let (waits, waited) = oneshot::channel();
        let mut waiting = self.waiting.borrow_mut();
        waiting.retain(|(_, waited)| waited.clone().now_or_never().is_none());
        waiting.push((session.clone(), waited.shared()));
        let ready = self.get();
        async move {
            let agents = ready.await;
            // The caller asks the engine in this same poll, before a stop
            // that this wakes can run.
            drop(waits);
            agents
        }
        .boxed_local()
    }

    /// For a stop in `session`: behind the messages there that still wait,
    /// and otherwise at once.
    pub(crate) fn stop(&self, session: &SessionId) -> LocalBoxFuture<'static, Agents> {
        let waiting = self.waiting.borrow();
        let ahead = waiting.iter().filter(|(of, _)| of == session);
        let ahead: Vec<_> = ahead.map(|(_, waited)| waited.clone()).collect();
        let agents = self.agents.clone();
        async move {
            futures::future::join_all(ahead).await;
            agents
        }
        .boxed_local()
    }
}
