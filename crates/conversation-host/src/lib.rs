// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The conversation kit's one way in.
//!
//! Every binding reaches the platform through [`ConversationHost`] and
//! nothing else: the kit never opens a socket. Its methods mirror the SDK's
//! agents interface (`sessions.create`, `send`, `continue`, `cancel`,
//! `rename`, `fork`, `subscribe`, `approvals.decide`), so the SDK adapter is a thin mapping. Until that
//! adapter lands, [`ScriptedHost`] plays scripted replies with real events;
//! [`FixtureHost`] plays a recorded log, for the gallery.

mod actions;
pub mod files;
mod fixture;
pub mod found;
pub mod inference;
pub mod kept;
pub mod library;
mod read;
mod scripted;
mod tools;
pub mod unsent;
pub mod workers;

pub use actions::{ActionTarget, UserActionToken, UserActions, missing_user_action};
pub use files::{FileStore, MemoryFiles};
pub use fixture::FixtureHost;
pub use inference::{InferenceSource, MemoryInference};
pub use kept::{
    ArtifactKind, ArtifactStore, Artifacts, MemoryArtifacts, every_session, forks_reach, origins,
};
pub use read::read_conversation;
pub use tools::{
    AppTool, ClientChannel, ClientOutcome, HostChannel, SessionTools, ToolsEvent, UNKNOWN_TOOL,
    Wait,
};
pub use unsent::{MemoryUnsent, UnsentStore, WaitingMessage, WaitingState};
pub use workers::{MemoryWorkers, WorkerSource};

pub use scripted::{
    Failure, ScriptedArtifact, ScriptedHost, ScriptedKit, ScriptedQuestion, ScriptedReply,
    ScriptedTool,
};

use conversation_model::schema::{
    ApprovalId, ArtifactId, Block, CallId, Decision, ForkReason, QuestionId, Remember, Seq,
    SessionId, ToolSpec, TurnId, Value,
};
use conversation_model::{Availability, ComponentAction, ModelCatalog, Offer, Reply, Update};
use futures::FutureExt as _;
use futures::future::LocalBoxFuture;
use futures::stream::LocalBoxStream;
use std::fmt;

/// A host's answer to a request.
pub type HostFuture<T> = LocalBoxFuture<'static, Result<T, HostError>>;

/// A session's updates: first the durable events after the requested `seq`,
/// then new events and live deltas as they happen, with no duplicate. An
/// event the host can never deliver (too large to send, or malformed) is
/// passed over and reported as an `Update::Gap` in its place; every other
/// event arrives in order.
pub type UpdateStream = LocalBoxStream<'static, Update>;

/// Why a host refused a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostError {
    /// A stable code, such as `not_found` or `continue_refused`.
    pub code: String,
    /// A short readable sentence.
    pub message: String,
}

impl HostError {
    /// An error with a code and a message.
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for HostError {}

/// What a new session runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NewSession {
    /// The preset's id, owned by the app that mounts the kit.
    pub preset: String,
    /// A title to start with, if any.
    pub title: Option<String>,
    /// The model to run on, overriding the preset's; `None` uses the
    /// preset's model.
    pub model: Option<String>,
    /// What the model is told of the components the app draws: the text
    /// `conversation_model::components` builds. Sent only to a host that
    /// [takes it](ConversationHost::takes_components).
    pub components: Option<String>,
}

/// One session in a list, newest activity first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionEntry {
    /// The session.
    pub id: SessionId,
    /// Its title, once it has one.
    pub title: Option<String>,
    /// When it was created, in milliseconds since the epoch.
    pub created_at: u64,
    /// When it last changed, in milliseconds since the epoch.
    pub updated_at: u64,
    /// Whether it is archived.
    pub archived: bool,
    /// The model picked when it was created; `None` when the preset's runs.
    pub model: Option<String>,
    /// The session it was forked from and the last `seq` of that session it
    /// shares; `None` for a session that is not a fork.
    pub forked_from: Option<(SessionId, Seq)>,
}

/// How far a session's log goes, and whether its last turn is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionHead {
    /// The last durable event's `seq`; 0 when there is none.
    pub seq: Seq,
    /// Whether a turn is open.
    pub turn_open: bool,
}

/// Where a fork leaves its parent: at a turn boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ForkAt {
    /// Share everything before this turn, not the turn itself.
    Before(TurnId),
    /// Share everything up to and including this turn.
    After(TurnId),
}

/// Which sessions to list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionQuery {
    /// Archived ones instead of the others.
    pub archived: bool,
    /// Only those whose title contains this text.
    pub text: Option<String>,
    /// At most this many; 0 means every one (the host pages through them).
    pub limit: u32,
}

/// The platform, as the conversation kit sees it.
///
/// Requests resolve on the foreground; what they cause arrives on the
/// session's [`UpdateStream`], never in the reply.
pub trait ConversationHost {
    /// Create a session.
    fn create(&self, request: NewSession) -> HostFuture<SessionId>;

    /// Send the person's input. Opens a turn, or queues behind the open one.
    fn send(&self, session: &SessionId, content: Vec<Block>) -> HostFuture<()>;

    /// Extend the last reply that stopped early (stopped or cut off).
    fn resume(&self, session: &SessionId) -> HostFuture<()>;

    /// Stop the open turn. The partial reply is kept. Safe to repeat.
    fn cancel(&self, session: &SessionId) -> HostFuture<()>;

    /// Rename the session.
    fn rename(&self, session: &SessionId, title: String) -> HostFuture<()>;

    /// The caller's sessions, most recently changed first.
    fn list(&self, query: SessionQuery) -> HostFuture<Vec<SessionEntry>>;

    /// A new session that shares this one's history up to `at`. Its own log
    /// starts with `forked`, naming the parent and the last `seq` shared;
    /// the shared turns stay in the parent's log.
    fn fork(&self, session: &SessionId, at: ForkAt, reason: ForkReason) -> HostFuture<SessionId>;

    /// Archive a session, or bring it back.
    fn archive(&self, session: &SessionId, archived: bool) -> HostFuture<()>;

    /// Archive several sessions, such as every one an app lists. Each is
    /// tried, even after one fails: those that could be archived stay
    /// archived. The answer is the first refusal, if any, saying how many
    /// were refused. Hosts with no batch call archive them one at a time.
    fn archive_many(&self, sessions: &[SessionId]) -> HostFuture<()> {
        let requests: Vec<_> = sessions
            .iter()
            .map(|session| self.archive(session, true))
            .collect();
        async move {
            let refused: Vec<HostError> = futures::future::join_all(requests)
                .await
                .into_iter()
                .filter_map(Result::err)
                .collect();
            match refused.first() {
                None => Ok(()),
                Some(first) if refused.len() == 1 => Err(first.clone()),
                Some(first) => Err(HostError::new(
                    first.code.clone(),
                    format!("{} ({} sessions refused)", first.message, refused.len()),
                )),
            }
        }
        .boxed_local()
    }

    /// The chat models the caller may use, with whether each can answer now.
    fn models(&self) -> HostFuture<ModelCatalog>;

    /// One model's availability now. The window owns downloads; an app
    /// watches a model it asked for by asking this while it is on its way.
    fn availability(&self, model: &str) -> HostFuture<Availability>;

    /// Answer an approval the session asked for, as the person chose. Only a
    /// clear `Allow` allows; anything else is a denial. The answer arrives
    /// on the session's stream as `approval.decision`.
    fn decide(
        &self,
        session: &SessionId,
        approval: &ApprovalId,
        decision: Decision,
    ) -> HostFuture<()>;

    /// Answer an approval and say how long an allow may be remembered:
    /// for this session or always. The engine holds it to what the request
    /// offered. A denial, or `None`, is remembered for nothing. Hosts that
    /// cannot remember answer once, which only asks again later.
    fn decide_remembering(
        &self,
        session: &SessionId,
        approval: &ApprovalId,
        decision: Decision,
        remember: Option<Remember>,
    ) -> HostFuture<()> {
        let _ = remember;
        self.decide(session, approval, decision)
    }

    /// Reply to a question the model asked the person (`questions.answer`).
    /// Only ever with the person's input; a skip or a new message is sent
    /// as no answer, never as a guess.
    fn answer(&self, session: &SessionId, question: &QuestionId, reply: Reply) -> HostFuture<()>;

    /// Whether a new session takes the components text
    /// ([`NewSession::components`]). A host that cannot send it says no,
    /// and the view leaves it out.
    fn takes_components(&self) -> bool {
        false
    }

    /// How the engine behind this host lets the model call a show or ask
    /// component, so the components text names none it cannot. Core ones
    /// always; one of the widget tier never, unless the host says its
    /// engine offers `find_widget` for it.
    fn offer(&self, component: &str) -> Offer {
        match Offer::by_spec(component) {
            Offer::Found => Offer::Never,
            offer => offer,
        }
    }

    /// Offer the session the app's own tools, such as its ask tools
    /// (`tools.register_client`). Replaces any offered before.
    fn register_tools(&self, session: &SessionId, specs: Vec<ToolSpec>) -> HostFuture<()> {
        let _ = (session, specs);
        Box::pin(std::future::ready(Ok(())))
    }

    /// Return what one of the app's own tools answered a call with
    /// (`tools.result`). Never an ask's: that is the person's
    /// ([`answer_call`](Self::answer_call)).
    fn tool_result(
        &self,
        session: &SessionId,
        call: &CallId,
        outcome: ClientOutcome,
    ) -> HostFuture<()> {
        let _ = (session, call, outcome);
        Box::pin(std::future::ready(Err(HostError::new(
            "unsupported",
            "This host cannot answer a tool call.",
        ))))
    }

    /// Return the person's answer to a call of one of the app's ask tools
    /// as its result (`tools.result`). Only ever with the person's input:
    /// an answer with values goes with a user-action token minted for the
    /// call ([`ActionTarget::Result`]), asked for at once, inside that
    /// input. A skip carries no values and needs none.
    fn answer_call(&self, session: &SessionId, call: &CallId, answer: Value) -> HostFuture<()> {
        let _ = (session, call, answer);
        Box::pin(std::future::ready(Err(HostError::new(
            "unsupported",
            "This host cannot answer a tool call.",
        ))))
    }

    /// Whether the person can act on a shown component through this host
    /// ([`act`](Self::act)). A host that cannot send one says no, and the
    /// view offers no action.
    fn takes_actions(&self) -> bool {
        false
    }

    /// The person's click or key press is reaching the control that answers
    /// `target`: ask the window for its token now, and keep it for what
    /// that input sends. A window gives a token only while the input is
    /// being handled, and a control reports what the person did just after.
    /// Asks nothing of the engine by itself. The caller calls
    /// [`release_action`](Self::release_action) once the input is over.
    fn hold_action(&self, session: &SessionId, target: ActionTarget) {
        let _ = (session, target);
    }

    /// The input is over: let go of a token kept and not used.
    fn release_action(&self) {}

    /// Send the person's action on a shown component: a new message that
    /// carries it ([`ComponentAction::blocks`]), with a user-action token
    /// minted for its call ([`ActionTarget::Action`]), asked for at once,
    /// inside the person's input, where its wire carries one. The engine
    /// checks it, and takes one action a
    /// component; a refused action leaves it as it was.
    fn act(&self, session: &SessionId, action: ComponentAction) -> HostFuture<()> {
        let _ = (session, action);
        Box::pin(std::future::ready(Err(HostError::new(
            "unsupported",
            "This host cannot send an action on a component.",
        ))))
    }

    /// Follow a session from just after `from_seq` (0 for everything).
    fn subscribe(&self, session: &SessionId, from_seq: Seq) -> HostFuture<UpdateStream>;

    /// How far the session's log goes now (`sessions.open`), so a reader
    /// that acts on what is open reads the whole log first. No default: a
    /// wrong one would have calls answered long ago run again.
    fn head(&self, session: &SessionId) -> HostFuture<SessionHead>;

    /// The whole body of one version of an artifact `session` wrote
    /// (`artifacts.get`). Hosts that keep no artifacts refuse.
    fn artifact(
        &self,
        session: &SessionId,
        artifact: &ArtifactId,
        version: u32,
    ) -> HostFuture<Vec<u8>> {
        let _ = (session, artifact, version);
        let refused = HostError::new("unsupported", "This host keeps no artifacts.");
        futures::future::ready(Err(refused)).boxed_local()
    }
}
