// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A host whose model calls a client tool and waits for the app's answer,
//! written as the engine writes it: `tool.call` with `kind: client` (and an
//! `approval.request` first when scripted), then, once `tools.result`
//! comes, `tool.result` and the reply, with `{result}` replaced by the
//! answer's text.

use conversation_host::{
    ConversationHost, ForkAt, HostError, HostFuture, NewSession, SessionEntry, SessionHead,
    SessionQuery, UpdateStream,
};
use conversation_model::schema::{
    AppId, ApprovalDecision, ApprovalId, ApprovalRequest, ApprovalRule, Assistant, Basis, Block,
    CallId, Cause, Decider, DeciderScope, Decision, Effect, Event, ForkReason, Params, PresetId,
    PresetRef, Principal, PrincipalKind, Purpose, QuestionId, Reasoning, Seq, SessionClass,
    SessionEvent, SessionId, SessionStart, StepEnd, StepId, StepOutcome, StepStart, StopReason,
    ToolCall, ToolKind, ToolOutcome, ToolResult, ToolSpec, TurnEnd, TurnId, TurnStart, TurnStop,
    Usage, User, Value,
};
use conversation_model::{Availability, ModelCatalog, Reply, Update};
use conversation_ui::{ClientChannel, ClientOutcome};
use futures::channel::mpsc::{UnboundedSender, unbounded};
use futures::{FutureExt as _, StreamExt as _, future};
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;

/// What the model does with the next prompt.
#[derive(Clone, Debug, Default)]
pub struct Script {
    /// The client tool it calls first, with its input.
    pub call: Option<(String, Value)>,
    /// The call's declared effects.
    pub effects: Vec<Effect>,
    /// Ask the person before the call runs, with this summary.
    pub approval: Option<String>,
    /// The reply once the call is answered; `{result}` is its text.
    pub answer: String,
}

/// A call waiting for the app.
struct Waiting {
    turn: TurnId,
    step: StepId,
    call: CallId,
    approval: Option<ApprovalId>,
    answer: String,
}

#[derive(Default)]
struct Session {
    log: Vec<SessionEvent>,
    subscribers: Vec<UnboundedSender<Update>>,
    waiting: Option<Waiting>,
}

#[derive(Default)]
struct Inner {
    script: VecDeque<Script>,
    sessions: BTreeMap<SessionId, Session>,
    next: u32,
    clock: u64,
    registered: Vec<(SessionId, Vec<String>)>,
    results: Vec<(SessionId, CallId, ClientOutcome)>,
}

/// The fake host. Cheap to clone; clones share state.
#[derive(Clone, Default)]
pub struct FakeHost {
    inner: Rc<RefCell<Inner>>,
}

fn ready<T: 'static>(value: Result<T, HostError>) -> HostFuture<T> {
    future::ready(value).boxed_local()
}

fn missing() -> HostError {
    HostError::new("not_found", "No such session.")
}

impl Inner {
    fn id(&mut self, prefix: &str) -> String {
        self.next += 1;
        format!("{prefix}_{:04}", self.next)
    }

    fn emit(&mut self, id: &SessionId, turn: &TurnId, step: Option<&StepId>, event: Event) {
        self.emit_in(id, Some(turn), step, event);
    }

    fn emit_in(
        &mut self,
        id: &SessionId,
        turn: Option<&TurnId>,
        step: Option<&StepId>,
        event: Event,
    ) {
        self.clock += 10;
        let Some(session) = self.sessions.get_mut(id) else {
            return;
        };
        let event = SessionEvent {
            session: id.clone(),
            seq: session.log.len() as Seq + 1,
            at: 1_794_657_600_000 + self.clock,
            turn: turn.cloned(),
            step: step.cloned(),
            event,
        };
        session.log.push(event.clone());
        let update = Update::from(event);
        session
            .subscribers
            .retain(|s| s.unbounded_send(update.clone()).is_ok());
    }

    /// The call's result, then the reply and the turn's end.
    fn finish(&mut self, id: &SessionId, waiting: Waiting, outcome: ToolOutcome, text: String) {
        let (turn, step) = (&waiting.turn, Some(&waiting.step));
        let result = Event::ToolResult(ToolResult {
            call: waiting.call.clone(),
            outcome,
            content: vec![Block::text(text.clone())],
            error: None,
            truncated: None,
            duration_ms: Some(40),
            display: None,
            meta: None,
        });
        self.emit(id, turn, step, result);
        self.reply(id, turn, step, waiting.answer.replace("{result}", &text));
    }

    fn reply(&mut self, id: &SessionId, turn: &TurnId, step: Option<&StepId>, text: String) {
        let reply = Event::Assistant(Assistant {
            content: vec![Block::text(text)],
            stop: StopReason::End,
            stream: Vec::new(),
            usage: None,
            continues: None,
        });
        self.emit(id, turn, step, reply);
        let end = Event::StepEnd(StepEnd {
            outcome: StepOutcome::Complete,
            duration_ms: 0,
            usage: None,
        });
        self.emit(id, turn, step, end);
        let end = Event::TurnEnd(TurnEnd {
            stop: TurnStop::Done,
            steps: 1,
            duration_ms: 0,
            usage: Usage::default(),
            reason: None,
            error: None,
            budget: None,
        });
        self.emit(id, turn, None, end);
    }
}

impl FakeHost {
    /// Queue what the model does with the next prompt.
    pub fn script(&self, script: Script) {
        self.inner.borrow_mut().script.push_back(script);
    }

    /// The tools registered, by session, in order.
    pub fn registered(&self) -> Vec<(SessionId, Vec<String>)> {
        self.inner.borrow().registered.clone()
    }

    /// The answers the app sent, in order.
    pub fn results(&self) -> Vec<(SessionId, CallId, ClientOutcome)> {
        self.inner.borrow().results.clone()
    }
}

impl ConversationHost for FakeHost {
    fn create(&self, request: NewSession) -> HostFuture<SessionId> {
        let mut inner = self.inner.borrow_mut();
        let id = SessionId::new(inner.id("ses"));
        inner.sessions.insert(id.clone(), Session::default());
        let start = Event::SessionStart(SessionStart {
            class: SessionClass::Interactive,
            app: AppId::new("fake"),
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
            model: request.model,
            limits: None,
            components: None,
            outside_frame: false,
            policy: None,
        });
        inner.emit_in(&id, None, None, start);
        ready(Ok(id))
    }

    fn send(&self, session: &SessionId, content: Vec<Block>) -> HostFuture<()> {
        let mut inner = self.inner.borrow_mut();
        if !inner.sessions.contains_key(session) {
            return ready(Err(missing()));
        }
        let Some(script) = inner.script.pop_front() else {
            return ready(Err(HostError::new("no_script", "Nothing is scripted.")));
        };
        let turn = TurnId::new(inner.id("trn"));
        let start = Event::TurnStart(TurnStart {
            cause: Cause::User,
            wake: None,
        });
        inner.emit(session, &turn, None, start);
        inner.emit(session, &turn, None, Event::User(User { content }));
        let step = StepId::new(inner.id("stp"));
        let start = Event::StepStart(StepStart {
            purpose: Purpose::Reply,
            model: "fake".into(),
            params: Params {
                max_output_tokens: 2048,
                reasoning: Reasoning::Off,
                options: BTreeMap::new(),
            },
            tools: None,
            memory_policy: None,
        });
        inner.emit(session, &turn, Some(&step), start);
        let Some((tool, input)) = script.call else {
            inner.reply(session, &turn, Some(&step), script.answer);
            return ready(Ok(()));
        };
        let call = CallId::new(inner.id("call"));
        let event = Event::ToolCall(ToolCall {
            call: call.clone(),
            tool,
            kind: ToolKind::Client,
            input,
            input_raw: None,
            effects: script.effects.clone(),
            batch: None,
            child: None,
        });
        inner.emit(session, &turn, Some(&step), event);
        let approval = script.approval.map(|summary| {
            let approval = ApprovalId::new(inner.id("apv"));
            let request = Event::ApprovalRequest(ApprovalRequest {
                approval: approval.clone(),
                call: Some(call.clone()),
                summary,
                rule: ApprovalRule::ActsOutward,
                effects: script.effects.clone(),
                expires_at: None,
                scope: None,
                preview: Vec::new(),
                reversible: None,
                remember: None,
                confirm: None,
                calls: Vec::new(),
            });
            inner.emit(session, &turn, Some(&step), request);
            approval
        });
        if let Some(state) = inner.sessions.get_mut(session) {
            state.waiting = Some(Waiting {
                turn,
                step,
                call,
                approval,
                answer: script.answer,
            });
        }
        ready(Ok(()))
    }

    fn resume(&self, _: &SessionId) -> HostFuture<()> {
        ready(Err(HostError::new(
            "continue_refused",
            "Nothing to continue.",
        )))
    }

    fn cancel(&self, _: &SessionId) -> HostFuture<()> {
        ready(Ok(()))
    }

    fn rename(&self, _: &SessionId, _: String) -> HostFuture<()> {
        ready(Ok(()))
    }

    fn list(&self, _: SessionQuery) -> HostFuture<Vec<SessionEntry>> {
        ready(Ok(Vec::new()))
    }

    fn fork(&self, _: &SessionId, _: ForkAt, _: ForkReason) -> HostFuture<SessionId> {
        ready(Err(HostError::new("unsupported", "No forks here.")))
    }

    fn archive(&self, _: &SessionId, _: bool) -> HostFuture<()> {
        ready(Ok(()))
    }

    fn models(&self) -> HostFuture<ModelCatalog> {
        ready(Ok(ModelCatalog::default()))
    }

    fn availability(&self, _: &str) -> HostFuture<Availability> {
        ready(Ok(Availability::Unknown))
    }

    fn decide(&self, session: &SessionId, approval: &ApprovalId, d: Decision) -> HostFuture<()> {
        let mut inner = self.inner.borrow_mut();
        let Some(state) = inner.sessions.get_mut(session) else {
            return ready(Err(missing()));
        };
        let Some(waiting) = state
            .waiting
            .take_if(|w| w.approval.as_ref() == Some(approval))
        else {
            return ready(Err(HostError::new("not_found", "No such approval waits.")));
        };
        let allow = d == Decision::Allow;
        let decided = Event::ApprovalDecision(ApprovalDecision {
            approval: approval.clone(),
            decision: if allow {
                Decision::Allow
            } else {
                Decision::Deny
            },
            basis: Basis::User,
            by: Decider {
                scope: DeciderScope::App,
                app: None,
            },
            answer: None,
            reason: None,
            remember: None,
        });
        inner.emit(session, &waiting.turn, Some(&waiting.step), decided);
        if allow {
            // The call now waits for the app.
            if let Some(state) = inner.sessions.get_mut(session) {
                state.waiting = Some(Waiting {
                    approval: None,
                    ..waiting
                });
            }
        } else {
            let denied = "The person denied this action.".to_owned();
            inner.finish(session, waiting, ToolOutcome::Denied, denied);
        }
        ready(Ok(()))
    }

    fn answer(&self, _: &SessionId, _: &QuestionId, _: Reply) -> HostFuture<()> {
        ready(Err(HostError::new("not_found", "No question waits.")))
    }

    fn head(&self, session: &SessionId) -> HostFuture<SessionHead> {
        let inner = self.inner.borrow();
        let Some(state) = inner.sessions.get(session) else {
            return ready(Err(missing()));
        };
        ready(Ok(SessionHead {
            seq: state.log.last().map_or(0, |event| event.seq),
            turn_open: state.waiting.is_some(),
        }))
    }

    fn subscribe(&self, session: &SessionId, from_seq: Seq) -> HostFuture<UpdateStream> {
        let mut inner = self.inner.borrow_mut();
        let Some(state) = inner.sessions.get_mut(session) else {
            return ready(Err(missing()));
        };
        let (sender, receiver) = unbounded();
        for event in state.log.iter().filter(|e| e.seq > from_seq) {
            let _ = sender.unbounded_send(Update::from(event.clone()));
        }
        state.subscribers.push(sender);
        ready(Ok(receiver.boxed_local()))
    }
}

impl ClientChannel for FakeHost {
    fn register(&self, session: &SessionId, specs: Vec<ToolSpec>) -> HostFuture<()> {
        let names = specs.into_iter().map(|spec| spec.name).collect();
        self.inner
            .borrow_mut()
            .registered
            .push((session.clone(), names));
        ready(Ok(()))
    }

    fn result(&self, session: &SessionId, call: &CallId, outcome: ClientOutcome) -> HostFuture<()> {
        let mut inner = self.inner.borrow_mut();
        inner
            .results
            .push((session.clone(), call.clone(), outcome.clone()));
        let Some(state) = inner.sessions.get_mut(session) else {
            return ready(Err(missing()));
        };
        // Only the call that waits, and not before its approval.
        let Some(waiting) = state
            .waiting
            .take_if(|w| &w.call == call && w.approval.is_none())
        else {
            return ready(Err(HostError::new("not_found", "No such call waits.")));
        };
        match outcome {
            Ok(content) => {
                let text = content
                    .iter()
                    .filter_map(|block| match block {
                        Block::Text { text } => Some(text.as_str()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                inner.finish(session, waiting, ToolOutcome::Ok, text);
            }
            Err(error) => inner.finish(session, waiting, ToolOutcome::Error, error.message),
        }
        ready(Ok(()))
    }
}
