// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Refusals that come after the view loaded something else: a send or a
//! fork refused once another load began is not shown on what it put up,
//! just as a late success is not.

extern crate ui as gpui;

use conversation_host::{
    ConversationHost, ForkAt, HostError, HostFuture, NewSession, ScriptedHost, ScriptedReply,
    SessionEntry, SessionQuery, UpdateStream,
};
use conversation_model::schema::{
    ApprovalId, Block, Decision, ForkReason, QuestionId, Remember, Seq, SessionId,
};
use conversation_model::{Availability, ModelCatalog, Reply, TurnState};
use conversation_ui::{ConversationCopy, ConversationEvent, ConversationView};
use futures::channel::oneshot;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;
use ui::{Entity, TestAppContext};

type Events = Rc<RefCell<Vec<ConversationEvent>>>;

/// The scripted host, but while `hold` is set its sends and forks are
/// refused, and the refusal arrives only at [`Late::release`].
#[derive(Clone, Default)]
struct Late {
    host: ScriptedHost,
    hold: Rc<Cell<bool>>,
    gates: Rc<RefCell<Vec<oneshot::Sender<()>>>>,
}

impl Late {
    fn refused<T: 'static>(&self) -> HostFuture<T> {
        let (send, receive) = oneshot::channel();
        self.gates.borrow_mut().push(send);
        Box::pin(async move {
            let _ = receive.await;
            Err(HostError::new("refused", "Too late."))
        })
    }

    fn release(&self) {
        for gate in self.gates.borrow_mut().drain(..) {
            let _ = gate.send(());
        }
    }
}

impl ConversationHost for Late {
    fn create(&self, request: NewSession) -> HostFuture<SessionId> {
        self.host.create(request)
    }
    fn send(&self, session: &SessionId, content: Vec<Block>) -> HostFuture<()> {
        if self.hold.get() {
            return self.refused();
        }
        self.host.send(session, content)
    }
    fn resume(&self, session: &SessionId) -> HostFuture<()> {
        self.host.resume(session)
    }
    fn cancel(&self, session: &SessionId) -> HostFuture<()> {
        self.host.cancel(session)
    }
    fn rename(&self, session: &SessionId, title: String) -> HostFuture<()> {
        self.host.rename(session, title)
    }
    fn list(&self, query: SessionQuery) -> HostFuture<Vec<SessionEntry>> {
        self.host.list(query)
    }
    fn fork(&self, session: &SessionId, at: ForkAt, reason: ForkReason) -> HostFuture<SessionId> {
        if self.hold.get() {
            return self.refused();
        }
        self.host.fork(session, at, reason)
    }
    fn archive(&self, session: &SessionId, archived: bool) -> HostFuture<()> {
        self.host.archive(session, archived)
    }
    fn models(&self) -> HostFuture<ModelCatalog> {
        self.host.models()
    }
    fn availability(&self, model: &str) -> HostFuture<Availability> {
        self.host.availability(model)
    }
    fn decide(&self, s: &SessionId, a: &ApprovalId, d: Decision) -> HostFuture<()> {
        self.host.decide(s, a, d)
    }
    fn decide_remembering(
        &self,
        s: &SessionId,
        a: &ApprovalId,
        d: Decision,
        remember: Option<Remember>,
    ) -> HostFuture<()> {
        self.host.decide_remembering(s, a, d, remember)
    }
    fn answer(&self, s: &SessionId, q: &QuestionId, reply: Reply) -> HostFuture<()> {
        self.host.answer(s, q, reply)
    }
    fn subscribe(&self, session: &SessionId, from_seq: Seq) -> HostFuture<UpdateStream> {
        self.host.subscribe(session, from_seq)
    }
}

fn view(
    cx: &mut TestAppContext,
    late: &Late,
    session: Option<SessionId>,
) -> Entity<ConversationView> {
    let shared: Rc<dyn ConversationHost> = Rc::new(late.clone());
    let (view, _) = cx.add_window_view(|window, cx| match session {
        Some(session) => {
            ConversationView::open(shared, session, ConversationCopy::default(), window, cx)
        }
        None => ConversationView::new(shared, "test", ConversationCopy::default(), window, cx),
    });
    cx.run_until_parked();
    view
}

fn listen(cx: &mut TestAppContext, view: &Entity<ConversationView>) -> Events {
    let events: Events = Rc::default();
    let log = events.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ConversationEvent, _| {
            log.borrow_mut().push(event.clone())
        })
        .detach()
    });
    events
}

fn act(
    cx: &mut TestAppContext,
    view: &Entity<ConversationView>,
    f: impl FnOnce(&mut ConversationView, &mut ui::Context<ConversationView>),
) {
    cx.update(|cx| view.update(cx, f));
    cx.run_until_parked();
}

/// A view with "Name a fruit" answered "Apple." and then, as a second
/// version, "Pear.", which shows.
fn two_versions(cx: &mut TestAppContext) -> (Late, Entity<ConversationView>) {
    cx.update(ui::init);
    let late = Late::default();
    let view = view(cx, &late, None);
    late.host.script(ScriptedReply::text("Apple."));
    act(cx, &view, |view, cx| view.send("Name a fruit".into(), cx));
    late.host.finish();
    cx.run_until_parked();
    late.host.script(ScriptedReply::text("Pear."));
    act(cx, &view, |view, cx| view.regenerate(0, cx));
    late.host.finish();
    cx.run_until_parked();
    (late, view)
}

fn reported(events: &Events) -> bool {
    events
        .borrow()
        .iter()
        .any(|e| matches!(e, ConversationEvent::HostError(_)))
}

fn last(cx: &mut TestAppContext, view: &Entity<ConversationView>) -> Option<(String, TurnState)> {
    cx.update(|cx| {
        let view = view.read(cx);
        let thread = view.thread();
        thread.turns().last().map(|t| (t.reply(), t.state.clone()))
    })
}

#[ui::test]
fn a_send_refused_after_another_load_began_is_not_shown_on_it(cx: &mut TestAppContext) {
    let (late, _) = two_versions(cx);
    let root = late.host.sessions()[0].clone();
    // Opening the first session fails on a stalled log; a send goes out
    // from the empty view meanwhile.
    late.host.stall(&root);
    let opened = view(cx, &late, Some(root.clone()));
    cx.executor().advance_clock(Duration::from_secs(11));
    cx.run_until_parked();
    assert!(cx.update(|cx| opened.read(cx).load_failed()));
    let events = listen(cx, &opened);
    late.hold.set(true);
    act(cx, &opened, |view, cx| view.send("Hello?".into(), cx));
    cx.update(|cx| assert_eq!(opened.read(cx).pending_requests(), 1));
    // Try again loads the session; then the send's refusal lands.
    late.host.unstall(&root);
    act(cx, &opened, |view, cx| view.retry_load(cx));
    let loaded = last(cx, &opened);
    assert!(matches!(&loaded, Some((reply, _)) if !reply.is_empty()));
    late.release();
    cx.run_until_parked();
    assert!(!reported(&events), "a late refusal reports nothing");
    assert_eq!(last(cx, &opened), loaded);
    cx.update(|cx| assert_eq!(opened.read(cx).pending_requests(), 0));
}

#[ui::test]
fn a_fork_refused_after_another_version_was_picked_is_not_shown_on_it(cx: &mut TestAppContext) {
    let (late, view) = two_versions(cx);
    let events = listen(cx, &view);
    late.hold.set(true);
    act(cx, &view, |view, cx| view.regenerate(0, cx));
    cx.update(|cx| assert_eq!(view.read(cx).pending_requests(), 1));
    // The first version is picked while the fork is on its way.
    act(cx, &view, |view, cx| view.show_version(0, 0, cx));
    let shown = last(cx, &view);
    assert_eq!(shown, Some(("Apple.".to_owned(), TurnState::Done)));
    late.release();
    cx.run_until_parked();
    assert!(!reported(&events), "a late refusal reports nothing");
    assert_eq!(last(cx, &view), shown);
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.versions(0), Some((2, 0)));
        assert_eq!(view.pending_requests(), 0);
    });
}
