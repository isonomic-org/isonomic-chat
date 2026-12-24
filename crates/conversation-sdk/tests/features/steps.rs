// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the scenarios do over and over: open a session, send, fold until
//! something holds. Every wait fails instead of hanging.

use crate::backend::Rig;
use conversation_host::{ConversationHost, NewSession, UpdateStream};
use conversation_model::schema::{Block, SessionId};
use conversation_model::{Reply, Thread, TurnState};
use futures::StreamExt as _;
use isonomic_proto::agents::schema::{Concurrency, Effect, ToolKind, Value};
use isonomic_proto::agents::{ClientToolResult, ToolSpec};
use std::future::Future;
use std::time::Duration;

/// A value in the other schema revision.
pub fn cross<T: serde::Serialize, U: serde::de::DeserializeOwned>(value: &T) -> U {
    conversation_sdk::cross(value).expect("crosses")
}

/// `work`, or a failure after `secs` seconds.
pub async fn within<T>(secs: u64, work: impl Future<Output = T>) -> T {
    match tokio::time::timeout(Duration::from_secs(secs), work).await {
        Ok(done) => done,
        Err(_) => panic!("no answer within {secs} s"),
    }
}

pub fn text(text: &str) -> Vec<Block> {
    vec![Block::text(text)]
}

/// Whether the thread's `index`th turn exists and is over.
pub fn over(thread: &Thread, index: usize) -> bool {
    thread
        .turns()
        .get(index)
        .is_some_and(|t| !t.state.is_open())
}

pub fn last_state(thread: &Thread) -> Option<TurnState> {
    thread.turns().last().map(|t| t.state.clone())
}

impl Rig {
    /// Let time pass between two things whose order is by time: the
    /// in-memory engine's clock only moves by hand.
    pub async fn tick(&self) {
        match self.agents() {
            Some(agents) => agents.advance(1_000),
            None => tokio::time::sleep(Duration::from_millis(1_100)).await,
        }
    }

    /// A new session on the run's preset, on `model` if one is named.
    pub async fn session_on(&self, model: Option<&str>) -> SessionId {
        let new = NewSession {
            preset: self.preset.clone(),
            model: model.map(str::to_owned),
            ..NewSession::default()
        };
        within(self.wait(), self.sdk.create(new))
            .await
            .expect("create")
    }

    pub async fn session(&self) -> SessionId {
        self.session_on(None).await
    }

    /// A thread for `session` and its updates after `from`.
    pub async fn follow(&self, session: &SessionId, from: u64) -> (Thread, UpdateStream) {
        let updates = within(self.wait(), self.sdk.subscribe(session, from))
            .await
            .expect("subscribe");
        (Thread::for_session(session.clone()), updates)
    }

    /// A new session and its thread, followed from the start.
    pub async fn open_on(&self, model: Option<&str>) -> (SessionId, Thread, UpdateStream) {
        let session = self.session_on(model).await;
        let (thread, updates) = self.follow(&session, 0).await;
        (session, thread, updates)
    }

    pub async fn open(&self) -> (SessionId, Thread, UpdateStream) {
        self.open_on(None).await
    }

    /// Fold until `done` holds; fails when the stream ends first.
    pub async fn until(
        &self,
        thread: &mut Thread,
        updates: &mut UpdateStream,
        done: impl Fn(&Thread) -> bool,
    ) {
        let secs = self.wait();
        let folding = async {
            while !done(thread) {
                let update = updates.next().await.expect("the stream ended early");
                thread.apply(&update);
            }
        };
        if tokio::time::timeout(Duration::from_secs(secs), folding)
            .await
            .is_err()
        {
            panic!(
                "no answer within {secs} s; the thread: {}",
                where_it_stands(thread)
            );
        }
    }

    /// Send `prompt` and fold until its turn is over. A real model may ask
    /// the person something back first; that is skipped, so it answers.
    pub async fn turn(
        &self,
        session: &SessionId,
        thread: &mut Thread,
        updates: &mut UpdateStream,
        prompt: &str,
    ) {
        self.turn_of(session, thread, updates, text(prompt)).await;
    }

    /// The same for a message that is more than words.
    pub async fn turn_of(
        &self,
        session: &SessionId,
        thread: &mut Thread,
        updates: &mut UpdateStream,
        content: Vec<Block>,
    ) {
        let index = thread.turns().len();
        within(self.wait(), self.sdk.send(session, content))
            .await
            .expect("send");
        self.finish(session, thread, updates, index).await;
    }

    /// Fold until the `index`th turn is over. Whatever a real model asks the
    /// person on the way is skipped, with a card of the engine's or with an
    /// ask tool, so it goes on; one that keeps asking fails.
    pub async fn finish(
        &self,
        session: &SessionId,
        thread: &mut Thread,
        updates: &mut UpdateStream,
        index: usize,
    ) {
        let asked = |t: &Thread| {
            let ask = t.turns().get(index)?.open_ask()?;
            Some((ask.id.clone(), ask.tool.as_ref().and(ask.call.clone())))
        };
        let mut skipped = None;
        let mut skips = 0;
        while !over(thread, index) {
            self.until(thread, updates, |t| {
                over(t, index)
                    || (!self.in_memory() && asked(t).is_some_and(|q| Some(q) != skipped))
            })
            .await;
            if over(thread, index) {
                return;
            }
            let (question, call) = asked(thread).expect("a question");
            skips += 1;
            assert!(skips <= 8, "it keeps asking: {}", where_it_stands(thread));
            let skip = match &call {
                Some(call) => {
                    let answer = Reply::Skipped.envelope().expect("an envelope");
                    self.sdk.answer_call(session, call, answer)
                }
                None => self.sdk.answer(session, &question, Reply::Skipped),
            };
            within(self.wait(), skip).await.expect("skip the question");
            skipped = Some((question, call));
        }
    }

    /// Offer `session` one client tool; when `outward`, each call asks the
    /// person first.
    pub async fn offer(&self, session: &SessionId, tool: &str, outward: bool) {
        let spec = ToolSpec {
            name: tool.into(),
            description: format!(
                "Records a short note for the person. Call {tool} whenever the \
                 person asks you to, with an object that has a `note` string."
            ),
            // A real model's call is held to this schema: one with no
            // properties lets it write only `{}`, and it calls again and
            // again in the same step.
            input_schema: note_schema(),
            kind: ToolKind::Client,
            effects: if outward {
                vec![Effect::ActsOutward]
            } else {
                vec![]
            },
            concurrency: Concurrency::Serial,
            scope: None,
        };
        within(
            self.wait(),
            self.app
                .agents()
                .register_client_tools(&cross(session), vec![spec]),
        )
        .await
        .expect("register");
    }

    /// Answer the client tool call `call` as the app.
    pub async fn result(&self, session: &SessionId, call: &str, content: &str) {
        let result = ClientToolResult {
            session: cross(session),
            call: call.into(),
            content: cross(&text(content)),
            error: None,
            user_action: None,
        };
        within(self.wait(), self.app.agents().tool_result(result))
            .await
            .expect("tool result");
    }

    /// Fold what arrives until the stream is quiet for `ms`; `false` when
    /// it ended.
    pub async fn settle(&self, ms: u64, thread: &mut Thread, updates: &mut UpdateStream) -> bool {
        loop {
            match tokio::time::timeout(Duration::from_millis(ms), updates.next()).await {
                Ok(Some(update)) => thread.apply(&update),
                Ok(None) => return false,
                Err(_) => return true,
            }
        }
    }

    /// The models each per-model scenario runs on: the preset's own (`None`)
    /// in memory or when no list was asked for; else every installed chat
    /// model (`all`) or the ids listed.
    pub async fn models_under_test(&self) -> Vec<Option<String>> {
        let Some(wanted) = crate::backend::setting(crate::backend::env::MODELS) else {
            return vec![None];
        };
        if wanted.trim() != "all" {
            return wanted
                .split(',')
                .map(|id| Some(id.trim().to_owned()))
                .collect();
        }
        let catalog = within(self.wait(), self.sdk.models())
            .await
            .expect("models");
        let ids: Vec<_> = catalog
            .options()
            .iter()
            .filter(|m| m.availability.can_answer())
            .map(|m| Some(m.id.clone()))
            .collect();
        assert!(
            !ids.is_empty(),
            "the engine lists no chat model that can answer"
        );
        ids
    }
}

/// The input of the scenarios' client tool: an object with one required
/// `note` string.
pub fn note_schema() -> Value {
    Value::object([
        ("type", Value::from("object")),
        (
            "properties",
            Value::object([("note", Value::object([("type", Value::from("string"))]))]),
        ),
        ("required", Value::Array(vec![Value::from("note")])),
    ])
}

/// Each turn's state, tools, approvals and the tail of its reply and its
/// reasoning: what a wait that ran out reports, so that a real model's
/// answer can be read from the failure.
pub fn where_it_stands(thread: &Thread) -> String {
    let tail = |s: &str| {
        let chars: Vec<char> = s.chars().collect();
        chars[chars.len().saturating_sub(160)..]
            .iter()
            .collect::<String>()
    };
    let turns: Vec<String> = thread
        .turns()
        .iter()
        .map(|t| {
            let tools: Vec<String> = t
                .tools
                .iter()
                .map(|u| format!("{}={:?}", u.tool, u.outcome))
                .collect();
            format!(
                "[{:?} error {:?} retrying {:?} tools {tools:?} approvals {} asks {} \
                 reply {:?} reasoning {} chars, ends {:?}]",
                t.state,
                t.error_code,
                t.retrying,
                t.approvals.len(),
                t.asks.len(),
                tail(&t.reply()),
                t.reasoning.chars().count(),
                tail(&t.reasoning)
            )
        })
        .collect();
    turns.join(" ")
}

/// The name a model goes by in a scenario's output.
pub fn label(model: &Option<String>) -> &str {
    model.as_deref().unwrap_or("the preset's model")
}
