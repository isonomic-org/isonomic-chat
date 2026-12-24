// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The memory source's transcript host: every request goes to the host it
//! wraps, and an answer the host takes clears the question of the worker
//! whose session it was, as a coordinator would.

use super::MemoryWorkers;
use crate::ActionTarget;
use crate::{
    ClientOutcome, ConversationHost, ForkAt, HostFuture, NewSession, SessionEntry, SessionHead,
    SessionQuery, UpdateStream,
};
use conversation_model::schema::{
    ApprovalId, Block, CallId, Decision, ForkReason, QuestionId, Remember, Seq, SessionId,
    ToolSpec, Value,
};
use conversation_model::{Availability, ModelCatalog, Reply};
use std::rc::Rc;

/// Forwards every [`ConversationHost`] method to the host it wraps, even
/// those the trait gives a body: a default here would answer for the
/// wrapped host without asking it (`decide_remembering` would forget the
/// person's choice). A method added to the trait is forwarded here too;
/// `tests/transcripts.rs` calls each and checks the wrapped host saw it.
pub(super) struct Answers {
    host: Rc<dyn ConversationHost>,
    workers: MemoryWorkers,
}

impl Answers {
    pub(super) fn new(host: Rc<dyn ConversationHost>, workers: MemoryWorkers) -> Self {
        Self { host, workers }
    }
}

impl ConversationHost for Answers {
    fn hold_action(&self, session: &SessionId, target: ActionTarget) {
        self.host.hold_action(session, target)
    }

    fn release_action(&self) {
        self.host.release_action()
    }

    fn create(&self, request: NewSession) -> HostFuture<SessionId> {
        self.host.create(request)
    }

    fn send(&self, session: &SessionId, content: Vec<Block>) -> HostFuture<()> {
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

    fn decide(
        &self,
        session: &SessionId,
        approval: &ApprovalId,
        decision: Decision,
    ) -> HostFuture<()> {
        self.host.decide(session, approval, decision)
    }

    fn decide_remembering(
        &self,
        session: &SessionId,
        approval: &ApprovalId,
        decision: Decision,
        remember: Option<Remember>,
    ) -> HostFuture<()> {
        self.host
            .decide_remembering(session, approval, decision, remember)
    }

    /// Only an answer the host took clears the worker's question; a
    /// refusal leaves it waiting.
    fn answer(&self, session: &SessionId, question: &QuestionId, reply: Reply) -> HostFuture<()> {
        let request = self.host.answer(session, question, reply);
        let workers = self.workers.clone();
        let session = session.clone();
        Box::pin(async move {
            request.await?;
            workers.answered_in(&session);
            Ok(())
        })
    }

    fn answer_call(&self, session: &SessionId, call: &CallId, answer: Value) -> HostFuture<()> {
        self.host.answer_call(session, call, answer)
    }

    fn register_tools(&self, session: &SessionId, specs: Vec<ToolSpec>) -> HostFuture<()> {
        self.host.register_tools(session, specs)
    }

    fn tool_result(
        &self,
        session: &SessionId,
        call: &CallId,
        outcome: ClientOutcome,
    ) -> HostFuture<()> {
        self.host.tool_result(session, call, outcome)
    }

    fn head(&self, session: &SessionId) -> HostFuture<SessionHead> {
        self.host.head(session)
    }

    fn subscribe(&self, session: &SessionId, from_seq: Seq) -> HostFuture<UpdateStream> {
        self.host.subscribe(session, from_seq)
    }
}
