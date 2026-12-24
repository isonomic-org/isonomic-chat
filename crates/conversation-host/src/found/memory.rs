// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The turns' words in memory, for tests and the dev window.

use super::{HITS, Hit, Mark, TextStore, TurnText, holds};
use crate::{HostError, HostFuture};
use futures::FutureExt as _;
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap};

/// A store in memory.
#[derive(Default)]
pub struct MemoryTexts {
    /// By session and turn.
    turns: RefCell<BTreeMap<(String, String), TurnText>>,
    marks: RefCell<HashMap<String, Mark>>,
    failing: RefCell<Option<HostError>>,
}

impl MemoryTexts {
    /// Fail everything asked with `error`, or answer again with `None`.
    pub fn fail(&self, error: Option<HostError>) {
        *self.failing.borrow_mut() = error;
    }

    fn answer<T: 'static>(&self, answer: impl FnOnce() -> T) -> HostFuture<T> {
        let answer = match self.failing.borrow().clone() {
            Some(error) => Err(error),
            None => Ok(answer()),
        };
        futures::future::ready(answer).boxed_local()
    }
}

impl TextStore for MemoryTexts {
    fn marks(&self) -> HostFuture<HashMap<String, Mark>> {
        self.answer(|| self.marks.borrow().clone())
    }

    fn keep(&self, session: &str, turns: Vec<TurnText>, mark: Option<Mark>) -> HostFuture<()> {
        self.answer(|| {
            let turns = turns.into_iter();
            let turns = turns.map(|turn| ((session.to_owned(), turn.turn.clone()), turn));
            self.turns.borrow_mut().extend(turns);
            if let Some(mark) = mark {
                self.marks.borrow_mut().insert(session.to_owned(), mark);
            }
        })
    }

    fn forget(&self, sessions: Vec<String>) -> HostFuture<()> {
        self.answer(|| {
            let mut turns = self.turns.borrow_mut();
            turns.retain(|(session, _), _| !sessions.contains(session));
            self.marks
                .borrow_mut()
                .retain(|id, _| !sessions.contains(id));
        })
    }

    fn find(&self, words: Vec<String>) -> HostFuture<Vec<Hit>> {
        self.answer(|| {
            let turns = self.turns.borrow();
            let found = turns.iter().filter(|(_, turn)| holds(&turn.body, &words));
            let hits = found.map(|((session, _), turn)| Hit {
                session: session.clone(),
                turn: turn.turn.clone(),
                seq: turn.seq,
                at: turn.at,
            });
            let mut hits: Vec<Hit> = hits.collect();
            hits.sort_by_key(|hit| Reverse((hit.at, hit.seq)));
            hits.truncate(HITS);
            hits
        })
    }

    fn bodies(&self, of: Vec<Hit>) -> HostFuture<Vec<(Hit, String)>> {
        self.answer(|| {
            let turns = self.turns.borrow();
            let bodies = of.into_iter().filter_map(|hit| {
                let turn = turns.get(&(hit.session.clone(), hit.turn.clone()))?;
                Some((hit, turn.body.clone()))
            });
            bodies.collect()
        })
    }
}
