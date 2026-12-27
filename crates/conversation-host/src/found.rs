// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding what was said: the words of every turn, kept where an app can
//! look them up, and brought up to date a session at a time.
//!
//! A [`TextStore`] keeps the turns; the app's own database is one, and
//! [`MemoryTexts`] another. [`Texts`] reads the sessions' logs into it and
//! answers what was typed with the [`Found`] conversations.

mod memory;
mod read;
mod words;

pub use memory::MemoryTexts;
pub use read::{Read, read_turns, said};
pub use words::{folded, holds, line, within, words};

use crate::read::branches;
use crate::{ConversationHost, HostError, HostFuture, SessionEntry};
use conversation_model::schema::{Seq, SessionId};
use conversation_model::{Branch, plan};
use futures::future::{Either, LocalBoxFuture, select};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// How many turns a store answers with at most, the newest.
pub const HITS: usize = 1_000;

/// How many conversations are found at most.
pub const FOUND: usize = 20;

/// How much of a turn is kept, in bytes: the rest is not found.
pub const TURN_LIMIT: usize = 128 * 1024;

/// How much is written at once, in bytes, but for one long turn: a request
/// to the engine has a limit, of twice this.
const WRITE_LIMIT: usize = 512 * 1024;

/// What a turn adds to a request beside its text: the statement, its names.
const TURN_WEIGHT: usize = 1024;

/// How much a turn adds to a request: its text with what is escaped in it,
/// its words as they are looked for, and the rest.
fn weight(turn: &TurnText) -> usize {
    let escaped = |c: &char| c.is_control() || matches!(c, '"' | '\\');
    let escapes = turn.body.chars().filter(escaped).count();
    turn.body.len() + escapes + folded(&turn.body).len() + TURN_WEIGHT
}

/// One turn's words: what the person sent, the names of its files, and the
/// reply.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnText {
    /// The turn.
    pub turn: String,
    /// Where it starts in its session's log.
    pub seq: Seq,
    /// When it started, in milliseconds since the epoch.
    pub at: u64,
    /// Its text.
    pub body: String,
}

/// How far a session was read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mark {
    /// Read on after this `seq`.
    pub seq: Seq,
    /// When the session had last changed then.
    pub changed: u64,
}

/// A turn that has every word looked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    /// The session it was written in.
    pub session: String,
    /// The turn.
    pub turn: String,
    /// Where it starts in that session's log.
    pub seq: Seq,
    /// When it started.
    pub at: u64,
}

/// Where the turns' words are kept.
pub trait TextStore {
    /// How far each session was read.
    fn marks(&self) -> HostFuture<HashMap<String, Mark>>;
    /// Keep turns of a session, over what was kept of them, and how far it
    /// was read.
    fn keep(&self, session: &str, turns: Vec<TurnText>, mark: Option<Mark>) -> HostFuture<()>;
    /// Forget sessions, with every word of them.
    fn forget(&self, sessions: Vec<String>) -> HostFuture<()>;
    /// The newest [`HITS`] turns that have a word beginning with each of
    /// `words`, which are [folded](folded), newest first.
    fn find(&self, words: Vec<String>) -> HostFuture<Vec<Hit>>;
    /// The texts of turns, in no order.
    fn bodies(&self, of: Vec<Hit>) -> HostFuture<Vec<(Hit, String)>>;
}

/// A conversation where something was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The conversation: its first session.
    pub root: String,
    /// The newest turn that has the words.
    pub turn: String,
    /// The line of it that has them.
    pub line: String,
    /// When the turn started.
    pub at: u64,
}

/// Which sessions the conversations on show are made of, and how much of
/// each: a turn that was written anew is not found in its older version.
#[derive(Clone, Debug, Default)]
pub struct Places(HashMap<String, Place>);

/// When each session last changed.
type Updated<'a> = HashMap<&'a SessionId, u64>;

fn updated(branches: &[Branch]) -> Updated<'_> {
    branches.iter().map(|b| (&b.id, b.updated_at)).collect()
}

#[derive(Clone, Debug)]
struct Place {
    root: String,
    through: Option<Seq>,
    changed: u64,
}

impl Places {
    /// Those of the conversations that begin with `roots`, among every
    /// session the host lists.
    pub fn new(roots: &[SessionId], sessions: &[SessionEntry]) -> Self {
        let branches = branches(sessions);
        let forks = branches.iter().filter_map(|b| b.forked_from.as_ref());
        let forked: HashSet<&SessionId> = forks.map(|(parent, _)| parent).collect();
        let changed = updated(&branches);
        let mut places = Self::default();
        for root in roots {
            let sessions = match forked.contains(root) {
                true => plan(root, &branches).sessions,
                false => vec![(root.clone(), None)],
            };
            places.put(root, sessions, &changed);
        }
        places
    }

    /// The conversation that begins with `root` as it is on show, the
    /// `path` of a version picked there rather than the newest.
    pub fn show(
        &mut self,
        root: &SessionId,
        path: Vec<(SessionId, Option<Seq>)>,
        sessions: &[SessionEntry],
    ) {
        if !self.0.values().any(|place| place.root == root.0) {
            return;
        }
        self.0.retain(|_, place| place.root != root.0);
        let branches = branches(sessions);
        self.put(root, path, &updated(&branches));
    }

    fn put(&mut self, root: &SessionId, path: Vec<(SessionId, Option<Seq>)>, at: &Updated) {
        for (session, through) in path {
            let Some(changed) = at.get(&session).copied() else {
                continue;
            };
            let root = root.0.clone();
            let place = Place {
                root,
                through,
                changed,
            };
            self.0.insert(session.0, place);
        }
    }

    /// The conversation a turn shows in, if it does.
    fn root(&self, hit: &Hit) -> Option<&String> {
        let place = self.0.get(&hit.session)?;
        let shows = place.through.is_none_or(|through| hit.seq <= through);
        shows.then_some(&place.root)
    }
}

/// The time reading takes: a wait between two sessions, so that nothing
/// else has to, and the longest one session may take.
#[derive(Clone)]
pub struct Pace {
    /// The wait.
    pub rest: Rc<dyn Fn() -> LocalBoxFuture<'static, ()>>,
    /// The limit.
    pub limit: Rc<dyn Fn() -> LocalBoxFuture<'static, ()>>,
}

/// The words of an app's conversations. A clone is the same ones.
#[derive(Clone)]
pub struct Texts {
    host: Rc<dyn ConversationHost>,
    store: Rc<dyn TextStore>,
}

impl Texts {
    /// Those kept in `store`, of the sessions of `host`.
    pub fn new(host: Rc<dyn ConversationHost>, store: Rc<dyn TextStore>) -> Self {
        Self { host, store }
    }

    /// Read what is new in `places`, the last changed first and one at a
    /// time, and forget every other session. One that cannot be read or
    /// kept is left for the next time, and the answer says why.
    pub async fn catch_up(
        &self,
        places: &Places,
        pace: &Pace,
    ) -> Result<Vec<HostError>, HostError> {
        let marks = self.forget_others(places).await?;
        let mut new: Vec<(&String, &Place)> = places
            .0
            .iter()
            .filter(|(id, place)| marks.get(*id).is_none_or(|m| m.changed != place.changed))
            .collect();
        new.sort_by(|(a, one), (b, other)| other.changed.cmp(&one.changed).then(a.cmp(b)));
        let mut left = Vec::new();
        for (id, place) in new {
            let from = marks.get(id).map_or(0, |mark| mark.seq);
            let session = SessionId::new(id.clone());
            let read = Box::pin(read_turns(&*self.host, &session, from));
            let read = match select(read, (pace.limit)()).await {
                Either::Left((read, _)) => read,
                Either::Right(_) => Err(HostError::new("timed_out", "The log took too long.")),
            };
            let kept = match read {
                Ok(read) => self.keep(id, read, from, place.changed).await,
                Err(error) => Err(error),
            };
            left.extend(kept.err());
            (pace.rest)().await;
        }
        Ok(left)
    }

    /// Forget every session that is not in `places`; how far each of the
    /// others was read.
    pub async fn forget_others(&self, places: &Places) -> Result<HashMap<String, Mark>, HostError> {
        let mut marks = self.store.marks().await?;
        let others = marks.keys().filter(|id| !places.0.contains_key(*id));
        let others: Vec<String> = others.cloned().collect();
        if !others.is_empty() {
            marks.retain(|id, _| places.0.contains_key(id));
            self.store.forget(others).await?;
        }
        Ok(marks)
    }

    /// Keep a session's turns, not too much at once.
    async fn keep(&self, id: &str, read: Read, from: Seq, changed: u64) -> Result<(), HostError> {
        // Until all are kept it was read no further than before. The mark
        // is there from the first of them, or nobody would know to forget
        // them.
        let begun = Mark {
            seq: from,
            changed: 0,
        };
        let (mut some, mut size) = (Vec::new(), 0);
        for turn in read.turns {
            let weight = weight(&turn);
            if size + weight > WRITE_LIMIT && !some.is_empty() {
                let some = std::mem::take(&mut some);
                self.store.keep(id, some, Some(begun)).await?;
                size = 0;
            }
            size += weight;
            some.push(turn);
        }
        let mark = Mark {
            seq: read.next,
            changed,
        };
        self.store.keep(id, some, Some(mark)).await
    }

    /// The conversations in `places` that have every word of `typed`, the
    /// one where it was said last first: at most [`FOUND`] of those that
    /// are `known` to match by something else, their title say, and as many
    /// of the others, so that neither crowds out the other.
    pub async fn find(
        &self,
        typed: &str,
        places: &Places,
        known: &HashSet<String>,
    ) -> Result<Vec<Found>, HostError> {
        let words = words(typed);
        if words.is_empty() {
            return Ok(Vec::new());
        }
        let hits = self.store.find(words.clone()).await?;
        let (mut roots, mut others) = (HashSet::new(), HashSet::new());
        let mut first = hits;
        first.retain(|hit| {
            places.root(hit).is_some_and(|root| {
                let of = match known.contains(root) {
                    true => &mut roots,
                    false => &mut others,
                };
                of.len() < FOUND && of.insert(root)
            })
        });
        if first.is_empty() {
            return Ok(Vec::new());
        }
        let bodies = self.store.bodies(first.clone()).await?;
        let found = first.into_iter().filter_map(|hit| {
            let (_, body) = bodies.iter().find(|(of, _)| *of == hit)?;
            Some(Found {
                root: places.root(&hit)?.clone(),
                line: line(body, &words),
                turn: hit.turn,
                at: hit.at,
            })
        });
        Ok(found.collect())
    }
}
