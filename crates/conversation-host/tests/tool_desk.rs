// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The desk's order on the wire, on a channel that answers when told to:
//! what waits for the tools goes after them, a stop goes behind the message
//! it stops, and nothing waits for a desk that is gone.

use conversation_host::{
    AppTool, ClientChannel, ClientOutcome, ConversationHost, HostError, HostFuture, ScriptedHost,
    SessionTools, ToolsEvent,
};
use conversation_model::ToolUse;
use conversation_model::schema::ask::{ASK_SPECS, ask_tool_spec};
use conversation_model::schema::{CallId, SessionId, ToolSpec};
use futures::channel::oneshot;
use futures::future::LocalBoxFuture;
use futures::{FutureExt as _, StreamExt as _, poll};
use std::cell::RefCell;
use std::rc::Rc;

type Answer = oneshot::Sender<Result<(), HostError>>;

/// Holds each registration until the test answers it.
#[derive(Clone, Default)]
struct Held {
    offered: Rc<RefCell<Vec<usize>>>,
    waiting: Rc<RefCell<Vec<Answer>>>,
    sent: Rc<RefCell<Vec<&'static str>>>,
}

impl Held {
    fn answer(&self, answer: Result<(), HostError>) {
        let _ = self.waiting.borrow_mut().remove(0).send(answer);
    }

    fn request(&self, name: &'static str) -> HostFuture<()> {
        let sent = self.sent.clone();
        async move {
            sent.borrow_mut().push(name);
            Ok(())
        }
        .boxed_local()
    }
}

impl ClientChannel for Held {
    fn register(&self, _: &SessionId, specs: Vec<ToolSpec>) -> HostFuture<()> {
        self.offered.borrow_mut().push(specs.len());
        let (send, receive) = oneshot::channel();
        self.waiting.borrow_mut().push(send);
        async move { receive.await.unwrap_or(Ok(())) }.boxed_local()
    }

    fn result(&self, _: &SessionId, _: &CallId, _: ClientOutcome) -> HostFuture<()> {
        futures::future::ready(Ok(())).boxed_local()
    }
}

fn desk(held: &Held) -> (SessionTools, LocalBoxFuture<'static, ()>) {
    let host: Rc<dyn ConversationHost> = Rc::new(ScriptedHost::new());
    let never = Rc::new(|_| futures::future::pending().boxed_local());
    let (desk, work) = SessionTools::new(host, Rc::new(held.clone()), never);
    desk.set_asks(vec![ask_tool_spec(&ASK_SPECS[0])]);
    (desk, work)
}

#[test]
fn a_stop_goes_behind_the_message_that_waits_for_the_tools() {
    futures::executor::block_on(async {
        let held = Held::default();
        let (desk, mut work) = desk(&held);
        let session = SessionId::new("ses_1");
        // Not opened before: the message opens it.
        let mut send = desk.first(&session, held.request("send"));
        let mut stop = desk.behind(&session, held.request("stop"));
        assert!(poll!(&mut work).is_pending());
        assert!(poll!(&mut send).is_pending() && poll!(&mut stop).is_pending());
        assert!(held.sent.borrow().is_empty());
        held.answer(Ok(()));
        assert!(poll!(&mut work).is_pending());
        assert!(poll!(&mut send).is_ready() && poll!(&mut stop).is_ready());
        assert_eq!(*held.sent.borrow(), ["send", "stop"]);
        // With nothing waiting, a stop goes at once.
        assert!(poll!(desk.behind(&session, held.request("stop"))).is_ready());
    });
}

#[test]
fn nothing_waits_for_a_desk_whose_work_was_dropped() {
    futures::executor::block_on(async {
        let held = Held::default();
        let (desk, mut work) = desk(&held);
        let session = SessionId::new("ses_1");
        let mut send = desk.first(&session, held.request("send"));
        assert!(poll!(&mut work).is_pending());
        assert!(poll!(&mut send).is_pending());
        drop(work);
        assert!(poll!(&mut send).is_ready());
        assert!(poll!(desk.first(&session, held.request("next"))).is_ready());
        assert_eq!(*held.sent.borrow(), ["send", "next"]);
    });
}

#[test]
fn tools_refused_for_good_are_told_once_and_hold_nothing_back() {
    futures::executor::block_on(async {
        let held = Held::default();
        let (desk, mut work) = desk(&held);
        let mut events = desk.events();
        let session = SessionId::new("ses_1");
        for _ in 0..2 {
            let mut send = desk.first(&session, held.request("send"));
            assert!(poll!(&mut work).is_pending());
            held.answer(Err(HostError::new("bad_request", "No.")));
            assert!(poll!(&mut work).is_pending());
            assert!(poll!(&mut send).is_ready());
        }
        assert_eq!(*held.sent.borrow(), ["send", "send"]);
        let told = events.next().now_or_never().flatten();
        assert!(matches!(told, Some(ToolsEvent::Refused { .. })));
        assert!(events.next().now_or_never().is_none());
    });
}

#[test]
fn a_session_at_rest_holds_no_stream_until_it_is_opened_again() {
    futures::executor::block_on(async {
        let held = Held::default();
        let host = Rc::new(ScriptedHost::new());
        let session = host
            .create(conversation_host::NewSession::default())
            .await
            .expect("a session");
        let never = Rc::new(|_| futures::future::pending().boxed_local());
        let shared: Rc<dyn ConversationHost> = host.clone();
        let (desk, mut work) = SessionTools::new(shared, Rc::new(held.clone()), never);
        desk.add_tools([Rc::new(Idle) as Rc<dyn AppTool>]);
        desk.open(&session);
        assert!(poll!(&mut work).is_pending());
        held.answer(Ok(()));
        assert!(poll!(&mut work).is_pending());
        assert_eq!(host.following(), 1, "the desk reads the open session");
        desk.rest(&session);
        assert!(poll!(&mut work).is_pending());
        assert_eq!(host.following(), 0, "nothing is read at rest");
        desk.open(&session);
        assert!(poll!(&mut work).is_pending());
        assert_eq!(host.following(), 1, "opened again, it is read again");
    });
}

#[test]
fn a_session_rests_while_its_tools_are_still_being_offered() {
    futures::executor::block_on(async {
        let held = Held::default();
        let host = Rc::new(ScriptedHost::new());
        let session = host
            .create(conversation_host::NewSession::default())
            .await
            .expect("a session");
        let never = Rc::new(|_| futures::future::pending().boxed_local());
        let shared: Rc<dyn ConversationHost> = host.clone();
        let (desk, mut work) = SessionTools::new(shared, Rc::new(held.clone()), never);
        desk.add_tools([Rc::new(Idle) as Rc<dyn AppTool>]);
        desk.open(&session);
        assert!(poll!(&mut work).is_pending());
        assert!(desk.may_rest(&session), "nothing waits on the offer");
        desk.rest(&session);
        held.answer(Ok(()));
        assert!(poll!(&mut work).is_pending());
        assert_eq!(host.following(), 0, "the offer's answer reads nothing");
        desk.open(&session);
        assert!(poll!(&mut work).is_pending());
        assert_eq!(host.following(), 1, "opened again, it is read again");
    });
}

/// A tool of the app's own that is never called.
struct Idle;

impl AppTool for Idle {
    fn available(&self, session: &SessionId) -> LocalBoxFuture<'static, bool> {
        futures::future::ready(session.as_str() != "no_files").boxed_local()
    }

    fn spec(&self) -> ToolSpec {
        ask_tool_spec(&ASK_SPECS[0])
    }

    fn run(&self, _: &SessionId, _: &ToolUse) -> LocalBoxFuture<'static, ClientOutcome> {
        futures::future::pending().boxed_local()
    }
}

#[test]
fn a_missing_resource_hides_only_its_tool_in_that_session() {
    let held = Held::default();
    let (desk, _work) = desk(&held);
    desk.add_tools([Rc::new(Idle) as Rc<dyn AppTool>]);
    desk.open(&SessionId::new("no_files"));
    desk.open(&SessionId::new("with_files"));
    assert_eq!(*held.offered.borrow(), [1, 2]);
}

#[test]
fn the_project_reader_needs_kept_files_in_this_sessions_project() {
    use conversation_host::library::{Library, LibraryFile, LibraryStore, MemoryLibrary};
    use conversation_model::schema::BlobId;

    let store = Rc::new(MemoryLibrary::default());
    let library = Library::new(
        store.clone(),
        Rc::new(|id| {
            let project = (id.as_str() != "outside").then(|| id.as_str().to_owned());
            futures::future::ready(Ok(project)).boxed_local()
        }),
    );
    let held = Held::default();
    let (desk, _work) = desk(&held);
    desk.add_tools([library.reader("read_project_file", "Read a project file")]);
    let file = LibraryFile {
        file: BlobId::new("csv"),
        name: "data.csv".into(),
        media_type: "text/csv".into(),
        bytes: 2,
        text_bytes: 2,
        cut: None,
    };
    futures::executor::block_on(store.add("kept", &file, "id")).unwrap();
    for session in ["outside", "empty", "kept"] {
        desk.open(&SessionId::new(session));
    }
    // The question tool stays available everywhere.
    assert_eq!(*held.offered.borrow(), [1, 1, 2]);
}
