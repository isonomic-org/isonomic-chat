// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The memory source's transcript host forwards every request to the host
//! it wraps, as it was asked, with no trait default answering instead.

use conversation_host::{
    ActionTarget, ClientOutcome, ConversationHost, ForkAt, HostFuture, MemoryWorkers, NewSession,
    SessionEntry, SessionHead, SessionQuery, UpdateStream, WorkerSource,
};
use conversation_model::schema::{
    ApprovalId, Block, CallId, Decision, ForkReason, QuestionId, Remember, Seq, SessionId,
    ToolSpec, TurnId, Value,
};
use conversation_model::{Availability, ModelCatalog, Reply};
use futures::executor::block_on;
use futures::{FutureExt as _, StreamExt as _};
use std::cell::RefCell;
use std::rc::Rc;

/// A host that answers everything and records what it was asked.
#[derive(Clone, Default)]
struct Recording {
    calls: Rc<RefCell<Vec<String>>>,
}

impl Recording {
    fn ok<T: 'static>(&self, call: String, value: T) -> HostFuture<T> {
        self.calls.borrow_mut().push(call);
        futures::future::ready(Ok(value)).boxed_local()
    }
}

impl ConversationHost for Recording {
    fn hold_action(&self, session: &SessionId, target: ActionTarget) {
        drop(self.ok(format!("hold {session} {}", target.kind()), ()));
    }

    fn release_action(&self) {
        drop(self.ok("release".into(), ()));
    }

    fn create(&self, request: NewSession) -> HostFuture<SessionId> {
        self.ok(
            format!("create {}", request.preset),
            SessionId::new("ses_new"),
        )
    }

    fn send(&self, session: &SessionId, content: Vec<Block>) -> HostFuture<()> {
        self.ok(format!("send {session} {}", content.len()), ())
    }

    fn resume(&self, session: &SessionId) -> HostFuture<()> {
        self.ok(format!("resume {session}"), ())
    }

    fn cancel(&self, session: &SessionId) -> HostFuture<()> {
        self.ok(format!("cancel {session}"), ())
    }

    fn rename(&self, session: &SessionId, title: String) -> HostFuture<()> {
        self.ok(format!("rename {session} {title}"), ())
    }

    fn list(&self, query: SessionQuery) -> HostFuture<Vec<SessionEntry>> {
        self.ok(format!("list {}", query.limit), Vec::new())
    }

    fn fork(&self, session: &SessionId, at: ForkAt, reason: ForkReason) -> HostFuture<SessionId> {
        let call = format!("fork {session} {at:?} {reason:?}");
        self.ok(call, SessionId::new("ses_fork"))
    }

    fn archive(&self, session: &SessionId, archived: bool) -> HostFuture<()> {
        self.ok(format!("archive {session} {archived}"), ())
    }

    fn models(&self) -> HostFuture<ModelCatalog> {
        self.ok("models".into(), ModelCatalog::default())
    }

    fn availability(&self, model: &str) -> HostFuture<Availability> {
        self.ok(format!("availability {model}"), Availability::Unknown)
    }

    fn decide(
        &self,
        session: &SessionId,
        approval: &ApprovalId,
        decision: Decision,
    ) -> HostFuture<()> {
        self.ok(format!("decide {session} {approval} {decision:?}"), ())
    }

    fn decide_remembering(
        &self,
        session: &SessionId,
        approval: &ApprovalId,
        decision: Decision,
        remember: Option<Remember>,
    ) -> HostFuture<()> {
        let call = format!("decide_remembering {session} {approval} {decision:?} {remember:?}");
        self.ok(call, ())
    }

    fn answer(&self, session: &SessionId, question: &QuestionId, _: Reply) -> HostFuture<()> {
        self.ok(format!("answer {session} {question}"), ())
    }

    fn answer_call(&self, session: &SessionId, call: &CallId, _: Value) -> HostFuture<()> {
        self.ok(format!("answer_call {session} {call}"), ())
    }

    fn register_tools(&self, session: &SessionId, specs: Vec<ToolSpec>) -> HostFuture<()> {
        self.ok(format!("register_tools {session} {}", specs.len()), ())
    }

    fn tool_result(&self, session: &SessionId, call: &CallId, _: ClientOutcome) -> HostFuture<()> {
        self.ok(format!("tool_result {session} {call}"), ())
    }

    fn head(&self, session: &SessionId) -> HostFuture<SessionHead> {
        let head = SessionHead {
            seq: 9,
            turn_open: true,
        };
        self.ok(format!("head {session}"), head)
    }

    fn subscribe(&self, session: &SessionId, from_seq: Seq) -> HostFuture<UpdateStream> {
        let stream = futures::stream::empty().boxed_local();
        self.ok(format!("subscribe {session} {from_seq}"), stream)
    }
}

#[test]
fn every_request_reaches_the_wrapped_host_as_asked() {
    let host = Recording::default();
    let source = MemoryWorkers::new(Vec::new()).with_transcripts(Rc::new(host.clone()));
    let t = source.transcripts().expect("a transcript host");
    let s = SessionId::new("ses_1");
    let (approval, question) = (ApprovalId::new("apr_1"), QuestionId::new("qst_1"));
    let request = NewSession {
        preset: "worker".into(),
        ..NewSession::default()
    };
    assert_eq!(
        block_on(t.create(request)).unwrap(),
        SessionId::new("ses_new")
    );
    block_on(t.send(&s, vec![Block::text("Go")])).unwrap();
    block_on(t.resume(&s)).unwrap();
    block_on(t.cancel(&s)).unwrap();
    block_on(t.rename(&s, "Docs".into())).unwrap();
    let query = SessionQuery {
        limit: 7,
        ..SessionQuery::default()
    };
    block_on(t.list(query)).unwrap();
    let at = ForkAt::After(TurnId::new("trn_1"));
    let forked = block_on(t.fork(&s, at, ForkReason::Branch)).unwrap();
    assert_eq!(forked, SessionId::new("ses_fork"));
    block_on(t.archive(&s, true)).unwrap();
    block_on(t.models()).unwrap();
    block_on(t.availability("small")).unwrap();
    block_on(t.decide(&s, &approval, Decision::Deny)).unwrap();
    let remember = Some(Remember::Session);
    t.hold_action(&s, ActionTarget::Approval(approval.clone()));
    block_on(t.decide_remembering(&s, &approval, Decision::Allow, remember)).unwrap();
    t.release_action();
    block_on(t.answer(&s, &question, Reply::Skipped)).unwrap();
    let call = CallId::new("cal_1");
    block_on(t.answer_call(&s, &call, Value::Null)).unwrap();
    block_on(t.register_tools(&s, Vec::new())).unwrap();
    block_on(t.tool_result(&s, &call, Ok(Vec::new()))).unwrap();
    assert_eq!(block_on(t.head(&s)).unwrap().seq, 9);
    let _stream = block_on(t.subscribe(&s, 4)).unwrap();
    let calls = host.calls.borrow();
    assert_eq!(
        *calls,
        [
            "create worker",
            "send ses_1 1",
            "resume ses_1",
            "cancel ses_1",
            "rename ses_1 Docs",
            "list 7",
            "fork ses_1 After(TurnId(\"trn_1\")) Branch",
            "archive ses_1 true",
            "models",
            "availability small",
            "decide ses_1 apr_1 Deny",
            "hold ses_1 approval",
            "decide_remembering ses_1 apr_1 Allow Some(Session)",
            "release",
            "answer ses_1 qst_1",
            "answer_call ses_1 cal_1",
            "register_tools ses_1 0",
            "tool_result ses_1 cal_1",
            "head ses_1",
            "subscribe ses_1 4",
        ]
    );
}
