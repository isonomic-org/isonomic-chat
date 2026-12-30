// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A host that plays scripted replies, word by word, as real session events.
//!
//! Tests and the gallery drive it by hand: [`ScriptedHost::pump`] streams the
//! next words of every open reply, [`ScriptedHost::finish`] streams the rest.
//! Stop seals the partial reply exactly as the engine does, and continue
//! streams the words that were left.

use events::compacted;

mod actions;
mod artifacts;
mod ask;
mod components;
mod end;
mod events;
mod fail;
mod fork;
mod gaps;
mod host;
mod list;
mod refuse;
mod reply;
mod tools;

pub use artifacts::ScriptedArtifact;
pub use ask::ScriptedQuestion;
pub use reply::{Failure, ScriptedReply};
pub use tools::{ScriptedKit, ScriptedTool};

use crate::{HostError, HostFuture, NewSession};
use conversation_model::schema::{
    DeltaKind, Event, LiveDelta, Params, Purpose, QuestionId, Reasoning, Remember, Seq,
    SessionEvent, SessionId, StepId, StepStart, TurnId,
};
use conversation_model::{ModelCatalog, Update};
use futures::channel::mpsc::UnboundedSender;
use futures::{FutureExt as _, future};
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;

/// The first event's time: 14 Nov 2026, 12:00 UTC. Each event adds 10 ms.
const EPOCH_MS: u64 = 1_794_657_600_000;

/// A reply being written.
struct Open {
    turn: TurnId,
    step: StepId,
    reasoning: VecDeque<String>,
    text: VecDeque<String>,
    /// Words held back by the output limit, for continue.
    cut: Option<VecDeque<String>>,
    written_reasoning: String,
    written_text: String,
    title: Option<String>,
    refuse: bool,
    continues: Option<Seq>,
    fail: Option<reply::Failure>,
    /// Tool calls still to make before the answer.
    tools: VecDeque<ScriptedTool>,
    /// A call that waits for the person.
    waiting: Option<tools::Waiting>,
}

/// What a stopped reply did not get to write.
struct Leftover {
    text: VecDeque<String>,
    /// The `seq` of the sealed partial reply it carries on.
    after: Seq,
    title: Option<String>,
}

#[derive(Default)]
struct Session {
    log: Vec<SessionEvent>,
    subscribers: Vec<UnboundedSender<Update>>,
    open: Option<Open>,
    /// Words a stopped reply did not get to, for continue.
    leftover: Option<Leftover>,
    titled: bool,
    archived: bool,
    /// Events a read of the log passes over, by `seq`.
    passed_over: std::collections::BTreeSet<Seq>,
}

#[derive(Default)]
struct Inner {
    models: ModelCatalog,
    refuse_models: Option<HostError>,
    created: Vec<NewSession>,
    /// Whether a new session takes the components text.
    takes_components: bool,
    /// Whether the model can find the widget tier.
    finds_widgets: bool,
    refuse_create: Option<HostError>,
    refuse_resume: Option<HostError>,
    refuse_list: Option<HostError>,
    /// The next rename, archive or fork fails with this.
    refuse_write: Option<HostError>,
    refuse_send: Option<HostError>,
    refuse_answer: Option<HostError>,
    /// Sessions whose stream never sends anything.
    stalled: std::collections::BTreeSet<SessionId>,
    /// Whether list answers wait for `release_lists`, and those waiting.
    hold_lists: bool,
    held_lists: Vec<futures::channel::oneshot::Sender<()>>,
    /// Whether the next rename's or archive's answer waits for `release_write`, and the
    /// one waiting.
    hold_write: bool,
    held_write: Option<futures::channel::oneshot::Sender<()>>,
    script: VecDeque<ScriptedReply>,
    sessions: BTreeMap<SessionId, Session>,
    next_session: u32,
    next_turn: u32,
    next_step: u32,
    next_call: u32,
    clock: u64,
    answers: Vec<(SessionId, QuestionId, conversation_model::Reply)>,
    remembered: Vec<Option<Remember>>,
    play_through: bool,
    /// Whether a sent reply is written to its end at once.
    play_sends: bool,
    /// The reply to any prompt once the script runs out.
    standing: Option<ScriptedReply>,
    /// Every artifact's versions, oldest first.
    artifacts: BTreeMap<conversation_model::schema::ArtifactId, Vec<artifacts::Version>>,
    artifact_reads: usize,
    refused_reads: usize,
    /// How user-action tokens are minted, if they are.
    user_actions: Option<crate::UserActions>,
    /// Refusals of the next reads of a session's updates, one each.
    refuse_follow: Vec<HostError>,
    /// Every target a token was asked for ahead, and how many were let go.
    held: (Vec<crate::ActionTarget>, usize),
    /// Whether the person can act on shown components.
    takes_actions: bool,
    /// Every answer to an ask call and the token it carried.
    answer_tokens: Vec<(
        conversation_model::schema::CallId,
        Option<crate::UserActionToken>,
    )>,
    /// Every action taken, with its token.
    actions: Vec<(conversation_model::ComponentAction, crate::UserActionToken)>,
    /// The display calls whose component has taken its action.
    acted: std::collections::BTreeSet<conversation_model::schema::CallId>,
    /// The call whose input each session's open reply is streaming, by
    /// the id it will be recorded with.
    streaming: BTreeMap<SessionId, conversation_model::schema::CallId>,
    /// The other calls each waiting batch approval covers, in order.
    batches: BTreeMap<
        conversation_model::schema::ApprovalId,
        Vec<(conversation_model::schema::CallId, ScriptedTool)>,
    >,
}

/// A host that plays scripted replies. Cheap to clone; clones share state.
#[derive(Clone, Default)]
pub struct ScriptedHost {
    inner: Rc<RefCell<Inner>>,
}

impl ScriptedHost {
    /// A host with nothing scripted.
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue a reply for the next prompt sent to any session.
    pub fn script(&self, reply: ScriptedReply) -> &Self {
        self.inner.borrow_mut().script.push_back(reply);
        self
    }

    /// The connection drops: every open stream ends. Sessions and their
    /// logs stay; subscribing again resumes them.
    pub fn disconnect(&self) {
        for session in self.inner.borrow_mut().sessions.values_mut() {
            session.subscribers.clear();
        }
    }

    /// The host compacts the session: older messages are no longer shown to
    /// the model, and `note` says so.
    pub fn compact(&self, session: &SessionId, note: &str) {
        let mut inner = self.inner.borrow_mut();
        let through = inner
            .sessions
            .get(session)
            .map_or(0, |s| s.log.len() as Seq);
        inner.emit(session, None, None, compacted(through, note));
    }

    /// Every create request so far, oldest first.
    pub fn created(&self) -> Vec<NewSession> {
        self.inner.borrow().created.clone()
    }

    /// Take the components text on a new session, as a host whose wire
    /// carries it does. Off by default.
    pub fn take_components(&self, takes: bool) {
        self.inner.borrow_mut().takes_components = takes;
    }

    /// Offer the widget tier through `find_widget`, as an engine whose
    /// preset lists it does. Off by default.
    pub fn find_widgets(&self, finds: bool) {
        self.inner.borrow_mut().finds_widgets = finds;
    }

    /// Whether the model can find the widget tier.
    pub(crate) fn finds(&self) -> bool {
        self.inner.borrow().finds_widgets
    }

    /// Whether a new session takes the components text.
    pub(crate) fn takes(&self) -> bool {
        self.inner.borrow().takes_components
    }

    /// Refuse the next list with this error.
    pub fn refuse_list(&self, error: HostError) {
        self.inner.borrow_mut().refuse_list = Some(error);
    }

    /// Refuse the next continue with this error.
    pub fn refuse_resume(&self, error: HostError) {
        self.inner.borrow_mut().refuse_resume = Some(error);
    }

    /// Refuse the next create with this error.
    pub fn refuse_create(&self, error: HostError) {
        self.inner.borrow_mut().refuse_create = Some(error);
    }

    /// Offer these models.
    pub fn set_models(&self, models: ModelCatalog) {
        self.inner.borrow_mut().models = models;
    }

    /// Stream up to `words` more words of every open reply. Returns whether
    /// any reply is still open.
    pub fn pump(&self, words: usize) -> bool {
        let ids: Vec<SessionId> = self.inner.borrow().sessions.keys().cloned().collect();
        for id in ids {
            for _ in 0..words {
                if !self.inner.borrow_mut().write_word(&id) {
                    break;
                }
            }
        }
        self.is_busy()
    }

    /// From now on, what happens is at `ms` (since the epoch) and after.
    /// Never sets it back.
    pub fn set_time(&self, ms: u64) {
        let mut inner = self.inner.borrow_mut();
        inner.clock = inner.clock.max(ms.saturating_sub(EPOCH_MS));
    }

    /// Stream every open reply to its end.
    /// A reply that waits for an approval stays open until it is decided.
    pub fn finish(&self) {
        while self.pump(64) && self.progressing() {}
    }

    /// Whether any open reply can write more without the person.
    fn progressing(&self) -> bool {
        let inner = self.inner.borrow();
        inner
            .sessions
            .iter()
            .any(|(id, session)| session.open.is_some() && !inner.waits(id))
    }

    /// Whether a reply in this session waits for the person's approval.
    pub fn is_waiting(&self, session: &SessionId) -> bool {
        self.inner.borrow().waits(session)
    }

    /// Whether any reply is open.
    pub fn is_busy(&self) -> bool {
        let inner = self.inner.borrow();
        inner
            .sessions
            .values()
            .any(|session| session.open.is_some())
    }

    /// A session's durable log so far.
    pub fn events(&self, session: &SessionId) -> Vec<SessionEvent> {
        let inner = self.inner.borrow();
        inner
            .sessions
            .get(session)
            .map(|s| s.log.clone())
            .unwrap_or_default()
    }

    /// How many streams of updates are open now, in every session: an
    /// engine allows an app only so many.
    pub fn following(&self) -> usize {
        let inner = self.inner.borrow();
        let open = inner.sessions.values().flat_map(|s| &s.subscribers);
        open.filter(|sender| !sender.is_closed()).count()
    }

    /// The sessions created so far, oldest first.
    pub fn sessions(&self) -> Vec<SessionId> {
        self.inner.borrow().sessions.keys().cloned().collect()
    }

    fn call<T: 'static>(
        &self,
        f: impl FnOnce(&mut Inner) -> Result<T, HostError>,
    ) -> HostFuture<T> {
        let result = f(&mut self.inner.borrow_mut());
        future::ready(result).boxed_local()
    }
}

impl Inner {
    fn session(&mut self, id: &SessionId) -> Result<&mut Session, HostError> {
        self.sessions
            .get_mut(id)
            .ok_or_else(|| HostError::new("not_found", "No such session."))
    }

    fn turn_id(&mut self) -> TurnId {
        self.next_turn += 1;
        TurnId::new(format!("trn_{:04}", self.next_turn))
    }

    fn start_step(&mut self, session: &SessionId, turn: &TurnId) -> StepId {
        self.next_step += 1;
        let step = StepId::new(format!("stp_{:04}", self.next_step));
        let start = Event::StepStart(StepStart {
            purpose: Purpose::Reply,
            model: "scripted".into(),
            params: Params {
                max_output_tokens: 2048,
                reasoning: Reasoning::Off,
                options: BTreeMap::new(),
            },
            tools: None,
            memory_policy: None,
        });
        self.emit(session, Some(turn), Some(&step), start);
        step
    }

    /// Append an event to the log and send it to every subscriber.
    fn emit(
        &mut self,
        id: &SessionId,
        turn: Option<&TurnId>,
        step: Option<&StepId>,
        event: Event,
    ) -> Seq {
        self.clock += 10;
        let at = EPOCH_MS + self.clock;
        let Some(session) = self.sessions.get_mut(id) else {
            return 0;
        };
        let seq = session.log.len() as Seq + 1;
        let event = SessionEvent {
            session: id.clone(),
            seq,
            at,
            turn: turn.cloned(),
            step: step.cloned(),
            event,
        };
        session.log.push(event.clone());
        let update = Update::from(event);
        session
            .subscribers
            .retain(|sender| sender.unbounded_send(update.clone()).is_ok());
        seq
    }

    /// Write one word of the session's open reply, or end it. Returns whether
    /// the reply is still open.
    fn write_word(&mut self, id: &SessionId) -> bool {
        if self.write_tool(id) {
            // A call that waits stops the words until it is decided.
            return !self.waits(id);
        }
        if self.fail_due(id) {
            return self.fail_reply(id);
        }
        let Some(session) = self.sessions.get_mut(id) else {
            return false;
        };
        let after_seq = session.log.len() as Seq;
        let Some(open) = session.open.as_mut() else {
            return false;
        };
        let has_reasoning = !open.written_reasoning.is_empty() || !open.reasoning.is_empty();
        let (kind, block, word) = if let Some(word) = open.reasoning.pop_front() {
            open.written_reasoning.push_str(&word);
            (DeltaKind::Reasoning, 0, word)
        } else if let Some(word) = open.text.pop_front() {
            open.written_text.push_str(&word);
            (DeltaKind::Text, u32::from(has_reasoning), word)
        } else {
            self.end_reply(id);
            return false;
        };
        let update = Update::from(LiveDelta {
            session: id.clone(),
            turn: open.turn.clone(),
            step: open.step.clone(),
            after_seq,
            block,
            kind,
            text: word,
            call: None,
            tool: None,
        });
        session
            .subscribers
            .retain(|sender| sender.unbounded_send(update.clone()).is_ok());
        true
    }
}
