// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The words of every turn: read from the sessions' logs, kept, found.

mod steps;

use conversation_host::found::{MemoryTexts, Pace, Places, Texts, TurnText, read_turns};
use conversation_host::{
    ConversationHost, ForkAt, HostError, NewSession, ScriptedHost, ScriptedReply, every_session,
};
use conversation_model::schema::{Block, ForkReason, SessionId, TurnId};
use futures::FutureExt as _;
use futures::executor::block_on;
use std::rc::Rc;

/// found.store
#[test]
fn a_store_in_memory_keeps_and_finds() {
    let store = Rc::new(MemoryTexts::default());
    block_on(steps::keeps_and_finds(store.clone(), store.clone(), "one"));
    block_on(steps::finds_among_ten_thousand(store, "two"));
}

struct Read {
    host: ScriptedHost,
    store: Rc<MemoryTexts>,
    texts: Texts,
}

impl Read {
    fn new() -> Self {
        let host = ScriptedHost::new();
        let store = Rc::new(MemoryTexts::default());
        let texts = Texts::new(Rc::new(host.clone()), store.clone());
        Self { host, store, texts }
    }

    fn session(&self) -> SessionId {
        let new = NewSession {
            preset: "test".into(),
            ..NewSession::default()
        };
        block_on(self.host.create(new)).expect("a session")
    }

    fn turn(&self, session: &SessionId, prompt: &str, reply: &str) {
        self.host.script(ScriptedReply::text(reply));
        block_on(self.host.send(session, vec![Block::text(prompt)])).expect("sent");
        self.host.finish();
    }

    fn places(&self, roots: &[&SessionId]) -> Places {
        let roots: Vec<SessionId> = roots.iter().map(|id| (*id).clone()).collect();
        let sessions = block_on(every_session(&self.host)).expect("listed");
        Places::new(&roots, &sessions)
    }

    fn catch_up(&self, roots: &[&SessionId]) -> Result<Places, HostError> {
        let places = self.places(roots);
        let pace = Pace {
            rest: Rc::new(|| futures::future::ready(()).boxed_local()),
            limit: Rc::new(|| futures::future::pending().boxed_local()),
        };
        block_on(self.texts.catch_up(&places, &pace)).map(|()| places)
    }

    /// The conversation, turn and line of each that has the words.
    fn find(&self, typed: &str, places: &Places) -> Vec<(String, String)> {
        let found = block_on(self.texts.find(typed, places)).expect("found");
        found.into_iter().map(|f| (f.root, f.line)).collect()
    }
}

/// found.read, found.continues, found.forgets
#[test]
fn what_is_said_is_found_with_its_line_and_forgotten_with_its_conversation() {
    let read = Read::new();
    let (one, two) = (read.session(), read.session());
    read.turn(
        &one,
        "Plan the party",
        "Sure.\n\n- **Book** the hall\n- Call Zo\u{eb}",
    );
    read.turn(&two, "What is a hall?", "A large room.");
    let places = read.catch_up(&[&one, &two]).expect("read");
    let hall = read.find("HALL", &places);
    assert_eq!(hall.len(), 2);
    assert!(
        hall.contains(&(one.0.clone(), "Book the hall".into())),
        "{hall:?}"
    );
    assert_eq!(
        read.find("zoe", &places),
        [(one.0.clone(), "Call Zo\u{eb}".into())]
    );
    assert_eq!(read.find("  ", &places), []);

    // Said since; only what is new is read.
    read.turn(&one, "And the cake?", "Lemon.");
    let places = read.catch_up(&[&one, &two]).expect("read");
    assert_eq!(
        read.find("lemon", &places),
        [(one.0.clone(), "Lemon.".into())]
    );
    assert_eq!(read.find("zoe", &places).len(), 1);

    let places = read.catch_up(&[&two]).expect("read");
    assert_eq!(read.find("lemon", &places), []);
    assert_eq!(
        read.find("room", &places),
        [(two.0, "A large room.".into())]
    );
}

/// found.versions
#[test]
fn only_the_version_that_shows_is_found() {
    let read = Read::new();
    let root = read.session();
    read.turn(&root, "Name a fruit", "Apple.");
    read.turn(&root, "Another", "Banana.");
    let turns = block_on(read_turns(&read.host, &root, 0))
        .expect("read")
        .turns;
    let fork = read.host.fork(
        &root,
        ForkAt::Before(TurnId::new(&*turns[1].turn)),
        ForkReason::Regenerate,
    );
    let fork = block_on(fork).expect("a fork");
    read.turn(&fork, "Another", "Cherry.");
    let places = read.catch_up(&[&root]).expect("read");
    let id = root.0.clone();
    assert_eq!(read.find("apple", &places), [(id.clone(), "Apple.".into())]);
    assert_eq!(read.find("cherry", &places), [(id, "Cherry.".into())]);
    assert_eq!(read.find("banana", &places), [], "its older version");
}

/// found.fails
#[test]
fn a_store_that_fails_says_so_and_goes_on_later() {
    let read = Read::new();
    let one = read.session();
    read.turn(&one, "Hello", "Good morning");
    let broken = HostError::new("internal", "the database is not available");
    read.store.fail(Some(broken.clone()));
    assert_eq!(read.catch_up(&[&one]).err(), Some(broken));
    read.store.fail(None);
    let places = read.catch_up(&[&one]).expect("read");
    assert_eq!(read.find("morning", &places).len(), 1);
}

/// found.open-turn
#[test]
fn a_reply_still_being_written_waits_for_its_end() {
    let read = Read::new();
    let one = read.session();
    read.turn(&one, "First", "One");
    read.host
        .script(ScriptedReply::text("Slowly written words"));
    block_on(read.host.send(&one, vec![Block::text("Second")])).expect("sent");
    read.host.pump(1);
    let turns = |read: &Read| -> Vec<String> {
        let turns = block_on(read_turns(&read.host, &one, 0))
            .expect("read")
            .turns;
        turns.into_iter().map(|turn: TurnText| turn.body).collect()
    };
    assert_eq!(turns(&read), ["First\nOne"]);
    read.host.finish();
    assert_eq!(turns(&read), ["First\nOne", "Second\nSlowly written words"]);
}
