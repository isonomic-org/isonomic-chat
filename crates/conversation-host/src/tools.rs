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
//! either set changes, when a session opens, and after each reconnect.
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

use crate::{ConversationHost, HostError, HostFuture, SessionQuery};
use conversation_model::schema::{Block, CallId, ErrorInfo, SessionId, ToolKind, ToolSpec};
use conversation_model::{ASK_TOOLS, InputState, Thread, ToolUse, Turn};
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures::future::LocalBoxFuture;
use futures::{FutureExt as _, StreamExt as _};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

/// The error code of a call to a tool the app does not have.
pub const UNKNOWN_TOOL: &str = "tool.unknown";

/// How many waiting updates are folded in together.
const BATCH: usize = 512;

/// What a client tool answers: the content the model reads, or why it
/// failed, in words the model and the person can read.
pub type ClientOutcome = Result<Vec<Block>, ErrorInfo>;

/// A tool the app runs itself, with nothing to draw.
pub trait AppTool {
    /// What the model is told about it. Its kind must be `client`.
    fn spec(&self) -> ToolSpec;
    /// Run one call of `session`. A call left without an answer when the
    /// app stopped runs again at the next start, so a tool that writes keys
    /// what it writes on [`ToolUse::call`].
    fn run(&self, session: &SessionId, call: &ToolUse) -> LocalBoxFuture<'static, ClientOutcome>;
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
    /// The host refused a registration, a session or an answer.
    Refused(HostError),
}

/// Waits for a while: the app's own timer.
pub type Wait = Rc<dyn Fn(Duration) -> LocalBoxFuture<'static, ()>>;

/// What a desk knows of one session.
#[derive(Default)]
struct Session {
    /// Whether the desk still serves it.
    open: bool,
    followed: bool,
    /// Whether any tools were offered in it, so an emptied set is sent too.
    offered: bool,
    /// A registration is on its way, and whether another must follow it.
    registering: bool,
    again: bool,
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

/// A dropped connection, or a call that went unanswered: tried again.
fn transient(error: &HostError) -> bool {
    matches!(error.code.as_str(), "disconnected" | "timed_out")
}

/// A quarter second, doubling with each try, at most eight seconds.
fn backoff(tries: u32) -> Duration {
    Duration::from_millis(250 << tries.min(5))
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
    /// taken replaces it.
    pub fn add_tools(&self, tools: impl IntoIterator<Item = Rc<dyn AppTool>>) {
        let changed = {
            let mut state = self.0.state.borrow_mut();
            let before = state.specs.clone();
            for tool in tools {
                let spec = tool.spec();
                match state.specs.iter().position(|s| s.name == spec.name) {
                    Some(at) => {
                        state.specs[at] = spec;
                        state.tools[at] = tool;
                    }
                    None => {
                        state.specs.push(spec);
                        state.tools.push(tool);
                    }
                }
            }
            state.specs != before
        };
        if changed {
            self.offer_everywhere();
        }
    }

    /// Serve `session`: offer the tools in it, and run the calls its model
    /// makes, now and later, a call left open before included. Safe to
    /// repeat; it offers them again, as after a reconnect. The offer goes
    /// out before this returns, so before a message sent after it.
    pub fn open(&self, session: &SessionId) {
        {
            let mut state = self.0.state.borrow_mut();
            state.sessions.entry(session.clone()).or_default().open = true;
        }
        self.offer(session);
        self.follow(session);
    }

    /// Serve every session changed since `since`, in milliseconds since the
    /// epoch, so that a call left open when the app last stopped is
    /// answered with no view on it.
    pub fn catch_up(&self, since: u64) {
        let desk = self.clone();
        self.spawn(async move {
            let mut tries = 0;
            let listed = loop {
                match desk.0.host.list(SessionQuery::default()).await {
                    Err(error) if transient(&error) => {
                        (desk.0.wait)(backoff(tries)).await;
                        tries += 1;
                    }
                    listed => break listed,
                }
            };
            match listed {
                Ok(sessions) => {
                    for entry in sessions.iter().filter(|s| s.updated_at >= since) {
                        desk.open(&entry.id);
                    }
                }
                Err(error) => desk.tell(ToolsEvent::Refused(error)),
            }
        });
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

    fn offer_everywhere(&self) {
        let open: Vec<SessionId> = {
            let state = self.0.state.borrow();
            let open = state.sessions.iter().filter(|(_, s)| s.open);
            open.map(|(id, _)| id.clone()).collect()
        };
        for session in &open {
            self.offer(session);
            self.follow(session);
        }
    }

    /// Offer the tools in `id`, one registration at a time, so the last set
    /// is the one that stays.
    fn offer(&self, id: &SessionId) {
        let Some(specs) = self.begin_offer(id) else {
            return;
        };
        let mut request = self.0.channel.register(id, specs);
        // Polled at once: the request is on its way before what the app
        // sends next.
        let answer = request.as_mut().now_or_never();
        if matches!(answer, Some(Ok(()))) {
            self.end_offer(id);
            return;
        }
        let (desk, id) = (self.clone(), id.clone());
        self.spawn(async move {
            let mut answer = match answer {
                Some(answer) => answer,
                None => request.await,
            };
            let mut tries = 0;
            while let Err(error) = answer {
                if !transient(&error) {
                    desk.tell(ToolsEvent::Refused(error));
                    break;
                }
                (desk.0.wait)(backoff(tries)).await;
                tries += 1;
                let Some(specs) = desk.offer_now(&id) else {
                    break;
                };
                answer = desk.0.channel.register(&id, specs).await;
            }
            desk.end_offer(&id);
        });
    }

    /// The set to send in `id`; `None` when there is nothing to send, or
    /// one is on its way (another then follows it).
    fn begin_offer(&self, id: &SessionId) -> Option<Vec<ToolSpec>> {
        let mut state = self.0.state.borrow_mut();
        let specs = state.offer();
        let session = state.sessions.get_mut(id).filter(|s| s.open)?;
        if session.registering {
            session.again = true;
            return None;
        }
        if specs.is_empty() && !session.offered {
            return None;
        }
        session.registering = true;
        session.offered = true;
        Some(specs)
    }

    /// The set to try again with, as it is now.
    fn offer_now(&self, id: &SessionId) -> Option<Vec<ToolSpec>> {
        let mut state = self.0.state.borrow_mut();
        let specs = state.offer();
        let session = state.sessions.get_mut(id).filter(|s| s.open)?;
        session.again = false;
        Some(specs)
    }

    fn end_offer(&self, id: &SessionId) {
        let again = {
            let mut state = self.0.state.borrow_mut();
            let Some(session) = state.sessions.get_mut(id) else {
                return;
            };
            session.registering = false;
            std::mem::take(&mut session.again)
        };
        if again {
            self.offer(id);
        }
    }

    /// Follow `id` for its calls, once, and only when the app runs tools:
    /// asks are the view's.
    fn follow(&self, id: &SessionId) {
        {
            let mut state = self.0.state.borrow_mut();
            if state.tools.is_empty() {
                return;
            }
            let Some(session) = state.sessions.get_mut(id) else {
                return;
            };
            if !session.open || session.followed {
                return;
            }
            session.followed = true;
        }
        self.spawn(self.clone().following(id.clone()));
    }

    /// Fold the session's log as it comes and run its calls. When the
    /// stream ends, offer the tools again (a new engine has none) and read
    /// on from the last event seen.
    async fn following(self, id: SessionId) {
        let mut thread = Thread::for_session(id.clone());
        let mut tries = 0;
        loop {
            match self.0.host.subscribe(&id, thread.last_seq()).await {
                Ok(updates) => {
                    let mut updates = updates.ready_chunks(BATCH);
                    while let Some(batch) = updates.next().await {
                        tries = 0;
                        for update in &batch {
                            thread.apply(update);
                        }
                        self.dispatch(&id, &thread);
                    }
                }
                Err(error) if transient(&error) => {}
                Err(error) => {
                    self.close(&id);
                    self.tell(ToolsEvent::Refused(error));
                    return;
                }
            }
            if thread.input_state() == InputState::Closed {
                self.close(&id);
                return;
            }
            (self.0.wait)(backoff(tries)).await;
            tries += 1;
            self.offer(&id);
        }
    }

    /// The session is over, or the host does not have it.
    fn close(&self, id: &SessionId) {
        if let Some(session) = self.0.state.borrow_mut().sessions.get_mut(id) {
            session.open = false;
            session.followed = false;
        }
    }

    /// Hand each client call of the open turn that may run, and has not
    /// yet, to its tool. Only the open turn's calls can still be answered.
    fn dispatch(&self, id: &SessionId, thread: &Thread) {
        let Some(turn) = thread.turns().last().filter(|t| t.state.is_open()) else {
            return;
        };
        let ready: Vec<ToolUse> = {
            let state = self.0.state.borrow();
            let Some(session) = state.sessions.get(id) else {
                return;
            };
            turn.tools
                .iter()
                .filter(|call| call.kind == ToolKind::Client && call.outcome.is_none())
                .filter(|call| !session.handled.contains(&call.call))
                .filter(|call| !state.is_ask(turn, call) && state.may_run(turn, call))
                .cloned()
                .collect()
        };
        for call in ready {
            self.run(id.clone(), call);
        }
    }

    fn run(&self, id: SessionId, call: ToolUse) {
        let (tool, unknown) = {
            let mut state = self.0.state.borrow_mut();
            state.running += 1;
            if let Some(session) = state.sessions.get_mut(&id) {
                session.handled.insert(call.call.clone());
            }
            let tool = state.tool(&call.tool).map(|(tool, _)| tool);
            (tool, state.unknown_tool.clone())
        };
        let work = match tool {
            Some(tool) => tool.run(&id, &call),
            None => {
                futures::future::ready(Err(ErrorInfo::new(UNKNOWN_TOOL, unknown))).boxed_local()
            }
        };
        self.tell(ToolsEvent::Changed);
        let desk = self.clone();
        self.spawn(async move {
            let outcome = work.await;
            let sent = desk.answer(&id, &call.call, outcome).await;
            desk.0.state.borrow_mut().running -= 1;
            if let Err(error) = sent {
                desk.tell(ToolsEvent::Refused(error));
            }
            desk.tell(ToolsEvent::Changed);
        });
    }

    /// Send a call's answer until the host has it. A try that went
    /// unanswered may have arrived: a later one then finds no such call,
    /// and the answer is there.
    async fn answer(
        &self,
        id: &SessionId,
        call: &CallId,
        outcome: ClientOutcome,
    ) -> Result<(), HostError> {
        let mut tries = 0;
        loop {
            match self.0.channel.result(id, call, outcome.clone()).await {
                Err(error) if transient(&error) => {
                    (self.0.wait)(backoff(tries)).await;
                    tries += 1;
                }
                Err(error) if tries > 0 && error.code == "not_found" => return Ok(()),
                sent => return sent,
            }
        }
    }
}
