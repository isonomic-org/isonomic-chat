// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What every scenario stands on: the in-memory engine, an app with the
//! agents and models capabilities, the kit's host over it, and waits that
//! fail instead of hanging.

use conversation_host::{ConversationHost, NewSession, UpdateStream};
use conversation_model::schema::runtime::RETRY_WAIT_MAX_MS;
use conversation_model::schema::{Block, SessionEvent, SessionId};
use conversation_model::{Thread, TurnState};
use conversation_sdk::SdkHost;
use futures::StreamExt as _;
use isonomic_app::testing::TestHost;
use isonomic_client::Agents;
use isonomic_proto::agents::schema::{Concurrency, Effect, ToolKind, Value};
use isonomic_proto::agents::{ClientToolResult, ToolSpec};
use isonomic_proto::manifest::AgentsAccess;
use isonomic_testkit::FakeAgents;
use std::future::Future;
use std::time::Duration;

/// A value in the other schema revision.
pub fn cross<T: serde::Serialize, U: serde::de::DeserializeOwned>(value: &T) -> U {
    conversation_sdk::cross(value).expect("crosses")
}

/// The app the scenarios run as.
pub const APP: &str = "com.example.stress";

/// The smallest app with the agents and models capabilities.
pub struct Probe;

impl isonomic_app::App for Probe {
    fn manifest() -> isonomic_app::Manifest {
        isonomic_app::Manifest {
            id: APP.into(),
            name: "Stress".into(),
            version: "0.1.0".into(),
            icon: "sparkle".into(),
            capabilities: isonomic_app::Capabilities {
                agents: Some(AgentsAccess::default()),
                models: Some(isonomic_app::ModelAccess {
                    any: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            schemas: vec![],
        }
    }

    fn build(_: isonomic_app::AppContext, _: &mut ui::Window, app: &mut ui::App) -> ui::AnyView {
        use ui::AppContext as _;
        app.new(|_| ui::Empty).into()
    }
}

/// The engine, the app's context and the kit's host over it.
pub struct Rig {
    pub host: TestHost,
    pub app: isonomic_app::AppContext,
    pub sdk: SdkHost,
    /// The preset every session runs: `STRESS_PRESET`, else the in-memory
    /// engine's built-in one. An app that mounts the kit names its own.
    pub preset: String,
}

/// The preset the scenarios run when `STRESS_PRESET` names none.
pub const DEFAULT_PRESET: &str = "chat";

/// The preset named by `STRESS_PRESET`, else [`DEFAULT_PRESET`].
pub fn preset() -> String {
    std::env::var("STRESS_PRESET")
        .ok()
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| DEFAULT_PRESET.into())
}

/// Whether the suite was asked for (`ISONOMIC_STRESS=1`). The target is
/// built and linted with the workspace, so it moves with the SDK's pin, but
/// its scenarios only run when asked: without it each one says so and
/// returns. Known breakages are `#[ignore]`d and run whenever named.
pub fn opted_in(scenario: &str) -> bool {
    let on = std::env::var("ISONOMIC_STRESS").is_ok_and(|v| v == "1");
    if !on {
        println!("stress: {scenario} skipped; set ISONOMIC_STRESS=1 to run it");
    }
    on
}

/// The kit's host over `agents`, with the engine standing in for the
/// window's user-action token.
pub fn sdk_over(agents: Agents, engine: FakeAgents) -> SdkHost {
    SdkHost::new(agents).with_user_actions(crate::mint::mint(engine, APP))
}

impl Rig {
    pub fn new() -> Self {
        let host = TestHost::new();
        let (app, _) = host.context::<Probe>();
        let sdk = sdk_over(app.client().agents(), host.engine().agents())
            .with_models(app.client().models());
        Self {
            host,
            app,
            sdk,
            preset: preset(),
        }
    }

    /// A rig for `scenario` when the suite was asked for, else `None`.
    pub fn opted_in(scenario: &str) -> Option<Self> {
        opted_in(scenario).then(Self::new)
    }

    /// The request for a new session on the rig's preset.
    pub fn new_session(&self) -> NewSession {
        NewSession {
            preset: self.preset.clone(),
            ..NewSession::default()
        }
    }

    /// Run a scenario on the engine's runtime.
    pub fn run<T>(&self, scenario: impl Future<Output = T>) -> T {
        self.host.runtime().block_on(scenario)
    }

    /// The engine's session host, to script it.
    pub fn agents(&self) -> FakeAgents {
        self.host.engine().agents()
    }

    /// The app's own agents calls, for what the kit's host does not carry.
    pub fn calls(&self) -> Agents {
        self.app.client().agents()
    }

    /// Purge every session of the app, as only the shell may.
    pub async fn purge_app(
        &self,
    ) -> Result<isonomic_proto::agents::PurgeReport, isonomic_client::ClientError> {
        let shell = self.host.engine().client().agents();
        shell.purge(Some(APP)).await
    }

    /// A new session on the rig's preset.
    pub async fn session(&self) -> SessionId {
        within(30, self.sdk.create(self.new_session()))
            .await
            .expect("create")
    }

    /// A new session and its thread, followed from the start.
    pub async fn open(&self) -> (SessionId, Thread, UpdateStream) {
        let session = self.session().await;
        let (thread, updates) = self.follow(&session, 0).await;
        (session, thread, updates)
    }

    /// A thread for `session` and its updates after `from`.
    pub async fn follow(&self, session: &SessionId, from: u64) -> (Thread, UpdateStream) {
        let updates = within(30, self.sdk.subscribe(session, from))
            .await
            .expect("subscribe");
        (Thread::for_session(session.clone()), updates)
    }

    /// Send `prompt` and fold until its turn, the `index`th, is over.
    pub async fn turn(
        &self,
        session: &SessionId,
        thread: &mut Thread,
        updates: &mut UpdateStream,
        prompt: &str,
    ) {
        let index = thread.turns().len();
        within(30, self.sdk.send(session, text(prompt)))
            .await
            .expect("send");
        until(30, thread, updates, |t| over(t, index)).await;
    }

    /// The same for a turn whose model request fails in passing `waits`
    /// times: the host waits on the test engine's clock before each retry,
    /// so the clock is moved past the longest wait each time.
    pub async fn retried_turn(
        &self,
        session: &SessionId,
        thread: &mut Thread,
        updates: &mut UpdateStream,
        prompt: &str,
        waits: usize,
    ) {
        let index = thread.turns().len();
        within(30, self.sdk.send(session, text(prompt)))
            .await
            .expect("send");
        let retrying = |t: &Thread| t.turns().get(index).is_some_and(|t| t.retrying.is_some());
        for _ in 0..waits {
            until(30, thread, updates, |t| retrying(t) || over(t, index)).await;
            self.agents().advance(RETRY_WAIT_MAX_MS);
            // The retry runs and its outcome arrives before the next wait.
            settle(200, thread, updates).await;
        }
        until(30, thread, updates, |t| over(t, index)).await;
    }

    /// Offer `session` these client tools and no others. They act outward,
    /// so a call to one asks the person first.
    pub async fn offer(&self, session: &SessionId, tools: &[&str]) {
        let spec = |tool: &&str| ToolSpec {
            name: (*tool).into(),
            description: "Runs an operation through a connection.".into(),
            input_schema: Value::object([("type", Value::from("object"))]),
            kind: ToolKind::Client,
            effects: vec![Effect::ActsOutward],
            concurrency: Concurrency::Serial,
            scope: None,
        };
        let specs = tools.iter().map(spec).collect();
        within(
            30,
            self.calls().register_client_tools(&cross(session), specs),
        )
        .await
        .expect("register");
    }

    /// Answer the client tool call `call` as the app, with `content`.
    pub async fn result(&self, session: &SessionId, call: &str, content: &str) {
        let result = ClientToolResult {
            session: cross(session),
            call: call.into(),
            content: vec![isonomic_proto::agents::Block::text(content)],
            error: None,
            user_action: None,
        };
        within(30, self.calls().tool_result(result))
            .await
            .expect("tool result");
    }

    /// Forget the requests the scripted model recorded: each holds the
    /// history it was sent, which is the rig's memory, not the platform's.
    pub fn forget_requests(&self) {
        self.agents().with(|memory| {
            memory
                .model
                .requests
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clear()
        });
    }

    /// Wait, without following the session, until the engine says no turn
    /// is open in it (`sessions.open`).
    pub async fn idle(&self, session: &SessionId) {
        within(30, async {
            loop {
                let snapshot = self.calls().open(&cross(session)).await.expect("open");
                if snapshot.turn_open.is_none() {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
        })
        .await
    }

    /// Every durable event the engine stored for `session`, folded.
    pub fn replay(&self, session: &SessionId) -> Thread {
        let events: Vec<SessionEvent> = cross(&self.agents().log(&cross(session)));
        Thread::from_events(events.iter())
    }

    /// Whether the engine stored `session`'s events as 1, 2, 3 and so on.
    pub fn log_is_contiguous(&self, session: &SessionId) -> bool {
        let log = self.agents().log(&cross(session));
        log.iter().enumerate().all(|(i, e)| e.seq == i as u64 + 1)
    }
}

/// `n` times `STRESS_SCALE` (1 by default), at least 1.
pub fn scaled(n: usize) -> usize {
    let scale = std::env::var("STRESS_SCALE")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(1.0);
    ((n as f64 * scale) as usize).max(1)
}

/// `work`, or a failure after `secs` seconds: nothing here may hang.
pub async fn within<T>(secs: u64, work: impl Future<Output = T>) -> T {
    match tokio::time::timeout(Duration::from_secs(secs), work).await {
        Ok(done) => done,
        Err(_) => panic!("no answer within {secs} s"),
    }
}

/// `work`, or `None` after `secs` seconds.
pub async fn maybe<T>(secs: u64, work: impl Future<Output = T>) -> Option<T> {
    tokio::time::timeout(Duration::from_secs(secs), work)
        .await
        .ok()
}

/// Fold updates until `done` holds; fails after `secs` seconds or when the
/// stream ends first.
pub async fn until(
    secs: u64,
    thread: &mut Thread,
    updates: &mut UpdateStream,
    done: impl Fn(&Thread) -> bool,
) {
    within(secs, async {
        while !done(thread) {
            let update = updates.next().await.expect("the stream ended early");
            thread.apply(&update);
        }
    })
    .await
}

/// Fold what arrives until the stream is quiet for `ms` milliseconds;
/// `false` when the stream ended.
pub async fn settle(ms: u64, thread: &mut Thread, updates: &mut UpdateStream) -> bool {
    loop {
        match tokio::time::timeout(Duration::from_millis(ms), updates.next()).await {
            Ok(Some(update)) => thread.apply(&update),
            Ok(None) => return false,
            Err(_) => return true,
        }
    }
}

/// Whether the thread's `index`th turn exists and is over.
pub fn over(thread: &Thread, index: usize) -> bool {
    thread
        .turns()
        .get(index)
        .is_some_and(|t| !t.state.is_open())
}

/// The state of the thread's last turn.
pub fn last_state(thread: &Thread) -> Option<TurnState> {
    thread.turns().last().map(|t| t.state.clone())
}

/// Whether two folds of one session show the same turns.
pub fn same_turns(a: &Thread, b: &Thread) -> bool {
    a.turns().len() == b.turns().len()
        && a.turns().iter().zip(b.turns()).all(|(a, b)| {
            a.prompt == b.prompt
                && a.reply() == b.reply()
                && a.state == b.state
                && a.tools.len() == b.tools.len()
        })
}

pub fn text(text: &str) -> Vec<Block> {
    vec![Block::text(text)]
}

/// This process's resident memory, in KiB. Fails when it cannot be read,
/// so that a memory scenario never passes on a reading of nothing.
pub fn resident_kib() -> u64 {
    if let Some(kib) = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status
                .lines()
                .find_map(|line| line.strip_prefix("VmRSS:"))
                .and_then(|rest| rest.trim().trim_end_matches("kB").trim().parse().ok())
        })
    {
        return kib;
    }
    let read = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output();
    match read
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .and_then(|text| text.trim().parse::<u64>().ok())
    {
        Some(kib) if kib > 0 => kib,
        _ => panic!("this process's resident size cannot be read here"),
    }
}
