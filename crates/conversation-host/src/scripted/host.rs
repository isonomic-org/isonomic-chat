// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The scripted host's side of [`ConversationHost`]: each request acts on
//! the shared state at once and answers with a ready future.

use super::events::{assistant, step_end, title_event, too_large, turn_end, words};
use super::{Leftover, Open, ScriptedHost, Session};
use crate::{
    ConversationHost, ForkAt, HostError, HostFuture, NewSession, SessionEntry, SessionQuery,
    UpdateStream,
};
use conversation_model::schema::{
    AppId, ApprovalId, Attempt, AttemptOutcome, Block, Cause, Decision, Event, ForkReason,
    PresetId, PresetRef, Principal, PrincipalKind, QuestionId, Remember, Seq, SessionClass,
    SessionId, SessionStart, StepOutcome, StopReason, TitleSource, TurnStart, TurnStop, User,
};
use conversation_model::{Availability, ModelCatalog, Offer, Reply};
use futures::channel::mpsc::unbounded;
use futures::{FutureExt as _, StreamExt as _, future};
use std::collections::VecDeque;

impl ConversationHost for ScriptedHost {
    fn takes_components(&self) -> bool {
        self.takes()
    }

    fn offer(&self, component: &str) -> Offer {
        match Offer::by_spec(component) {
            Offer::Found if !self.finds() => Offer::Never,
            offer => offer,
        }
    }

    fn create(&self, request: NewSession) -> HostFuture<SessionId> {
        self.call(|inner| {
            inner.created.push(request.clone());
            if let Some(error) = inner.refuse_create.take() {
                return Err(error);
            }
            inner.next_session += 1;
            let id = SessionId::new(format!("ses_{:04}", inner.next_session));
            inner.sessions.insert(id.clone(), Session::default());
            let start = Event::SessionStart(SessionStart {
                class: SessionClass::Interactive,
                app: AppId::new("scripted"),
                principal: Principal {
                    kind: PrincipalKind::User,
                    id: None,
                },
                preset: PresetRef {
                    id: PresetId::new(request.preset),
                    version: 1,
                },
                parent: None,
                profile: None,
                model: request.model.clone(),
                limits: None,
                components: None,
                outside_frame: false,
                policy: None,
            });
            inner.emit(&id, None, None, start);
            if let Some(title) = request.title {
                inner.emit(&id, None, None, title_event(title, TitleSource::User));
                inner.session(&id)?.titled = true;
            }
            Ok(id)
        })
    }

    fn send(&self, session: &SessionId, content: Vec<Block>) -> HostFuture<()> {
        let sent = (|| {
            let inner = &mut *self.inner.borrow_mut();
            if inner.session(session)?.open.is_some() {
                return Err(HostError::new("busy", "A reply is still being written."));
            }
            if let Some(error) = inner.refuse_send.take() {
                return Err(error);
            }
            let Some(reply) = inner.script.pop_front().or_else(|| inner.standing.clone()) else {
                return Err(HostError::new("no_script", "Nothing is scripted to reply."));
            };
            let turn = inner.turn_id();
            let start = Event::TurnStart(TurnStart {
                cause: Cause::User,
                wake: None,
            });
            inner.emit(session, Some(&turn), None, start);
            inner.emit(session, Some(&turn), None, Event::User(User { content }));
            if let Some(reason) = reply.too_large {
                inner.emit(session, Some(&turn), None, too_large(reason));
                return Ok(());
            }
            let step = inner.start_step(session, &turn);
            let mut text = words(&reply.text);
            let cut = reply.cut_after.map(|n| text.split_off(n.min(text.len())));
            let open = Open {
                turn,
                step,
                reasoning: words(reply.reasoning.as_deref().unwrap_or_default()),
                text,
                cut,
                written_reasoning: String::new(),
                written_text: String::new(),
                title: reply.title,
                refuse: reply.refuse,
                continues: None,
                fail: reply.fail,
                tools: reply.tools.into(),
                waiting: None,
            };
            let state = inner.session(session)?;
            state.leftover = None;
            state.open = Some(open);
            Ok(())
        })();
        if sent.is_ok() {
            self.sent_through(session);
        }
        future::ready(sent).boxed_local()
    }

    fn resume(&self, session: &SessionId) -> HostFuture<()> {
        let session = session.clone();
        self.call(move |inner| {
            if let Some(error) = inner.refuse_resume.take() {
                return Err(error);
            }
            let state = inner.session(&session)?;
            let Some(leftover) = state.leftover.take().filter(|_| state.open.is_none()) else {
                return Err(HostError::new("continue_refused", "Nothing to continue."));
            };
            let turn = inner.turn_id();
            let start = Event::TurnStart(TurnStart {
                cause: Cause::Continue,
                wake: None,
            });
            inner.emit(&session, Some(&turn), None, start);
            let step = inner.start_step(&session, &turn);
            inner.session(&session)?.open = Some(Open {
                turn,
                step,
                reasoning: VecDeque::new(),
                text: leftover.text,
                cut: None,
                written_reasoning: String::new(),
                written_text: String::new(),
                title: leftover.title,
                refuse: false,
                fail: None,
                continues: Some(leftover.after),
                tools: VecDeque::new(),
                waiting: None,
            });
            Ok(())
        })
    }

    fn cancel(&self, session: &SessionId) -> HostFuture<()> {
        let session = session.clone();
        self.call(move |inner| {
            let Some(mut open) = inner.session(&session)?.open.take() else {
                return Ok(());
            };
            inner.cancel_waiting(&session, &mut open);
            let (turn, step) = (Some(&open.turn), Some(&open.step));
            let mut sealed = None;
            if !open.written_text.is_empty() || !open.written_reasoning.is_empty() {
                let reply = assistant(&open, StopReason::Cancelled);
                sealed = Some(inner.emit(&session, turn, step, reply));
            }
            let attempt = Event::Attempt(Attempt {
                outcome: AttemptOutcome::Cancelled,
                error: None,
                content: Vec::new(),
                usage: None,
                retry: 0,
                will_retry: false,
            });
            inner.emit(&session, turn, step, attempt);
            inner.emit(&session, turn, step, step_end(StepOutcome::Cancelled));
            let end = turn_end(TurnStop::Cancelled, Some("Stopped by the person.".into()));
            inner.emit(&session, turn, None, end);
            let state = inner.session(&session)?;
            state.leftover = sealed
                .filter(|_| !open.text.is_empty())
                .map(|after| Leftover {
                    text: open.text,
                    after,
                    title: open.title,
                });
            Ok(())
        })
    }

    fn rename(&self, session: &SessionId, title: String) -> HostFuture<()> {
        let session = session.clone();
        self.held_write(move |inner| {
            inner.write()?;
            inner.session(&session)?.titled = true;
            inner.emit(&session, None, None, title_event(title, TitleSource::User));
            Ok(())
        })
    }

    fn list(&self, query: SessionQuery) -> HostFuture<Vec<SessionEntry>> {
        self.held_list(query)
    }

    fn fork(&self, session: &SessionId, at: ForkAt, reason: ForkReason) -> HostFuture<SessionId> {
        let session = session.clone();
        self.call(move |inner| {
            inner.write()?;
            inner.fork(&session, at, reason)
        })
    }

    fn archive(&self, session: &SessionId, archived: bool) -> HostFuture<()> {
        let session = session.clone();
        self.held_write(move |inner| {
            inner.write()?;
            inner.session(&session)?.archived = archived;
            Ok(())
        })
    }

    fn models(&self) -> HostFuture<ModelCatalog> {
        self.call(|inner| match inner.refuse_models.take() {
            Some(error) => Err(error),
            None => Ok(inner.models.clone()),
        })
    }

    fn availability(&self, model: &str) -> HostFuture<Availability> {
        let model = model.to_owned();
        self.call(move |inner| {
            Ok(inner
                .models
                .get(&model)
                .map_or(Availability::Unknown, |option| option.availability))
        })
    }

    fn decide(
        &self,
        session: &SessionId,
        approval: &ApprovalId,
        decision: Decision,
    ) -> HostFuture<()> {
        let (session, approval) = (session.clone(), approval.clone());
        self.call(move |inner| inner.decide(&session, &approval, decision))
    }

    fn decide_remembering(
        &self,
        session: &SessionId,
        approval: &ApprovalId,
        decision: Decision,
        remember: Option<Remember>,
    ) -> HostFuture<()> {
        let (session, approval) = (session.clone(), approval.clone());
        self.call(move |inner| {
            inner.remembered.push(remember.clone());
            inner.decide_with(&session, &approval, decision, remember)
        })
    }

    fn answer_call(
        &self,
        session: &SessionId,
        call: &conversation_model::schema::CallId,
        answer: conversation_model::schema::Value,
    ) -> HostFuture<()> {
        self.answer_with_token(session, call, answer)
    }

    fn tool_result(
        &self,
        session: &SessionId,
        call: &conversation_model::schema::CallId,
        outcome: crate::ClientOutcome,
    ) -> HostFuture<()> {
        let (session, call) = (session.clone(), call.clone());
        self.call(move |inner| inner.tool_result(&session, &call, outcome))
    }

    fn head(&self, session: &SessionId) -> HostFuture<crate::SessionHead> {
        let session = session.clone();
        self.call(move |inner| {
            let state = inner.session(&session)?;
            Ok(crate::SessionHead {
                seq: state.log.last().map_or(0, |event| event.seq),
                turn_open: state.open.is_some(),
            })
        })
    }

    fn hold_action(&self, _: &SessionId, target: crate::ActionTarget) {
        self.inner.borrow_mut().held.0.push(target);
    }

    fn release_action(&self) {
        self.inner.borrow_mut().held.1 += 1;
    }

    fn takes_actions(&self) -> bool {
        self.inner.borrow().takes_actions
    }

    fn act(
        &self,
        session: &SessionId,
        action: conversation_model::ComponentAction,
    ) -> HostFuture<()> {
        self.act_with_token(session, action)
    }

    fn answer(&self, session: &SessionId, question: &QuestionId, reply: Reply) -> HostFuture<()> {
        let answered = self.inner.borrow_mut().answer(session, question, reply);
        if answered.is_ok() {
            self.played_through(session);
        }
        future::ready(answered).boxed_local()
    }

    fn artifact(
        &self,
        _session: &SessionId,
        artifact: &conversation_model::schema::ArtifactId,
        version: u32,
    ) -> HostFuture<Vec<u8>> {
        self.read_artifact(artifact, version)
    }

    fn subscribe(&self, session: &SessionId, from_seq: Seq) -> HostFuture<UpdateStream> {
        let session = session.clone();
        self.call(move |inner| {
            if let Some(error) = inner.refuse_follow.pop() {
                return Err(error);
            }
            if inner.stalled.contains(&session) {
                return Ok(futures::stream::pending().boxed_local());
            }
            let state = inner.session(&session)?;
            let (sender, receiver) = unbounded();
            for update in super::gaps::replay(state, from_seq) {
                let _ = sender.unbounded_send(update);
            }
            state.subscribers.push(sender);
            Ok(receiver.boxed_local())
        })
    }
}
