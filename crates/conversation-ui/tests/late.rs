// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Answers that come after the view loaded something else: a send, a fork,
//! a continue, a decision or a reply refused once another load began is
//! not shown on what it put up, just as a late success is not; and a
//! session created once another load began is not sent to: it is archived
//! and the message goes back to the composer, with a notice.

extern crate ui as gpui;

use conversation_host::{
    ConversationHost, ForkAt, HostError, HostFuture, NewSession, ScriptedHost, ScriptedReply,
    ScriptedTool, SessionEntry, SessionHead, SessionQuery, UpdateStream,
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

/// The scripted host, but while `hold` is set its sends, forks,
/// continues, decisions and replies are refused, and while `hold_create`
/// is set a new session is made, and refused with `refuse_create`; any answer arrives only at
/// [`Late::release`]. With `no_stop`, a stop gets no answer. The sessions sent to are kept in `sent`.
#[derive(Clone, Default)]
struct Late {
    host: ScriptedHost,
    hold: Rc<Cell<bool>>,
    hold_create: Rc<Cell<bool>>,
    refuse_create: Rc<Cell<bool>>,
    no_stop: Rc<Cell<bool>>,
    closed_on_resume: Rc<Cell<bool>>,
    gates: Rc<RefCell<Vec<oneshot::Sender<()>>>>,
    sent: Rc<RefCell<Vec<SessionId>>>,
}

impl Late {
    fn refused<T: 'static>(&self) -> HostFuture<T> {
        let (send, receive) = oneshot::channel();
        self.gates.borrow_mut().push(send);
        Box::pin(async move {
            let _ = receive.await;
            Err(HostError::new("busy", "Too late."))
        })
    }

    fn after<T: 'static>(&self, answer: HostFuture<T>) -> HostFuture<T> {
        let (send, receive) = oneshot::channel();
        self.gates.borrow_mut().push(send);
        Box::pin(async move {
            let _ = receive.await;
            answer.await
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
        if self.refuse_create.get() {
            return self.refused();
        }
        let answer = self.host.create(request);
        if self.hold_create.get() {
            return self.after(answer);
        }
        answer
    }
    fn send(&self, session: &SessionId, content: Vec<Block>) -> HostFuture<()> {
        self.sent.borrow_mut().push(session.clone());
        if self.hold.get() {
            return self.refused();
        }
        self.host.send(session, content)
    }
    fn resume(&self, session: &SessionId) -> HostFuture<()> {
        if self.hold.get() {
            return self.refused();
        }
        if self.closed_on_resume.get() {
            return Box::pin(async { Err(HostError::new("session_failed", "private details")) });
        }
        self.host.resume(session)
    }
    fn cancel(&self, session: &SessionId) -> HostFuture<()> {
        if self.no_stop.get() {
            let error = HostError::new("timed_out", "No answer.");
            return Box::pin(async { Err(error) });
        }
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
        if self.hold.get() {
            return self.refused();
        }
        self.host.decide_remembering(s, a, d, remember)
    }
    fn answer(&self, s: &SessionId, q: &QuestionId, reply: Reply) -> HostFuture<()> {
        if self.hold.get() {
            return self.refused();
        }
        self.host.answer(s, q, reply)
    }
    fn head(&self, session: &SessionId) -> HostFuture<SessionHead> {
        self.host.head(session)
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
    versions_then(cx, ScriptedReply::text("Pear."))
}

/// A view with "Name a fruit" answered "Apple." and then, as a second
/// version that shows, `second` as far as it goes without the person.
fn versions_then(
    cx: &mut TestAppContext,
    second: ScriptedReply,
) -> (Late, Entity<ConversationView>) {
    cx.update(ui::init);
    let late = Late::default();
    let view = view(cx, &late, None);
    late.host.script(ScriptedReply::text("Apple."));
    act(cx, &view, |view, cx| view.send("Name a fruit".into(), cx));
    late.host.finish();
    cx.run_until_parked();
    late.host.script(second);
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

#[path = "late/early_stop.rs"]
mod early_stop;
#[path = "late/returned.rs"]
mod returned;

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

#[cfg(feature = "test-support")]
#[ui::test]
fn a_session_created_after_another_load_began_is_not_sent_to(cx: &mut TestAppContext) {
    use conversation_ui::StatusButton;
    let (late, _) = two_versions(cx);
    let root = late.host.sessions()[0].clone();
    let fresh = view(cx, &late, None);
    let events = listen(cx, &fresh);
    let before = late.host.sessions();
    // The send's new session is made only once another session has loaded.
    late.hold_create.set(true);
    act(cx, &fresh, |view, cx| view.send("Hello?".into(), cx));
    act(cx, &fresh, |view, cx| view.load_now(root.clone(), cx));
    let loaded = last(cx, &fresh);
    assert!(matches!(&loaded, Some((reply, _)) if !reply.is_empty()));
    let shown = cx.update(|cx| fresh.read(cx).session());
    late.release();
    cx.run_until_parked();
    let made: Vec<SessionId> = late
        .host
        .sessions()
        .into_iter()
        .filter(|s| !before.contains(s))
        .collect();
    assert_eq!(made.len(), 1, "the create went through");
    // Nothing is sent to it, and it is archived, out of the list.
    assert!(!late.sent.borrow().contains(&made[0]));
    let listed = |archived| {
        futures::executor::block_on(late.list(SessionQuery {
            archived,
            ..SessionQuery::default()
        }))
        .unwrap()
        .iter()
        .any(|entry| entry.id == made[0])
    };
    assert!(!listed(false), "the empty session is not listed");
    assert!(listed(true), "it is archived");
    assert!(
        !events
            .borrow()
            .iter()
            .any(|e| matches!(e, ConversationEvent::SessionStarted(_)))
    );
    assert!(!reported(&events));
    assert_eq!(last(cx, &fresh), loaded);
    cx.update(|cx| {
        let fresh = fresh.read(cx);
        assert_eq!(fresh.session(), shown);
        assert_eq!(fresh.pending_requests(), 0);
        let copy = ConversationCopy::default();
        assert_eq!(fresh.notice(), Some(&copy.send_returned));
        assert_eq!(fresh.status_message(), Some(copy.send_returned));
    });
    // The words are back in the composer once it is drawn.
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(fresh.read(cx).composer_text(cx).as_ref(), "Hello?"));
    // Dismiss takes the notice away; the loaded session's bar is back.
    act(cx, &fresh, |view, cx| {
        assert!(view.status_button(StatusButton::Dismiss).is_some());
        view.dismiss_status(cx)
    });
    cx.update(|cx| assert_eq!(fresh.read(cx).notice(), None));
}

/// Ask with `f` while held, pick the first version, then let the refusal
/// land: the first version shows as it was and nothing is reported.
fn refused_after_the_first_was_picked(
    cx: &mut TestAppContext,
    late: &Late,
    view: &Entity<ConversationView>,
    f: impl FnOnce(&mut ConversationView, &mut ui::Context<ConversationView>),
) {
    let events = listen(cx, view);
    late.hold.set(true);
    act(cx, view, f);
    cx.update(|cx| assert_eq!(view.read(cx).pending_requests(), 1));
    act(cx, view, |view, cx| view.show_version(0, 0, cx));
    let shown = last(cx, view);
    assert_eq!(shown, Some(("Apple.".to_owned(), TurnState::Done)));
    late.release();
    cx.run_until_parked();
    late.hold.set(false);
    assert!(!reported(&events), "a late refusal reports nothing");
    assert_eq!(last(cx, view), shown);
    cx.update(|cx| assert_eq!(view.read(cx).pending_requests(), 0));
}

#[ui::test]
fn a_continue_refused_after_another_version_was_picked_is_not_shown_on_it(cx: &mut TestAppContext) {
    let (late, view) = versions_then(cx, ScriptedReply::text("Pear and plum.").cut_after(1));
    assert!(cx.update(|cx| view.read(cx).input_state().can_continue()));
    refused_after_the_first_was_picked(cx, &late, &view, |view, cx| view.resume(cx));
    // The cut version still offers to continue, and continues.
    act(cx, &view, |view, cx| view.show_version(0, 1, cx));
    assert!(cx.update(|cx| view.read(cx).input_state().can_continue()));
    act(cx, &view, |view, cx| view.resume(cx));
    late.host.finish();
    cx.run_until_parked();
    assert_eq!(
        last(cx, &view),
        Some(("Pear and plum.".to_owned(), TurnState::Done))
    );
}

/// One conversation answered "Apple.", then another whose reply to the
/// same prompt is `second`, as far as it goes without the person; the
/// second shows. Returns the first session too.
#[cfg(feature = "test-support")]
fn waiting_on(
    cx: &mut TestAppContext,
    second: ScriptedReply,
) -> (Late, Entity<ConversationView>, SessionId) {
    cx.update(ui::init);
    let late = Late::default();
    let first = view(cx, &late, None);
    late.host.script(ScriptedReply::text("Apple."));
    act(cx, &first, |view, cx| view.send("Name a fruit".into(), cx));
    late.host.finish();
    cx.run_until_parked();
    let other = cx.update(|cx| first.read(cx).session()).expect("a session");
    let view = view(cx, &late, None);
    late.host.script(second);
    act(cx, &view, |view, cx| view.send("Name a fruit".into(), cx));
    late.host.finish();
    cx.run_until_parked();
    (late, view, other)
}

/// Ask with `f` while held, load `other`, then let the refusal land:
/// `other` shows as it was and nothing is reported. Then the session
/// asked about loads again.
#[cfg(feature = "test-support")]
fn refused_after_another_loaded(
    cx: &mut TestAppContext,
    late: &Late,
    view: &Entity<ConversationView>,
    other: SessionId,
    f: impl FnOnce(&mut ConversationView, &mut ui::Context<ConversationView>),
) {
    let asked = cx.update(|cx| view.read(cx).session()).expect("a session");
    let events = listen(cx, view);
    late.hold.set(true);
    act(cx, view, f);
    cx.update(|cx| assert_eq!(view.read(cx).pending_requests(), 1));
    act(cx, view, |view, cx| view.load_now(other, cx));
    let shown = last(cx, view);
    assert_eq!(shown, Some(("Apple.".to_owned(), TurnState::Done)));
    late.release();
    cx.run_until_parked();
    late.hold.set(false);
    assert!(!reported(&events), "a late refusal reports nothing");
    assert_eq!(last(cx, view), shown);
    cx.update(|cx| assert_eq!(view.read(cx).pending_requests(), 0));
    act(cx, view, |view, cx| view.load_now(asked, cx));
}

#[cfg(feature = "test-support")]
fn waiting_approval(cx: &mut TestAppContext, view: &Entity<ConversationView>) -> ApprovalId {
    cx.update(|cx| {
        let view = view.read(cx);
        let thread = view.thread();
        let approval = thread.turns().last()?.pending_approval()?;
        Some(approval.id.clone())
    })
    .expect("an approval waits")
}

#[cfg(feature = "test-support")]
#[ui::test]
fn a_decision_refused_after_another_load_began_leaves_it_undecided(cx: &mut TestAppContext) {
    let tool = ScriptedTool::new(
        "edit_file",
        serde_json::from_str(r#"{"path":"list.md"}"#).expect("json"),
        "Edited.",
    )
    .asking("Edit list.md");
    let (late, view, other) = waiting_on(cx, ScriptedReply::text("Pear.").with_tool(tool));
    let approval = waiting_approval(cx, &view);
    let asked = approval.clone();
    refused_after_another_loaded(cx, &late, &view, other, move |view, cx| {
        view.decide(asked, Decision::Allow, cx)
    });
    // Back on it, the approval still waits and can be answered again.
    assert_eq!(waiting_approval(cx, &view), approval);
    act(cx, &view, |view, cx| {
        view.decide(approval, Decision::Allow, cx)
    });
    late.host.finish();
    cx.run_until_parked();
    assert_eq!(last(cx, &view), Some(("Pear.".to_owned(), TurnState::Done)));
}

#[cfg(feature = "test-support")]
#[ui::test]
fn a_reply_refused_after_another_load_began_leaves_the_question_open(cx: &mut TestAppContext) {
    let question = ScriptedTool::question("Which fruit?", &[("pear", "Pear"), ("plum", "Plum")]);
    let (late, view, other) = waiting_on(cx, ScriptedReply::text("Pear.").with_tool(question));
    let ask = cx
        .update(|cx| view.read(cx).open_ask())
        .expect("a question");
    let pear = || Reply::Answered {
        selected: vec!["pear".into()],
        text: None,
    };
    refused_after_another_loaded(cx, &late, &view, other, move |view, cx| {
        view.answer(pear(), cx)
    });
    // Back on it, the question is still open and can be answered again.
    let open = cx.update(|cx| view.read(cx).open_ask().map(|a| a.id));
    assert_eq!(open, Some(ask.id));
    act(cx, &view, |view, cx| view.answer(pear(), cx));
    late.host.finish();
    cx.run_until_parked();
    assert_eq!(last(cx, &view), Some(("Pear.".to_owned(), TurnState::Done)));
}

#[ui::test]
fn a_terminal_continue_refusal_closes_the_session(cx: &mut TestAppContext) {
    let (late, view) = versions_then(cx, ScriptedReply::text("Pear and plum.").cut_after(1));
    let events = listen(cx, &view);
    late.closed_on_resume.set(true);
    act(cx, &view, |view, cx| view.resume(cx));
    assert_eq!(
        cx.update(|cx| view.read(cx).input_state()),
        conversation_model::InputState::Closed
    );
    let events = events.borrow();
    let mut errors = events.iter().filter_map(|event| match event {
        ConversationEvent::HostError(message) => Some(message),
        _ => None,
    });
    assert_eq!(errors.next(), Some(&ConversationCopy::default().closed));
    assert!(errors.next().is_none());
}
