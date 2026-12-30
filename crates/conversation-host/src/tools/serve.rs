// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the desk does in each session: offering the tools, following the
//! log, running the calls and sending the answers.

use super::{
    AppTool, ClientOutcome, RUNS, SessionTools, ToolsEvent, UNKNOWN_TOOL, backoff, transient,
};
use crate::HostError;
use conversation_model::schema::{CallId, ErrorInfo, SessionId, ToolKind, TurnId};
use conversation_model::{InputState, Thread, ToolUse};
use futures::future::{LocalBoxFuture, abortable};
use futures::{FutureExt as _, StreamExt as _};
use std::rc::Rc;

/// How many waiting updates are folded in together.
const BATCH: usize = 512;

/// A registration on its way. Dropped with the desk's work before it was
/// answered (the last field), it lets go what waits for it.
struct Offering(SessionTools, SessionId, bool);

impl Offering {
    fn answered(mut self) {
        self.2 = true;
    }
}

impl Drop for Offering {
    fn drop(&mut self) {
        if !self.2
            && let Ok(mut state) = self.0.0.state.try_borrow_mut()
            && let Some(session) = state.sessions.get_mut(&self.1)
        {
            session.registering = false;
            session.waiting.clear();
        }
    }
}

impl SessionTools {
    pub(super) fn offer_everywhere(&self) {
        let open: Vec<SessionId> = {
            let state = self.0.state.borrow();
            let open = state.sessions.iter().filter(|(_, s)| s.open);
            open.map(|(id, _)| id.clone()).collect()
        };
        for session in &open {
            self.offer(session, 0);
            self.follow(session);
        }
    }

    /// Offer the tools in `id` now, after `tries` that went unanswered. One
    /// registration is on its way at a time, so the last set is the one
    /// that stays; a try that only waits for its turn gives way to this.
    pub(super) fn offer(&self, id: &SessionId, tries: u32) {
        let (specs, tools, this) = {
            let mut state = self.0.state.borrow_mut();
            let specs = state.offer();
            let Some(session) = state.sessions.get_mut(id) else {
                return;
            };
            if session.registering {
                session.again = true;
                return;
            }
            if !session.open || (specs.is_empty() && !session.offered) {
                // Nothing to offer: what waits may go.
                session.waiting.clear();
                return;
            }
            session.registering = true;
            session.offered = true;
            session.offers += 1;
            let this = session.offers;
            (specs, state.tools.clone(), this)
        };
        let channel = self.0.channel.clone();
        let session = id.clone();
        let mut request = async move {
            // Ask specs precede the app tools and are always offered.
            let mut offered = specs;
            let offset = offered.len() - tools.len();
            for (index, tool) in tools.iter().enumerate().rev() {
                if !tool.available(&session).await {
                    offered.remove(offset + index);
                }
            }
            channel.register(&session, offered).await
        }
        .boxed_local();
        // Polled at once: on its way before this returns.
        let answer = request.as_mut().now_or_never();
        if matches!(answer, Some(Ok(()))) {
            self.offered(id, &Ok(()));
            return;
        }
        let (desk, id) = (self.clone(), id.clone());
        let offering = Offering(self.clone(), id.clone(), false);
        self.spawn(async move {
            let answer = match answer {
                Some(answer) => answer,
                None => request.await,
            };
            offering.answered();
            if desk.offered(&id, &answer) {
                return;
            }
            match answer {
                Err(error) if transient(&error.code) => {
                    (desk.0.wait)(backoff(tries)).await;
                    if desk.last_offer(&id) == Some(this) {
                        desk.offer(&id, tries.saturating_add(1));
                    }
                }
                Err(error) => desk.refused_tools(&id, error),
                Ok(()) => {}
            }
        });
    }

    /// Told once, not with every request that offers them again.
    fn refused_tools(&self, id: &SessionId, error: HostError) {
        let new = {
            let mut state = self.0.state.borrow_mut();
            let session = state.sessions.get_mut(id);
            session.is_some_and(|s| s.refusal.replace(error.clone()).as_ref() != Some(&error))
        };
        if new {
            self.refused(Some(id), error);
        }
    }

    /// A registration was answered. `true` when another was asked for
    /// meanwhile, and is now on its way; what waits goes after that one.
    fn offered(&self, id: &SessionId, answer: &Result<(), HostError>) -> bool {
        let (again, waiting) = {
            let mut state = self.0.state.borrow_mut();
            let Some(session) = state.sessions.get_mut(id) else {
                return false;
            };
            session.registering = false;
            if answer.is_ok() {
                session.refusal = None;
            }
            match std::mem::take(&mut session.again) {
                true => (true, Vec::new()),
                false => (false, std::mem::take(&mut session.waiting)),
            }
        };
        let away = answer.as_ref().err().filter(|error| transient(&error.code));
        for request in waiting {
            let _ = request.send(away.cloned().map_or(Ok(()), Err));
        }
        if again {
            self.offer(id, 0);
        }
        again
    }

    fn last_offer(&self, id: &SessionId) -> Option<u64> {
        let state = self.0.state.borrow();
        state.sessions.get(id).map(|session| session.offers)
    }

    /// Follow `id` for its calls, once, and only when the app runs tools:
    /// asks are the view's.
    pub(super) fn follow(&self, id: &SessionId) {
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
        let (following, reading) = abortable(self.clone().following(id.clone()));
        if let Some(session) = self.0.state.borrow_mut().sessions.get_mut(id) {
            session.reading = Some(reading);
        }
        self.spawn(following.map(|_| ()));
    }

    /// Fold the session's log as it comes and run its calls. When the
    /// stream ends, offer the tools again (a new engine has none) and read
    /// on from the last event seen.
    async fn following(self, id: SessionId) {
        let mut thread = Thread::for_session(id.clone());
        let mut tries = 0;
        loop {
            match self.read(&id, &mut thread, &mut tries).await {
                Err(error) if !transient(&error.code) => {
                    self.close(&id);
                    self.refused(Some(&id), error);
                    return;
                }
                _ if thread.input_state() == InputState::Closed => {
                    self.close(&id);
                    return;
                }
                _ => {}
            }
            (self.0.wait)(backoff(tries)).await;
            tries = tries.saturating_add(1);
            self.offer(&id, 0);
        }
    }

    /// Read the session until its stream ends.
    ///
    /// The log is replayed in pieces, and a call from long ago looks open
    /// until its result is read. So nothing runs before the whole log, as
    /// long as it was when the stream began, is folded in.
    async fn read(
        &self,
        id: &SessionId,
        thread: &mut Thread,
        tries: &mut u32,
    ) -> Result<(), HostError> {
        let updates = self.0.host.subscribe(id, thread.last_seq()).await?;
        let head = self.0.host.head(id).await?.seq;
        *tries = 0;
        let mut updates = updates.ready_chunks(BATCH);
        loop {
            if thread.last_seq() >= head {
                self.dispatch(id, thread);
            }
            let Some(batch) = updates.next().await else {
                return Ok(());
            };
            for update in &batch {
                thread.apply(update);
            }
        }
    }

    /// The session is over, or the host does not have it.
    fn close(&self, id: &SessionId) {
        if let Some(session) = self.0.state.borrow_mut().sessions.get_mut(id) {
            session.open = false;
            session.followed = false;
            session.reading = None;
        }
    }

    /// Hand each client call of the open turn that may run, and has not
    /// yet, to its tool. Only the open turn's calls can still be answered,
    /// and in a turn with events missing, one of them may be the answer.
    fn dispatch(&self, id: &SessionId, thread: &Thread) {
        let Some(turn) = thread
            .turns()
            .last()
            .filter(|t| t.state.is_open() && !t.incomplete)
        else {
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
        // A turn carried on after its limit is still the same one.
        let exchange = turn.ids.first();
        for call in ready {
            self.run(id.clone(), exchange, call);
        }
    }

    fn run(&self, id: SessionId, turn: Option<&TurnId>, call: ToolUse) {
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
            Some(tool) => self.work(tool, &id, turn, &call),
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
                desk.refused(Some(&id), error);
            }
            desk.tell(ToolsEvent::Changed);
        });
    }

    /// Run a call, and run it again while it cannot know what it did.
    fn work(
        &self,
        tool: Rc<dyn AppTool>,
        id: &SessionId,
        turn: Option<&TurnId>,
        call: &ToolUse,
    ) -> LocalBoxFuture<'static, ClientOutcome> {
        let first = tool.run_in_turn(id, turn, call);
        if !tool.runs_again() {
            return first;
        }
        let (desk, id, turn, call) = (self.clone(), id.clone(), turn.cloned(), call.clone());
        async move {
            let mut outcome = first.await;
            let (mut tries, mut unanswered) = (0, 0);
            while let Err(error) = &outcome {
                // Only runs the host was there for count: after a long
                // absence it may take a while to answer again.
                unanswered += u32::from(error.code != "disconnected");
                if !transient(&error.code) || unanswered > RUNS {
                    break;
                }
                (desk.0.wait)(backoff(tries)).await;
                tries += 1;
                // A stop ended the turn: nobody waits for it any more.
                if matches!(desk.0.host.head(&id).await, Ok(head) if !head.turn_open) {
                    break;
                }
                outcome = tool.run_in_turn(&id, turn.as_ref(), &call).await;
            }
            outcome
        }
        .boxed_local()
    }

    /// Send a call's answer until the host has it. A try that went
    /// unanswered may have arrived: a later one then finds no such call,
    /// and the answer is there.
    async fn answer(
        &self,
        id: &SessionId,
        call: &CallId,
        mut outcome: ClientOutcome,
    ) -> Result<(), HostError> {
        let mut tries = 0;
        loop {
            match self.0.channel.result(id, call, outcome.clone()).await {
                Err(error) if transient(&error.code) => {
                    (self.0.wait)(backoff(tries)).await;
                    tries += 1;
                }
                Err(error) if tries > 0 && error.code == "not_found" => return Ok(()),
                // Told at once, the model can ask for less.
                Err(error) if error.code == "too_large" && outcome.is_ok() => {
                    let message = "The answer is too large to send.";
                    outcome = Err(ErrorInfo::new("too_large", message));
                }
                sent => return sent,
            }
        }
    }
}
