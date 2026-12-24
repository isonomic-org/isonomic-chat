// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The artifacts an app keeps: made, changed and read by the model's
//! tools, with every version, and nothing changed by a call that does not
//! fit or is not the session's.

mod lost;
mod steps;

use conversation_host::kept::{
    ARTIFACT_LIMIT, ArtifactKind, ArtifactStore, ArtifactWrite, Artifacts, CHANGED, KeptArtifact,
    KeptVersion, ListedArtifact, READ_LIMIT,
};
use conversation_host::{
    ConversationHost, ForkAt, HostError, HostFuture, MemoryArtifacts, NewSession, ScriptedHost,
    ScriptedReply, forks_reach,
};
use conversation_model::schema::{Block, ForkReason, Value};
use futures::FutureExt as _;
use futures::executor::block_on;
use std::cell::Cell;
use std::rc::Rc;
use steps::{
    Calls, input, keeps_every_version, lists_and_deletes, lists_five_hundred, made,
    refuses_a_second_write,
};

fn calls() -> (Rc<MemoryArtifacts>, Calls) {
    let store = Rc::new(MemoryArtifacts::default());
    (store.clone(), Calls::new(store, "s1"))
}

/// kept.make, kept.change, kept.restore, kept.replay
#[test]
fn every_version_is_kept_and_a_call_made_again_changes_nothing() {
    let store = Rc::new(MemoryArtifacts::default());
    block_on(keeps_every_version(store.clone(), store.clone()));
    assert_eq!(store.ids().len(), 1);
    block_on(refuses_a_second_write(store));
}

/// kept.all, kept.rename, kept.duplicate, kept.trash, kept.delete
#[test]
fn all_are_listed_and_one_deleted_from_the_trash_is_gone() {
    let store = Rc::new(MemoryArtifacts::default());
    block_on(lists_and_deletes(store.clone(), store.clone()));
    assert_eq!(store.ids().len(), 2);
    block_on(lists_five_hundred(store));
}

/// kept.edits
#[test]
fn an_edit_that_does_not_fit_once_changes_nothing_and_says_why() {
    let (_, calls) = calls();
    block_on(async {
        let text = "Call the hall.\nCall the band.\nPay the caterer on Friday.\naaa\n";
        let id = made(&calls.make("c1", "Plan", text).await).id;
        let said = async |n: &str, edits: &[(&str, &str)]| {
            let call = calls.edit(n, &id, edits).await;
            assert!(call.failed(), "{}", call.output);
            assert_eq!(calls.text(&id).await, text, "nothing changed");
            call.output
        };
        let twice = said("c2", &[("Call the", "Ring the")]).await;
        assert!(twice.contains("more than once"), "{twice}");
        // The first of two would fit; neither is made.
        let near = said(
            "c3",
            &[("hall", "room"), ("Pay the caterer on Monday.", "")],
        )
        .await;
        assert!(near.contains("Edit 2: "), "{near}");
        assert!(
            near.contains("line 3: Pay the caterer on Friday."),
            "{near}"
        );
        let nowhere = said("c4", &[("zzzz qqqq", "x")]).await;
        assert!(!nowhere.contains("nearest"), "{nowhere}");
        assert!(said("c5", &[("aa", "b")]).await.contains("more than once"));
        assert!(said("c6", &[("", "b")]).await.contains("empty"));
        assert!(said("c7", &[]).await.contains("no edit"));

        // A later edit sees what the earlier left.
        let edits = [("hall", "room"), ("Call the room.", "Room booked.")];
        assert_eq!(made(&calls.edit("c8", &id, &edits).await).version, 2);
        assert!(
            calls
                .text(&id)
                .await
                .starts_with("Room booked.\nCall the band.")
        );
        let whole = calls.text(&id).await;
        let none = calls.edit("c10", &id, &[(&whole, "")]).await;
        assert!(none.failed(), "{}", none.output);
        // One that leaves the text as it was makes no version.
        let same = calls.edit("c9", &id, &[("band", "band")]).await;
        assert_eq!(made(&same).version, 2);
    });
}

/// kept.limits, kept.bad-input
#[test]
fn a_call_it_cannot_do_is_told_why() {
    let (store, calls) = calls();
    block_on(async {
        let failed = |call: conversation_model::ToolUse, code: &str| {
            assert!(
                call.failed() && call.output.starts_with(code),
                "{}",
                call.output
            );
        };
        let long = "a".repeat(ARTIFACT_LIMIT + 1);
        failed(calls.make("c1", "Long", &long).await, "too_long");
        failed(calls.make("c2", " ", "text").await, "tool.bad_input");
        failed(calls.make("c3", "Empty", "\n").await, "tool.bad_input");
        let odd = input(&[("title", "T"), ("kind", "song"), ("content", "x")]);
        failed(
            calls.call("c4", "make_artifact", odd).await,
            "tool.bad_input",
        );
        assert!(store.ids().is_empty());

        let id = made(&calls.make("c5", "Most", &long[1..]).await).id;
        failed(calls.change("c6", &id, ("append", "b")).await, "too_long");
        failed(
            calls.change("c7", &id, ("content", " ")).await,
            "tool.bad_input",
        );
        failed(
            calls.change("c8", &id, ("nothing", "")).await,
            "tool.bad_input",
        );
        let both = input(&[("id", &id), ("append", "a"), ("content", "b")]);
        failed(
            calls.call("c9", "change_artifact", both).await,
            "tool.bad_input",
        );
        failed(
            calls.change("c10", "nope", ("append", "b")).await,
            "not_found",
        );
        assert_eq!(calls.text(&id).await.len(), ARTIFACT_LIMIT);

        store.fail(Some(HostError::new("sql_error", "The disk is full.")));
        failed(
            calls.change("c11", &id, ("content", "x")).await,
            "sql_error",
        );
        store.fail(None);
        let made = made(&calls.change("c11", &id, ("content", "x")).await);
        assert_eq!(made.version, 2);
    });
}

/// kept.read
#[test]
fn a_long_text_is_read_a_part_at_a_time() {
    let (_, calls) = calls();
    block_on(async {
        let text: String = (1..=1_000).map(|n| format!("Line number {n}\n")).collect();
        let id = made(&calls.make("c1", "Lines", &text).await).id;
        let read = async |fields: &[(&str, Value)]| {
            let mut all = vec![("id", Value::from(id.as_str()))];
            all.extend(fields.iter().cloned());
            calls.call("r", "read_artifact", Value::object(all)).await
        };
        let first = read(&[]).await.output;
        let (head, body) = first.split_once("\n\n").expect("a head and the text");
        assert!(body.len() <= READ_LIMIT && body.len() > READ_LIMIT - 30);
        assert!(body.ends_with('\n'), "whole lines");
        let (to, all) = (body.len(), text.len());
        let want =
            format!("Lines, version 1, 0 to {to} of {all}. Not all of it: read on with from {to}.");
        assert_eq!(head, want);
        // Read on to its end, nothing is missing or there twice.
        let mut whole = body.to_owned();
        while whole.len() < all {
            let next = read(&[("from", Value::from(whole.len() as u64))]).await;
            let (_, more) = next.output.split_once("\n\n").expect("the next part");
            whole.push_str(more);
        }
        assert_eq!(whole, text);
        // A number in quotes is one too.
        let last = read(&[("from", "10880".into()), ("version", 1_u64.into())]).await;
        assert!(!last.failed(), "{}", last.output);
        let end = read(&[("from", Value::from(all as u64))]).await;
        assert!(end.failed(), "{}", end.output);
        let huge = read(&[("version", (1_u64 << 40).into())]).await;
        assert!(huge.failed(), "{}", huge.output);
        assert!(read(&[("version", 2_u64.into())]).await.failed());
        assert!(read(&[("version", "two".into())]).await.failed());

        // One line over the limit is cut between letters, and says so.
        let wide = "\u{5e9}".repeat(READ_LIMIT);
        let changed = calls.change("c2", &id, ("content", &wide)).await;
        assert_eq!(made(&changed).version, 2);
        let first = read(&[]).await.output;
        assert_eq!(first.matches('\u{5e9}').count(), READ_LIMIT / 2);
        assert!(first.contains("read on with from 8000."), "{first}");
        let rest = read(&[("from", 8_000_u64.into())]).await.output;
        assert_eq!(rest.matches('\u{5e9}').count(), READ_LIMIT / 2);
        assert!(!rest.contains("Not all"), "{}", &rest[..80]);
    });
}

/// Another window writes between each reading and the write made from it.
struct Raced {
    kept: MemoryArtifacts,
    times: Cell<u32>,
}

impl ArtifactStore for Raced {
    fn all(&self) -> HostFuture<Vec<ListedArtifact>> {
        self.kept.all()
    }
    fn rename(&self, id: &str, title: &str) -> HostFuture<()> {
        self.kept.rename(id, title)
    }
    fn trash(&self, id: &str, trashed: bool) -> HostFuture<()> {
        self.kept.trash(id, trashed)
    }
    fn delete(&self, id: &str) -> HostFuture<()> {
        self.kept.delete(id)
    }
    fn get(&self, id: &str) -> HostFuture<Option<KeptArtifact>> {
        self.kept.get(id)
    }
    fn read(&self, id: &str, version: u32) -> HostFuture<Option<(KeptVersion, String)>> {
        self.kept.read(id, version)
    }
    fn versions(&self, id: &str) -> HostFuture<Vec<KeptVersion>> {
        self.kept.versions(id)
    }
    fn written(&self, call: &str) -> HostFuture<Option<(KeptArtifact, u32)>> {
        self.kept.written(call)
    }
    fn make(&self, artifact: KeptArtifact, write: ArtifactWrite) -> HostFuture<()> {
        self.kept.make(artifact, write)
    }
    fn write(&self, write: ArtifactWrite) -> HostFuture<()> {
        if self.times.get() > 0 {
            self.times.set(self.times.get() - 1);
            let mut theirs = write.clone();
            theirs.body = format!("Theirs {}\n", write.write);
            theirs.call = None;
            let written = self.kept.write(theirs).now_or_never();
            written.expect("at once").expect("theirs is first");
        }
        self.kept.write(write)
    }
}

/// kept.two-windows
#[test]
fn a_write_made_meanwhile_is_read_before_ours() {
    let store = Rc::new(Raced {
        kept: MemoryArtifacts::default(),
        times: Cell::new(1),
    });
    let calls = Calls::new(store.clone(), "s1");
    block_on(async {
        let id = made(&calls.make("c1", "Plan", "Ours\n").await).id;
        let added = calls.change("c2", &id, ("append", "Added\n")).await;
        assert_eq!(made(&added).version, 3);
        assert_eq!(calls.text(&id).await, "Theirs 2\nAdded\n");
        // It does not go on for ever.
        store.times.set(100);
        assert!(calls.change("c3", &id, ("append", "x")).await.failed());
        assert!(store.times.get() >= 97);
    });
}

/// kept.reach
#[test]
fn a_session_reaches_its_own_and_what_it_was_forked_from() {
    let host = ScriptedHost::new();
    host.script(ScriptedReply::text("Hello."));
    let store = Rc::new(MemoryArtifacts::default());
    block_on(async {
        let new = || NewSession {
            preset: "test".into(),
            ..Default::default()
        };
        let session = host.create(new()).await.expect("a session");
        let other = host.create(new()).await.expect("another");
        host.send(&session, vec![Block::text("Hi")])
            .await
            .expect("send");
        host.finish();
        let turn = {
            use futures::StreamExt as _;
            let updates = host.subscribe(&session, 0).await.expect("a log");
            let mut thread = conversation_model::Thread::for_session(session.clone());
            let batch = updates.ready_chunks(1_000).next().await.expect("events");
            batch.iter().for_each(|update| thread.apply(update));
            thread.turns()[0].ids[0].clone()
        };
        let fork = |from| host.fork(from, ForkAt::After(turn.clone()), ForkReason::Edit);
        let child = fork(&session).await.expect("a fork");
        host.archive(&session, true).await.expect("archived");

        let reach = forks_reach(Rc::new(host.clone()));
        let of = |session: &conversation_model::schema::SessionId| Calls {
            artifacts: Artifacts::new(store.clone(), reach.clone()),
            session: session.clone(),
            turn: None,
        };
        let id = made(&of(&session).make("c1", "Plan", "One\n").await).id;
        let changed = of(&child).change("c2", &id, ("append", "Two\n")).await;
        assert_eq!(made(&changed).version, 2);
        let refused = of(&other).change("c3", &id, ("append", "x")).await;
        assert!(refused.failed(), "{}", refused.output);
        let id = Value::object([("id", Value::from(id.as_str()))]);
        assert!(of(&other).call("c4", "read_artifact", id).await.failed());
    });
}

#[test]
fn the_tools_are_few_words_and_ask_for_nothing() {
    let (_, calls) = calls();
    let mut letters = 0;
    for tool in calls.artifacts.tools() {
        let spec = tool.spec();
        assert!(spec.effects.is_empty(), "{}", spec.name);
        letters += spec.name.len()
            + spec.description.len()
            + conversation_model::pretty(&spec.input_schema)
                .split_whitespace()
                .map(str::len)
                .sum::<usize>();
    }
    // About 300 tokens: a model on this computer reads them every time.
    assert!(letters < 1_200, "{letters}");
    for kind in ArtifactKind::ALL {
        assert_eq!(ArtifactKind::from_id(kind.id()), Some(kind));
    }
}

/// kept.by-hand
#[test]
fn a_change_by_hand_is_one_version_and_outlives_the_models_next() {
    let (_, calls) = calls();
    block_on(async {
        let id = made(&calls.make("c1", "Plan", "Hall: 30\nBand: 20\n").await).id;
        let save = |writes, mine, text: &str| calls.artifacts.save(&id, writes, mine, text.into());
        let first = save(1, None, "Hall: 35\nBand: 20\n").await.expect("kept");
        assert_eq!((first.latest, first.writes), (2, 2));
        // More of the same writing is the same version; nothing new is none.
        let text = "Hall: 40\nBand: 20\n";
        let more = save(2, Some(2), text).await.expect("kept");
        assert_eq!((more.latest, more.writes), (2, 3));
        assert_eq!(save(3, Some(2), text).await, Ok(more));

        // The model may change a part. All of it, only once it has read it.
        let whole = calls.change("c2", &id, ("content", "Hall: 30\n")).await;
        assert!(
            whole.failed() && whole.output.contains("read_artifact"),
            "{}",
            whole.output
        );
        assert_eq!(calls.text(&id).await, text);
        let part = calls.edit("c3", &id, &[("Band: 20", "Band: 25")]).await;
        assert_eq!(made(&part).version, 3);
        assert_eq!(calls.text(&id).await, "Hall: 40\nBand: 25\n");

        // Written from the older text: refused, and nothing is lost.
        let late = save(3, Some(2), "Hall: 50\nBand: 20\n").await;
        assert_eq!(late.expect_err("refused").code, CHANGED);
        assert_eq!(calls.text(&id).await, "Hall: 40\nBand: 25\n");
        let mine = save(4, None, "Hall: 50\nBand: 20\n").await.expect("kept");
        assert_eq!(mine.latest, 4);
        calls
            .call("c4", "read_artifact", input(&[("id", &id)]))
            .await;
        let whole = calls.change("c5", &id, ("content", "Hall: 50\n")).await;
        assert_eq!(made(&whole).version, 5);

        assert!(save(6, None, " \n").await.is_err(), "it has some text");
        let long = "a".repeat(ARTIFACT_LIMIT + 1);
        assert!(save(6, None, &long).await.is_err());
    });
}

/// kept.by-hand-unread
#[test]
fn a_whole_new_text_needs_all_of_the_persons_read_first() {
    let (_, calls) = calls();
    block_on(async {
        let long = "A line of the plan.\n".repeat(900);
        let id = made(&calls.make("c1", "Plan", &long).await).id;
        let mine = format!("{long}MINE\nend\n");
        let kept = calls.artifacts.save(&id, 1, None, mine).await;
        assert_eq!(kept.expect("kept").latest, 2);
        let read = async |n: &str, from: usize| {
            let id = Value::from(id.as_str());
            let input = Value::object([("id", id), ("from", Value::from(from as i64))]);
            calls.call(n, "read_artifact", input).await
        };
        let replace = async |n: &str| calls.change(n, &id, ("content", "All new.")).await;
        // A small change of its own does not count, nor a part, nor the end.
        let edit = calls.edit("c2", &id, &[("end", "The end")]).await;
        assert_eq!(made(&edit).version, 3);
        assert!(replace("c3").await.failed(), "not read");
        assert!(read("c4", 90_000).await.failed());
        assert!(!read("c5", 0).await.failed());
        assert!(!read("c6", 16_000).await.failed(), "past a part");
        assert!(replace("c7").await.failed(), "not all of it");
        assert!(calls.text(&id).await.contains("MINE"));
        for (n, from) in [("c8", 7_900), ("c9", 15_800)] {
            assert!(!read(n, from).await.failed());
        }
        assert_eq!(made(&replace("c10").await).version, 4);
    });
}
