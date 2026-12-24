// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The conversation kit's host on the SDK's agents interface.
//!
//! [`SdkHost`] maps each [`ConversationHost`] method one to one onto the
//! SDK's `sessions.*` calls, under the app's own token, and turns a session
//! stream into the kit's [`Update`]s. The event types are the SDK's
//! re-export of the harness schema, the same crate the kit folds, so events
//! pass through unchanged.
//!
//! What the app adds to each turn, the person's date, language and
//! whether they share their location, comes from a
//! [`TurnContext`] the app hands over with [`SdkHost::with_turn_context`].

use conversation_host::{
    ActionTarget, ClientChannel as _, ClientOutcome, ConversationHost, ForkAt, HostFuture,
    NewSession, SessionEntry, SessionHead, SessionQuery, UpdateStream, UserActions,
};
pub use conversation_host::{AppTool, SessionTools, ToolsEvent};
use conversation_model::schema::{
    ApprovalId, ArtifactId, Block, CallId, Decision, ForkReason, QuestionId, Remember, Seq,
    SessionId, ToolSpec, Value,
};
use conversation_model::{
    Availability, ComponentAction, ModelCatalog, ModelOption, Offer, Reply, Update, display_name,
};
pub use errors::{availability, host_error};
use futures::{FutureExt as _, StreamExt as _, stream};
use isonomic_client::{Agents, Models};
use isonomic_proto::agents::{
    AnswerQuestion, ClientToolResult, CreateSession, DecideApproval, DecisionInput, ForkPoint,
    ListSessions, PresetId,
};
pub use wire::cross;

pub mod artifacts;
mod channel;
mod context;
mod errors;
mod files;
pub mod found;
mod next;
mod presets;
pub mod unsent;
mod user_actions;
mod wire;
pub use channel::SdkChannel;
pub use context::{TurnContext, TurnContextSource};
pub use files::SdkFiles;
pub use next::{Next, next};
use presets::Ready;
pub use presets::{CONFLICT, Drafts, KeptPreset, KeptPresets, LEASE, PresetDraft, PresetStore};

/// The SDK's revision of the session event schema.
use isonomic_proto::agents::schema as sdk;
use isonomic_proto::models::ModelState;

/// A conversation host on the SDK's agents interface.
#[derive(Clone)]
pub struct SdkHost {
    agents: Ready,
    models: Option<Models>,
    user_actions: Option<user_actions::Tokens>,
    context: Option<TurnContextSource>,
}

impl SdkHost {
    /// A host over the agents interface of the app's scoped client.
    pub fn new(agents: Agents) -> Self {
        Self {
            agents: Ready::new(agents),
            models: None,
            user_actions: None,
            context: None,
        }
    }

    /// Read the person's turn context from `context` for each session
    /// created and each message sent. Without it, a session never shares
    /// the person's location.
    pub fn with_turn_context(mut self, context: TurnContextSource) -> Self {
        self.context = Some(context);
        self
    }

    /// The context for the turn being sent now.
    fn turn_context(&self) -> TurnContext {
        self.context.as_ref().map(|read| read()).unwrap_or_default()
    }

    /// Ask for the window's user-action token when the person decides an
    /// approval, answers or skips a question, answers an ask with values or
    /// acts on a shown component. Without it these go without one, and the
    /// engine refuses them (`missing_user_action`).
    pub fn with_user_actions(mut self, user_actions: UserActions) -> Self {
        self.user_actions = Some(user_actions::Tokens::new(user_actions));
        self
    }

    /// Run new sessions on the app's own presets where they ask for the one
    /// those come from, and have the engine hold them before any request
    /// about a session.
    pub fn with_presets(mut self, presets: KeptPresets) -> Self {
        self.agents.presets = Some(presets);
        self
    }

    /// Also list models, through the app's `models` interface.
    pub fn with_models(mut self, models: Models) -> Self {
        self.models = Some(models);
        self
    }

    fn channel(&self) -> SdkChannel {
        SdkChannel::over(self.agents.clone())
    }
}

impl ConversationHost for SdkHost {
    fn takes_components(&self) -> bool {
        true
    }

    /// What the engine's chat preset lists. It offers four of the five
    /// core asks, not `ask_amount`, and no `find_widget` (requests O30 and
    /// O33): the model is told of none it could not call.
    fn offer(&self, component: &str) -> Offer {
        match (component, Offer::by_spec(component)) {
            ("ask_amount", _) | (_, Offer::Found) => Offer::Never,
            (_, offer) => offer,
        }
    }

    fn takes_actions(&self) -> bool {
        true
    }

    fn act(&self, session: &SessionId, action: ComponentAction) -> HostFuture<()> {
        self.send_action(session, action)
    }

    fn hold_action(&self, session: &SessionId, target: ActionTarget) {
        if let Some(tokens) = &self.user_actions {
            tokens.hold(session, target);
        }
    }

    fn release_action(&self) {
        if let Some(tokens) = &self.user_actions {
            tokens.release();
        }
    }

    fn create(&self, request: NewSession) -> HostFuture<SessionId> {
        let agents = self.agents.get();
        // The engine adds the date, time zone and language to every turn
        // from the person's locale, and their location only in a session
        // created with the opt-in; the opt-in is fixed when it is created.
        // TODO(isonomic-sdk, requests O25): no call changes a session's
        // location opt-in later; send a changed opt-in once one does.
        // `sessions.create` takes no response style either, so the
        // context carries none and no app shows a setting for one.
        let context = self.turn_context();
        let (presets, models) = (self.agents.presets.clone(), self.models.clone());
        async move {
            let agents = agents.await?;
            let mut preset = request.preset;
            if let Some(presets) = presets {
                preset = presets
                    .pick(preset, request.model.as_deref(), models)
                    .await?;
            }
            // `model` overrides the preset's for this session; `None` keeps it.
            let request = CreateSession {
                preset: PresetId::new(preset),
                title: request.title,
                location_opt_in: context.location,
                model: request.model,
                components: request.components,
                // The kit draws one approval over several calls.
                batch: true,
                project: None,
            };
            let id: sdk::SessionId = agents.create_with(request).await.map_err(host_error)?;
            cross(&id)
        }
        .boxed_local()
    }

    fn send(&self, session: &SessionId, content: Vec<Block>) -> HostFuture<()> {
        let (agents, session) = (self.agents.before_stop(session), session.clone());
        // TODO(isonomic-sdk, requests O25): `sessions.send` has no field for
        // the turn's date or language; the engine adds its own date
        // and language from the person's locale. Send `self.turn_context()`
        // with the message once it has them.
        async move {
            agents
                .await?
                .send(&cross(&session)?, cross(&content)?)
                .await
                .map(|_queued| ())
                .map_err(host_error)
        }
        .boxed_local()
    }

    fn resume(&self, session: &SessionId) -> HostFuture<()> {
        let (agents, session) = (self.agents.before_stop(session), session.clone());
        async move {
            agents
                .await?
                .continue_reply(&cross(&session)?)
                .await
                .map_err(host_error)
        }
        .boxed_local()
    }

    fn cancel(&self, session: &SessionId) -> HostFuture<()> {
        let (agents, session) = (self.agents.stop(session), session.clone());
        async move {
            let agents = agents.await;
            agents.cancel(&cross(&session)?).await.map_err(host_error)
        }
        .boxed_local()
    }

    fn rename(&self, session: &SessionId, title: String) -> HostFuture<()> {
        let (agents, session) = (self.agents.get(), session.clone());
        async move {
            agents
                .await?
                .rename(&cross(&session)?, &title)
                .await
                .map_err(host_error)
        }
        .boxed_local()
    }

    fn list(&self, query: SessionQuery) -> HostFuture<Vec<SessionEntry>> {
        let agents = self.agents.now();
        async move {
            // Page through until the list is complete, or `limit` is reached:
            // the engine sends at most a page at a time.
            let wanted = (query.limit > 0).then_some(query.limit as usize);
            let mut items = Vec::new();
            let mut cursor = None;
            loop {
                let filter = ListSessions {
                    archived: Some(query.archived),
                    text: query.text.clone(),
                    cursor: cursor.take(),
                    ..Default::default()
                };
                let (page, next) = agents.list(filter).await.map_err(host_error)?;
                let empty = page.is_empty();
                items.extend(page);
                let full = wanted.is_some_and(|wanted| items.len() >= wanted);
                match next {
                    Some(next) if !full && !empty => cursor = Some(next),
                    _ => break,
                }
            }
            if let Some(wanted) = wanted {
                items.truncate(wanted);
            }
            items
                .into_iter()
                .map(|summary| {
                    Ok(SessionEntry {
                        id: cross(&summary.id)?,
                        title: summary.title,
                        created_at: summary.created_at,
                        updated_at: summary.updated_at,
                        archived: summary.archived,
                        model: summary.model,
                        forked_from: match summary.forked_from {
                            Some(f) => Some((cross(&f.session)?, f.seq)),
                            None => None,
                        },
                    })
                })
                .collect()
        }
        .boxed_local()
    }

    fn fork(&self, session: &SessionId, at: ForkAt, reason: ForkReason) -> HostFuture<SessionId> {
        let (agents, session) = (self.agents.get(), session.clone());
        async move {
            let at = match at {
                ForkAt::Before(turn) => ForkPoint::BeforeTurn(cross(&turn)?),
                ForkAt::After(turn) => ForkPoint::AfterTurn(cross(&turn)?),
            };
            let forked: sdk::SessionId = agents
                .await?
                .fork(&cross(&session)?, at, Some(cross(&reason)?))
                .await
                .map_err(host_error)?;
            cross(&forked)
        }
        .boxed_local()
    }

    fn availability(&self, model: &str) -> HostFuture<Availability> {
        let (models, model) = (self.models.clone(), model.to_owned());
        async move {
            let Some(models) = models else {
                return Ok(Availability::Unknown);
            };
            let detail = models.info(&model).await.map_err(host_error)?;
            Ok(availability(detail.state))
        }
        .boxed_local()
    }

    fn archive(&self, session: &SessionId, archived: bool) -> HostFuture<()> {
        let (agents, session) = (self.agents.get(), session.clone());
        async move {
            agents
                .await?
                .archive(&cross(&session)?, archived)
                .await
                .map_err(host_error)
        }
        .boxed_local()
    }

    fn models(&self) -> HostFuture<ModelCatalog> {
        let models = self.models.clone();
        async move {
            let Some(models) = models else {
                return Ok(ModelCatalog::default());
            };
            let listed = models.list().await.map_err(host_error)?;
            let recommended = listed
                .iter()
                .find(|m| m.recommended && m.supports("chat"))
                .map(|m| m.id.clone());
            let mut options = Vec::new();
            for model in listed.into_iter().filter(|m| m.supports("chat")) {
                // A hosted model has no file and is always ready when listed;
                // a provider can list hundreds, so none is asked for. A local
                // one whose state cannot be read is offered as unknown, never
                // as installed.
                let state = match model.remote {
                    true => Some(ModelState::Ready),
                    false => models.info(&model.id).await.map(|d| d.state).ok(),
                };
                options.push(ModelOption {
                    id: model.id,
                    name: display_name(&model.name),
                    remote: model.remote,
                    availability: state.map_or(Availability::Unknown, availability),
                });
            }
            Ok(ModelCatalog::new(options, recommended))
        }
        .boxed_local()
    }

    fn decide(
        &self,
        session: &SessionId,
        approval: &ApprovalId,
        decision: Decision,
    ) -> HostFuture<()> {
        self.decide_remembering(session, approval, decision, None)
    }

    fn decide_remembering(
        &self,
        session: &SessionId,
        approval: &ApprovalId,
        decision: Decision,
        remember: Option<Remember>,
    ) -> HostFuture<()> {
        let (agents, session, approval) = (self.agents.get(), session.clone(), approval.clone());
        // Deny-safe: only a clear allow allows.
        let decision = match decision {
            Decision::Allow => DecisionInput::Allow,
            _ => DecisionInput::Deny,
        };
        // Only an allow is remembered, and "once" is no memory at all.
        let remember = match (&decision, remember) {
            (DecisionInput::Allow, Some(kept @ (Remember::Session | Remember::Always))) => {
                Some(kept)
            }
            _ => None,
        };
        let token = self.token(&session, ActionTarget::Approval(approval.clone()));
        async move {
            let token = token.await?;
            agents
                .await?
                .decide_with(DecideApproval {
                    session: cross(&session)?,
                    approval: cross(&approval)?,
                    decision,
                    user_action: token,
                    remember: remember.as_ref().map(cross).transpose()?,
                })
                .await
                .map_err(host_error)
        }
        .boxed_local()
    }

    fn answer(&self, session: &SessionId, question: &QuestionId, reply: Reply) -> HostFuture<()> {
        let (selected, text, skipped) = match reply {
            Reply::Answered { selected, text } => (selected, text, false),
            // A skip and a new message are no answer, never a guess.
            Reply::Skipped | Reply::MovedOn | Reply::Given(_) => (Vec::new(), None, true),
        };
        let (session, question) = (session.clone(), question.clone());
        // The engine asks for a token on a skip too.
        let token = self.token(&session, ActionTarget::Question(question.clone()));
        let agents = self.agents.get();
        async move {
            let answer = AnswerQuestion {
                session: cross(&session)?,
                question: cross(&question)?,
                selected,
                text,
                skipped,
                user_action: token.await?,
            };
            agents.await?.answer(answer).await.map_err(host_error)
        }
        .boxed_local()
    }

    fn artifact(
        &self,
        _session: &SessionId,
        artifact: &ArtifactId,
        version: u32,
    ) -> HostFuture<Vec<u8>> {
        let (agents, artifact) = (self.agents.get(), artifact.clone());
        async move {
            let found = agents
                .await?
                .artifact(&cross(&artifact)?, Some(version))
                .await;
            found.map(|found| found.bytes.0).map_err(host_error)
        }
        .boxed_local()
    }

    fn register_tools(&self, session: &SessionId, specs: Vec<ToolSpec>) -> HostFuture<()> {
        self.channel().register(session, specs)
    }

    fn tool_result(
        &self,
        session: &SessionId,
        call: &CallId,
        outcome: ClientOutcome,
    ) -> HostFuture<()> {
        self.channel().result(session, call, outcome)
    }

    fn answer_call(&self, session: &SessionId, call: &CallId, answer: Value) -> HostFuture<()> {
        let (session, call) = (session.clone(), call.clone());
        let agents = self.agents.get();
        // An answer with no values (a skip, a move on) needs no token.
        let given = answer.get("answered") == Some(&Value::Bool(true));
        let token = given.then(|| self.token(&session, ActionTarget::Result(call.clone())));
        async move {
            let result = ClientToolResult {
                session: cross(&session)?,
                call: cross(&call)?,
                content: cross(&vec![Block::Json { value: answer }])?,
                error: None,
                user_action: match token {
                    Some(token) => token.await?,
                    None => None,
                },
            };
            agents.await?.tool_result(result).await.map_err(host_error)
        }
        .boxed_local()
    }

    fn head(&self, session: &SessionId) -> HostFuture<SessionHead> {
        let (agents, session) = (self.agents.get(), session.clone());
        async move {
            let now = agents
                .await?
                .open(&cross(&session)?)
                .await
                .map_err(host_error)?;
            Ok(SessionHead {
                seq: now.summary.last_seq,
                turn_open: now.turn_open.is_some(),
            })
        }
        .boxed_local()
    }

    fn subscribe(&self, session: &SessionId, from_seq: Seq) -> HostFuture<UpdateStream> {
        let (agents, session) = (self.agents.get(), session.clone());
        async move {
            let session: sdk::SessionId = cross(&session)?;
            let agents = agents.await?;
            let stream = agents
                .subscribe(&session, from_seq)
                .await
                .map_err(host_error)?;
            let updates = stream::unfold(Some((stream, agents, session)), |state| async move {
                let (mut stream, agents, session) = state?;
                loop {
                    match next(stream.next().await?) {
                        Next::Update(update) => {
                            // Nothing follows an end.
                            let rest =
                                (update != Update::Ended).then_some((stream, agents, session));
                            return Some((update, rest));
                        }
                        // The stream fell behind and closed after its last
                        // event: read on from there on a new one. If that
                        // fails, end, and the view follows again.
                        Next::Again(after) => {
                            drop(stream);
                            stream = agents.subscribe(&session, after).await.ok()?;
                        }
                        Next::Skip => {}
                        Next::Stop => return None,
                    }
                }
            });
            Ok(updates.boxed_local())
        }
        .boxed_local()
    }
}
