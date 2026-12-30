// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! One tool desk for an app's sessions: it offers the app's tools, hands
//! each call to its tool, and sends the answer back, whether or not a view
//! shows the session.
//!
//! An engine keeps one set of client tools a session, and offering a new
//! set replaces the last. So everything an app offers goes through one
//! [`SessionTools`]: the ask tools a person answers and the tools the app
//! runs itself, always together in one registration. It is made again when
//! either set changes, when a session opens, and, in a session the desk
//! follows, after each reconnect. A desk with only asks follows none: an
//! ask needs a view to answer it, and the view opens the session again.
//!
//! Deny-safe: a call whose tool declares effects runs only once an approval
//! for that very call was allowed. A call to a tool the app does not have
//! is answered with an error, never guessed at. An ask is never answered
//! here: only the person's input answers one.
//!
//! A call may run twice: the app can stop between a tool's work and its
//! answer, and the call is then still open at the next start. A tool that
//! writes must therefore be safe to run again with the same call, by
//! keying what it writes on the call's id.

mod serve;

use crate::{ConversationHost, HostError, HostFuture, SessionQuery};
use conversation_model::schema::{Block, CallId, ErrorInfo, SessionId, ToolSpec, TurnId};
use conversation_model::{ASK_TOOLS, ToolUse, Turn};
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures::channel::oneshot;
use futures::future::{AbortHandle, LocalBoxFuture};
use futures::{FutureExt as _, StreamExt as _};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

/// The error code of a call to a tool the app does not have.
pub const UNKNOWN_TOOL: &str = "tool.unknown";

/// What a client tool answers: the content the model reads, or why it
/// failed, in words the model and the person can read.
pub type ClientOutcome = Result<Vec<Block>, ErrorInfo>;

/// A tool the app runs itself, with nothing to draw.
pub trait AppTool {
    /// What the model is told about it. Its kind must be `client`.
    ///
    /// The effects it declares are what the person is asked about: a call
    /// with any waits for their approval, and does not run where the
    /// host's policy asks for none. So a tool that only reads what the app
    /// itself keeps declares none.
    fn spec(&self) -> ToolSpec;
    /// Whether to advertise this tool in this session. Calls still check
    /// their own access because a session can move after registration.
    fn available(&self, _session: &SessionId) -> LocalBoxFuture<'static, bool> {
        futures::future::ready(true).boxed_local()
    }
    /// Run one call of `session`. A call left without an answer when the
    /// app stopped runs again at the next start, so a tool that writes keys
    /// what it writes on [`ToolUse::call`].
    fn run(&self, session: &SessionId, call: &ToolUse) -> LocalBoxFuture<'static, ClientOutcome>;
    /// The same, for a tool that needs to know which turn the call is in.
    /// The desk calls this one.
    fn run_in_turn(
        &self,
        session: &SessionId,
        turn: Option<&TurnId>,
        call: &ToolUse,
    ) -> LocalBoxFuture<'static, ClientOutcome> {
        let _ = turn;
        self.run(session, call)
    }
    /// Whether a call run again does nothing twice, as its writes are keyed
    /// on it. The desk then runs it again when it ends without knowing what
    /// became of a request, instead of telling the model it failed.
    fn runs_again(&self) -> bool {
        false
    }
}

/// The host's side of client tools: the SDK's `tools.register_client` and
/// `tools.result`. A request goes out when its future is first polled, in
/// the order they are.
pub trait ClientChannel {
    /// Offer these tools in `session`, replacing the app's earlier ones.
    fn register(&self, session: &SessionId, specs: Vec<ToolSpec>) -> HostFuture<()>;
    /// Answer a client call.
    fn result(&self, session: &SessionId, call: &CallId, outcome: ClientOutcome) -> HostFuture<()>;
}

/// A [`ClientChannel`] over a conversation host's own calls.
pub struct HostChannel(pub Rc<dyn ConversationHost>);

impl ClientChannel for HostChannel {
    fn register(&self, session: &SessionId, specs: Vec<ToolSpec>) -> HostFuture<()> {
        self.0.register_tools(session, specs)
    }

    fn result(&self, session: &SessionId, call: &CallId, outcome: ClientOutcome) -> HostFuture<()> {
        self.0.tool_result(session, call, outcome)
    }
}

/// What a desk reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToolsEvent {
    /// A call was handed to its tool, or its answer was sent.
    Changed,
    /// The host refused a registration, a session or an answer, for good.
    Refused {
        /// The session it was in; `None` for the list of them.
        session: Option<SessionId>,
        /// Why.
        error: HostError,
    },
}

/// Waits for a while: the app's own timer.
pub type Wait = Rc<dyn Fn(Duration) -> LocalBoxFuture<'static, ()>>;

/// What a desk knows of one session.
#[derive(Default)]
struct Session {
    /// Whether the desk still serves it.
    open: bool,
    followed: bool,
    /// Ends the reading of its log, which holds one of the engine's
    /// subscriptions for as long as it runs.
    reading: Option<AbortHandle>,
    /// Whether any tools were offered in it, so an emptied set is sent too.
    offered: bool,
    /// A registration is on its way, and whether another must follow it.
    registering: bool,
    again: bool,
    /// Counts the registrations: a try that waits gives way to a newer one.
    offers: u64,
    /// Requests that go once the newest set was answered.
    waiting: Vec<oneshot::Sender<Result<(), HostError>>>,
    /// Why the last set was refused for good, told once.
    refusal: Option<HostError>,
    /// Calls handed to their tool or answered, never run twice.
    handled: HashSet<CallId>,
}

#[derive(Default)]
struct State {
    asks: Vec<ToolSpec>,
    tools: Vec<Rc<dyn AppTool>>,
    /// Each tool's spec, in the order of `tools`.
    specs: Vec<ToolSpec>,
    unknown_tool: String,
    sessions: BTreeMap<SessionId, Session>,
    running: usize,
    listeners: Vec<UnboundedSender<ToolsEvent>>,
}

impl State {
    /// Everything offered, in one set.
    fn offer(&self) -> Vec<ToolSpec> {
        self.asks.iter().chain(&self.specs).cloned().collect()
    }

    fn tool(&self, name: &str) -> Option<(Rc<dyn AppTool>, &ToolSpec)> {
        let at = self.specs.iter().position(|spec| spec.name == name)?;
        Some((self.tools[at].clone(), &self.specs[at]))
    }

    fn is_ask(&self, turn: &Turn, call: &ToolUse) -> bool {
        turn.ask_for(&call.call).is_some()
            || ASK_TOOLS.contains(&call.tool.as_str())
            || self.asks.iter().any(|spec| spec.name == call.tool)
    }

    /// Whether a call may run now. One that declares effects, or whose tool
    /// does, runs only once an approval for it was allowed; one whose
    /// approval waits or was refused does not.
    fn may_run(&self, turn: &Turn, call: &ToolUse) -> bool {
        match turn.approval_for(&call.call) {
            Some(approval) => approval.allowed(),
            None => {
                let declared = self.tool(&call.tool).map(|(_, spec)| &spec.effects);
                call.effects.is_empty() && declared.is_none_or(|effects| effects.is_empty())
            }
        }
    }
}

struct Inner {
    host: Rc<dyn ConversationHost>,
    channel: Rc<dyn ClientChannel>,
    wait: Wait,
    work: UnboundedSender<LocalBoxFuture<'static, ()>>,
    state: RefCell<State>,
}

/// The tool desk. Clones share it.
#[derive(Clone)]
pub struct SessionTools(Rc<Inner>);

/// A dropped connection, a call that went unanswered, an engine whose
/// database is not up yet, or updates read too slowly: tried again.
fn transient(code: &str) -> bool {
    matches!(
        code,
        "disconnected" | "timed_out" | "internal" | "overflowed"
    )
}

/// How often a call that [runs again](AppTool::runs_again) does so while the
/// host is there but does not answer: about half a minute. While it is away
/// the model could not be told anyway.
const RUNS: u32 = 8;

/// A quarter second, doubling with each try, at most eight seconds.
fn backoff(tries: u32) -> Duration {
    Duration::from_millis(250 << tries.min(5))
}

/// `request`, once `offered` says the host has the tools. Never answered,
/// when the desk's work was dropped, it goes as it is.
fn held(
    offered: oneshot::Receiver<Result<(), HostError>>,
    request: HostFuture<()>,
) -> HostFuture<()> {
    async move {
        if let Ok(Err(error)) = offered.await {
            return Err(error);
        }
        request.await
    }
    .boxed_local()
}

impl SessionTools {
    /// A desk over `host`'s sessions, and the work it does. The app runs
    /// that future on its foreground for as long as the desk should serve:
    /// nothing is followed, run or answered without it, and dropping it
    /// stops everything.
    pub fn new(
        host: Rc<dyn ConversationHost>,
        channel: Rc<dyn ClientChannel>,
        wait: Wait,
    ) -> (Self, LocalBoxFuture<'static, ()>) {
        let (work, queued) = unbounded::<LocalBoxFuture<'static, ()>>();
        let state = RefCell::new(State {
            unknown_tool: "This app has no tool by that name.".into(),
            ..State::default()
        });
        let desk = Self(Rc::new(Inner {
            host,
            channel,
            wait,
            work,
            state,
        }));
        let work = queued.for_each_concurrent(None, |work| work);
        (desk, work.boxed_local())
    }

    /// The error a call to a tool the app does not have gets.
    pub fn set_unknown_tool(&self, text: impl Into<String>) {
        self.0.state.borrow_mut().unknown_tool = text.into();
    }

    /// The ask tools, answered by the person through a view. Replaces the
    /// ones before.
    pub fn set_asks(&self, asks: Vec<ToolSpec>) {
        {
            let mut state = self.0.state.borrow_mut();
            if state.asks == asks {
                return;
            }
            state.asks = asks;
        }
        self.offer_everywhere();
    }

    /// Whether an ask tool of this name is offered.
    pub fn asks(&self, name: &str) -> bool {
        let state = self.0.state.borrow();
        state.asks.iter().any(|spec| spec.name == name)
    }

    /// Tools the app runs, beside those it has. One with a name already
    /// taken replaces it. Add them all before the first
    /// [`open`](Self::open) or [`catch_up`](Self::catch_up): a call left
    /// open to a tool not added yet is answered as unknown.
    pub fn add_tools(&self, tools: impl IntoIterator<Item = Rc<dyn AppTool>>) {
        // The tools' own code runs outside the borrow, their drop too.
        let tools: Vec<_> = tools.into_iter().map(|t| (t.spec(), t)).collect();
        let mut replaced = Vec::new();
        let changed = {
            let mut state = self.0.state.borrow_mut();
            let before = state.specs.clone();
            for (spec, tool) in tools {
                match state.specs.iter().position(|s| s.name == spec.name) {
                    Some(at) => {
                        state.specs[at] = spec;
                        replaced.push(std::mem::replace(&mut state.tools[at], tool));
                    }
                    None => {
                        state.specs.push(spec);
                        state.tools.push(tool);
                    }
                }
            }
            state.specs != before
        };
        drop(replaced);
        if changed {
            self.offer_everywhere();
        }
    }

    /// Serve `session`: offer the tools in it, and run the calls its model
    /// makes, now and later, a call left open before included. Safe to
    /// repeat; it offers them again, as after a reconnect. A request that
    /// goes on with the session goes through [`first`](Self::first).
    pub fn open(&self, session: &SessionId) {
        {
            let mut state = self.0.state.borrow_mut();
            state.sessions.entry(session.clone()).or_default().open = true;
        }
        self.offer(session, 0);
        self.follow(session);
    }

    /// Whether `session` could rest: no request waits on its tools.
    pub fn may_rest(&self, session: &SessionId) -> bool {
        let state = self.0.state.borrow();
        let known = state.sessions.get(session);
        known.is_none_or(|known| known.waiting.is_empty())
    }

    /// Stop serving `session` for now: no window shows it, and no turn of
    /// it is open. Its log is no longer read, so the engine's subscription
    /// for it ends; [`open`](Self::open) serves it again. A session with a
    /// request on its way is kept; a registration on its way is answered,
    /// and not tried again while it rests.
    pub fn rest(&self, session: &SessionId) {
        let mut state = self.0.state.borrow_mut();
        let Some(known) = state.sessions.get_mut(session) else {
            return;
        };
        if !known.waiting.is_empty() {
            return;
        }
        known.open = false;
        known.followed = false;
        if let Some(reading) = known.reading.take() {
            reading.abort();
        }
    }

    /// `request`, sent once the host has the tools the desk offers now: a
    /// message, a continue, or an answer the turn goes on from. An engine
    /// that has just come back has none until they are offered again, and
    /// nothing tells the app first. When they cannot be offered because
    /// the host is away, the request is refused as it would have been; a
    /// host that refuses the tools for good still gets the request.
    pub fn first(&self, session: &SessionId, request: HostFuture<()>) -> HostFuture<()> {
        let (sender, offered) = oneshot::channel();
        {
            // A session not opened yet is from here on; one that is over
            // stays so, and its request goes as it is.
            let mut state = self.0.state.borrow_mut();
            let opened = || Session {
                open: true,
                ..Session::default()
            };
            let known = state.sessions.entry(session.clone());
            known.or_insert_with(opened).waiting.push(sender);
        }
        self.offer(session, 0);
        self.follow(session);
        held(offered, request)
    }

    /// `request`, sent at once, but never before one that waits in
    /// [`first`](Self::first): a stop goes behind the message it stops.
    pub fn behind(&self, session: &SessionId, request: HostFuture<()>) -> HostFuture<()> {
        let mut state = self.0.state.borrow_mut();
        let waits = state.sessions.get_mut(session);
        let Some(waits) = waits.filter(|s| !s.waiting.is_empty()) else {
            return request;
        };
        let (sender, offered) = oneshot::channel();
        waits.waiting.push(sender);
        held(offered, request)
    }

    /// Serve every session changed since `since` (milliseconds since the
    /// epoch) whose turn is still open, so that a call left when the app
    /// last stopped is answered with no view on it.
    pub fn catch_up(&self, since: u64) {
        let desk = self.clone();
        self.spawn(async move {
            let host = desk.0.host.clone();
            let listed = desk.retried(|| host.list(SessionQuery::default())).await;
            match listed {
                Ok(sessions) => {
                    let recent = sessions.into_iter().filter(|s| s.updated_at >= since);
                    desk.catch_up_on(recent.map(|s| s.id));
                }
                Err(error) => desk.refused(None, error),
            }
        });
    }

    /// The same for `sessions`, which the app has listed already.
    pub fn catch_up_on(&self, sessions: impl IntoIterator<Item = SessionId>) {
        for id in sessions {
            let (desk, host) = (self.clone(), self.0.host.clone());
            self.spawn(async move {
                match desk.retried(|| host.head(&id)).await {
                    Ok(head) if head.turn_open => desk.open(&id),
                    Ok(_) => {}
                    Err(error) => desk.refused(Some(&id), error),
                }
            });
        }
    }

    /// What happens from now on.
    pub fn events(&self) -> UnboundedReceiver<ToolsEvent> {
        let (sender, events) = unbounded();
        self.0.state.borrow_mut().listeners.push(sender);
        events
    }

    /// Whether this call was handed to its tool or answered.
    pub fn handled(&self, call: &CallId) -> bool {
        let state = self.0.state.borrow();
        state.sessions.values().any(|s| s.handled.contains(call))
    }

    /// How many calls run now.
    pub fn running(&self) -> usize {
        self.0.state.borrow().running
    }

    fn tell(&self, event: ToolsEvent) {
        let mut state = self.0.state.borrow_mut();
        state
            .listeners
            .retain(|listener| listener.unbounded_send(event.clone()).is_ok());
    }

    fn spawn(&self, work: impl Future<Output = ()> + 'static) {
        // Refused only once the app dropped the desk's work: nothing to do.
        let _ = self.0.work.unbounded_send(work.boxed_local());
    }

    fn refused(&self, session: Option<&SessionId>, error: HostError) {
        let session = session.cloned();
        self.tell(ToolsEvent::Refused { session, error });
    }

    /// Ask until the host answers or refuses for good.
    async fn retried<T>(&self, ask: impl Fn() -> HostFuture<T>) -> Result<T, HostError> {
        let mut tries = 0;
        loop {
            match ask().await {
                Err(error) if transient(&error.code) => {
                    (self.0.wait)(backoff(tries)).await;
                    tries += 1;
                }
                answer => return answer,
            }
        }
    }
}
