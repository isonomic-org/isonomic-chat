// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A store that takes its time and loses answers, behind the desk, as a
//! database over a connection does.

use crate::steps::input;
use conversation_host::kept::{
    ArtifactStore, ArtifactWrite, Artifacts, KeptArtifact, KeptVersion, ListedArtifact,
};
use conversation_host::{
    ConversationHost, HostChannel, HostError, HostFuture, MemoryArtifacts, NewSession,
    ScriptedHost, ScriptedReply, ScriptedTool, SessionTools,
};
use conversation_model::schema::Block;
use futures::executor::block_on;
use futures::{FutureExt as _, StreamExt as _};
use std::cell::Cell;
use std::rc::Rc;
use std::task::Poll;

/// Every answer comes a step later. After `lose` writes were kept without
/// an answer, the connection is away for a long while, and then the
/// database is not up yet: `away` requests in all.
#[derive(Default)]
struct Lossy {
    kept: MemoryArtifacts,
    lose: Cell<u32>,
    away: Cell<u32>,
}

impl Lossy {
    fn later<T: 'static>(&self, answer: HostFuture<T>) -> HostFuture<T> {
        let left = self.away.get();
        self.away.set(left.saturating_sub(1));
        let gone = match left {
            0 => None,
            1..=3 => Some("internal"),
            _ => Some("disconnected"),
        };
        async move {
            let mut asked = false;
            futures::future::poll_fn(|cx| {
                if std::mem::replace(&mut asked, true) {
                    return Poll::Ready(());
                }
                cx.waker().wake_by_ref();
                Poll::Pending
            })
            .await;
            match gone {
                Some(code) => Err(HostError::new(code, "Away.")),
                None => answer.await,
            }
        }
        .boxed_local()
    }

    fn wrote(&self, kept: HostFuture<()>) -> HostFuture<()> {
        if self.lose.get() > 0 {
            self.lose.set(self.lose.get() - 1);
            self.away.set(20);
        }
        self.later(kept)
    }
}

impl ArtifactStore for Lossy {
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
        self.later(self.kept.get(id))
    }
    fn read(&self, id: &str, version: u32) -> HostFuture<Option<(KeptVersion, String)>> {
        self.later(self.kept.read(id, version))
    }
    fn versions(&self, id: &str) -> HostFuture<Vec<KeptVersion>> {
        self.later(self.kept.versions(id))
    }
    fn written(&self, call: &str) -> HostFuture<Option<(KeptArtifact, u32)>> {
        self.later(self.kept.written(call))
    }
    fn make(&self, artifact: KeptArtifact, write: ArtifactWrite) -> HostFuture<()> {
        self.wrote(self.kept.make(artifact, write))
    }
    fn write(&self, write: ArtifactWrite) -> HostFuture<()> {
        self.wrote(self.kept.write(write))
    }
}

/// Play one reply that makes `calls`, with the tools on `store`, and give
/// back how each ended.
fn play(host: &ScriptedHost, store: &Rc<Lossy>, calls: Vec<ScriptedTool>) -> Vec<(bool, String)> {
    let reply = calls
        .into_iter()
        .fold(ScriptedReply::text("Done."), ScriptedReply::with_tool);
    host.script(reply);
    let shared: Rc<dyn ConversationHost> = Rc::new(host.clone());
    let at_once = Rc::new(|_| futures::future::ready(()).boxed_local());
    let channel = Rc::new(HostChannel(shared.clone()));
    let (desk, work) = SessionTools::new(shared, channel, at_once);
    let none = |_, _| futures::future::ready(Ok(false)).boxed_local();
    desk.add_tools(Artifacts::new(store.clone(), Rc::new(none)).tools());
    let host = host.clone();
    block_on(async move {
        let mut work = work.fuse();
        let play = async {
            let new = NewSession {
                preset: "test".into(),
                ..Default::default()
            };
            let session = host.create(new).await.expect("a session");
            let send = host.send(&session, vec![Block::text("Go on")]);
            desk.first(&session, send).await.expect("sent");
            for _ in 0..500 {
                host.finish();
                let mut waited = false;
                futures::future::poll_fn(|cx| {
                    if std::mem::replace(&mut waited, true) {
                        return Poll::Ready(());
                    }
                    cx.waker().wake_by_ref();
                    Poll::Pending
                })
                .await;
            }
            let updates = host.subscribe(&session, 0).await.expect("a log");
            let mut thread = conversation_model::Thread::for_session(session);
            let batch = updates.ready_chunks(1_000).next().await.expect("events");
            batch.iter().for_each(|update| thread.apply(update));
            let turn = thread.turns().last().expect("a turn");
            let ended = turn.tools.iter();
            ended
                .map(|c| (c.failed() || c.outcome.is_none(), c.output.clone()))
                .collect()
        }
        .fuse();
        futures::pin_mut!(play);
        futures::select! {
            ended = play => ended,
            () = work => panic!("the desk stopped"),
        }
    })
}

fn call(name: &str, fields: &[(&str, &str)]) -> ScriptedTool {
    ScriptedTool::ask_tool(name, input(fields))
}

fn make() -> ScriptedTool {
    let fields = [("title", "Plan"), ("kind", "document"), ("content", "0\n")];
    call("make_artifact", &fields)
}

/// kept.lost-answer
#[test]
fn a_write_whose_answer_was_lost_is_made_once_and_told_as_made() {
    let (host, store) = (ScriptedHost::new(), Rc::new(Lossy::default()));
    store.lose.set(1);
    let ended = play(&host, &store, vec![make()]);
    assert_eq!(ended.len(), 1);
    assert!(
        !ended[0].0 && ended[0].1.contains("version: 1"),
        "{ended:?}"
    );
    assert_eq!(store.kept.ids().len(), 1);
    assert_eq!((store.lose.get(), store.away.get()), (0, 0), "it was lost");
}

/// kept.one-step
#[test]
fn many_changes_in_one_step_are_all_made_in_order() {
    let store = Rc::new(Lossy::default());
    let none = |_, _| futures::future::ready(Ok(false)).boxed_local();
    let calls = crate::steps::Calls {
        artifacts: Artifacts::new(store.clone(), Rc::new(none)),
        session: conversation_model::schema::SessionId::new("s1"),
        turn: None,
    };
    block_on(async {
        let made = calls.make("c0", "Plan", "0\n").await;
        let id = crate::steps::made(&made).id;
        let lines: Vec<String> = (1..=6).map(|n| format!("{n}\n")).collect();
        let names: Vec<String> = (1..=6).map(|n| format!("c{n}")).collect();
        let all = names.iter().zip(&lines);
        let all = all.map(|(name, line)| calls.change(name, &id, ("append", line)));
        for call in futures::future::join_all(all).await {
            assert!(!call.failed(), "{}", call.output);
        }
        assert_eq!(calls.text(&id).await, "0\n1\n2\n3\n4\n5\n6\n");
    });
}

/// kept.by-hand-lost
#[test]
fn a_change_by_hand_whose_answer_was_lost_is_gone_on_from() {
    let store = Rc::new(Lossy::default());
    let none = |_, _| futures::future::ready(Ok(false)).boxed_local();
    let artifacts = Artifacts::new(store.clone(), Rc::new(none));
    let calls = crate::steps::Calls {
        artifacts: artifacts.clone(),
        session: conversation_model::schema::SessionId::new("s1"),
        turn: None,
    };
    block_on(async {
        let made = calls.make("c0", "Plan", "0\n").await;
        let id = crate::steps::made(&made).id;
        store.lose.set(1);
        let lost = artifacts.save(&id, 1, None, "0\n1\n".into()).await;
        assert!(lost.is_err(), "{lost:?}");
        store.away.set(0);
        // More was written since: not a change by someone else.
        let kept = artifacts.save(&id, 1, None, "0\n1\n2\n".into()).await;
        let kept = kept.expect("kept");
        assert_eq!((kept.latest, kept.writes), (2, 3), "one version");
        assert_eq!(calls.text(&id).await, "0\n1\n2\n");
    });
}
