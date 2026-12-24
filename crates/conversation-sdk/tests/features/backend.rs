// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a feature runs: the SDK's in-memory engine, which links the real
//! session host behind the real protocol and the real client, or a real
//! engine on its socket.
//!
//! On the in-memory engine the model is scripted, so a scenario can say
//! what the model answers and check every word. On a real engine the model
//! is whatever the engine runs; a scenario then checks what holds for any
//! model (a turn opens and ends, a call asks first, a denial is not run)
//! and asks for tool calls in plain words.

use conversation_host::{ActionTarget, UserActionToken, UserActions, missing_user_action};
use conversation_sdk::SdkHost;
use futures::FutureExt as _;
use isonomic_app::testing::TestHost;
#[cfg(windows)]
use isonomic_client::pipe_connector as engine_connector;
#[cfg(unix)]
use isonomic_client::unix_connector as engine_connector;
use isonomic_client::{AppClient, Client, ClientError, Options};
use isonomic_proto::agents::{CallTarget, PurgeReport};
use isonomic_proto::manifest::AgentsAccess;
use isonomic_testkit::FakeAgents;
use std::future::Future;
use std::panic::AssertUnwindSafe;
use std::rc::Rc;
use std::time::Duration;

/// The app every scenario runs as: a first-party id, which may decide its
/// own approvals, and its own, so that on a real engine the scenarios see
/// and purge only the sessions they made. Run them against a test engine,
/// never a person's.
pub const APP: &str = "com.isonomic.features";

/// The settings a run reads, each from the environment.
pub mod env {
    /// The real engine's socket. Unset: the in-memory engine.
    pub const SOCKET: &str = "ISONOMIC_ENGINE_SOCKET";
    /// The preset sessions run. Unset: `chat`.
    pub const PRESET: &str = "ISONOMIC_FEATURE_PRESET";
    /// The models to run each per-model scenario on: `all` for every chat
    /// model the engine lists as installed, or ids separated by commas.
    /// Unset: the preset's own model only.
    pub const MODELS: &str = "ISONOMIC_FEATURE_MODELS";
    /// A command that restarts the engine and returns once it is up again.
    /// Unset: the restart scenarios say so and return.
    pub const RESTART: &str = "ISONOMIC_ENGINE_RESTART";
    /// Tool server connections to drive, by id or name, as `id` or `id:operation`,
    /// separated by commas. Unset: every connection the engine lists. An
    /// `id:operation!` entry is a server with no operation that only reads:
    /// it is acted on and not read.
    pub const CONNECTORS: &str = "ISONOMIC_FEATURE_CONNECTORS";
    /// Seconds any one wait may take on a real engine. Unset: 300.
    pub const WAIT: &str = "ISONOMIC_FEATURE_WAIT";
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

/// The smallest app with the agents and models capabilities.
pub struct Probe;

impl isonomic_app::App for Probe {
    fn manifest() -> isonomic_app::Manifest {
        manifest()
    }

    fn build(_: isonomic_app::AppContext, _: &mut ui::Window, app: &mut ui::App) -> ui::AnyView {
        use ui::AppContext as _;
        app.new(|_| ui::Empty).into()
    }
}

fn manifest() -> isonomic_app::Manifest {
    isonomic_app::Manifest {
        id: APP.into(),
        name: "Features".into(),
        version: "0.1.0".into(),
        icon: "sparkle".into(),
        capabilities: isonomic_app::Capabilities {
            agents: Some(AgentsAccess::default()),
            models: Some(isonomic_app::ModelAccess {
                any: true,
                remote: true,
                ..Default::default()
            }),
            blobs: Some(isonomic_proto::manifest::BlobAccess::default()),
            ..Default::default()
        },
        schemas: vec![],
    }
}

/// Run `scenario`, which must fail with `expect` in its message, for a
/// fault filed as `issue`: the judgement behind [`Rig::run_known`] on a
/// real engine. A matching failure says `feature: known failure` and
/// returns; a pass panics, asking for the mark to go; any other failure is
/// raised again as it was.
pub fn known_failure(issue: &str, expect: &str, scenario: impl FnOnce()) {
    let outcome = std::panic::catch_unwind(AssertUnwindSafe(scenario));
    let Err(panic) = outcome else {
        panic!("this passes now: remove the known-failure mark for {issue} and close it");
    };
    let message = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or_default();
    if !message.contains(expect) {
        std::panic::resume_unwind(panic);
    }
    println!(
        "feature: known failure: {issue}: {}",
        message.replace('\n', " ")
    );
}

/// The engine a scenario runs on.
pub enum Engine {
    /// The in-memory engine, with its scripted model.
    Memory(TestHost),
    /// A real engine on its socket, through the shell's connection.
    Real {
        runtime: tokio::runtime::Runtime,
        shell: Client,
        socket: String,
        /// Held while the scenario runs.
        _turn: std::sync::MutexGuard<'static, ()>,
    },
}

/// The engine, the app's scoped client on it and the kit's host over that.
pub struct Rig {
    pub engine: Engine,
    pub app: AppClient,
    pub sdk: SdkHost,
    pub preset: String,
}

impl Rig {
    /// The engine this run asked for.
    pub fn new() -> Self {
        let preset = var(env::PRESET).unwrap_or_else(|| "chat".into());
        match var(env::SOCKET) {
            None => Self::in_memory_engine(preset),
            Some(socket) => Self::real(&socket, preset),
        }
    }

    fn in_memory_engine(preset: String) -> Self {
        let host = TestHost::new();
        let (context, _) = host.context::<Probe>();
        let app = context.client().clone();
        let engine = host.engine().agents();
        let mint = crate::mint::mint(engine, APP);
        let sdk = SdkHost::new(app.agents())
            .with_models(app.models())
            .with_user_actions(mint);
        Self {
            engine: Engine::Memory(host),
            app,
            sdk,
            preset,
        }
    }

    pub fn real(socket: &str, preset: String) -> Self {
        // Scenarios share the app on a real engine, and one purges its
        // sessions: they run one at a time, whatever the test threads.
        static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        let mut options = Options::new("conversation-features");
        options.reconnect_min = Duration::from_millis(50);
        let shell = Client::start(runtime.handle(), engine_connector(socket), options);
        let app = runtime.block_on(async {
            connected(&shell, 30).await;
            let token = shell.grant(manifest()).await.expect("grant the app");
            shell.scoped(token)
        });
        let agents = shell.agents();
        let mint = by_window(agents);
        let sdk = SdkHost::new(app.agents())
            .with_models(app.models())
            .with_user_actions(mint);
        Self {
            engine: Engine::Real {
                runtime,
                shell,
                socket: socket.to_owned(),
                _turn: turn,
            },
            app,
            sdk,
            preset,
        }
    }

    /// Run a scenario to its end.
    pub fn run<T>(&self, scenario: impl Future<Output = T>) -> T {
        match &self.engine {
            Engine::Memory(host) => host.runtime().block_on(scenario),
            Engine::Real { runtime, .. } => runtime.block_on(scenario),
        }
    }

    /// Run a scenario that a real engine is known to fail, for a fault
    /// filed on that engine as `issue`. In memory it runs as usual. On a
    /// real engine it must still fail, with `expect` in its message: it
    /// then says `feature: known failure` and passes. A failure of any
    /// other kind fails as usual, and so does a pass, so that the mark goes
    /// once the engine is fixed. No scenario is marked today.
    #[allow(dead_code)]
    pub fn run_known(&self, issue: &str, expect: &str, scenario: impl Future<Output = ()>) {
        if self.in_memory() {
            return self.run(scenario);
        }
        known_failure(issue, expect, || self.run(scenario));
    }

    /// Whether this is the in-memory engine.
    pub fn in_memory(&self) -> bool {
        matches!(self.engine, Engine::Memory(_))
    }

    /// The in-memory engine's host, to script its model; `None` on a real
    /// engine.
    pub fn memory(&self) -> Option<&TestHost> {
        match &self.engine {
            Engine::Memory(host) => Some(host),
            Engine::Real { .. } => None,
        }
    }

    /// The in-memory engine's session host; `None` on a real engine.
    pub fn agents(&self) -> Option<FakeAgents> {
        self.memory().map(|host| host.engine().agents())
    }

    /// Script the model on the in-memory engine; on a real engine nothing
    /// happens and the scenario relies on what it asks in words. `true`
    /// when the model was scripted, so exact words can be checked.
    pub fn script(&self, f: impl FnOnce(&harness_host::MemoryHost)) -> bool {
        match self.agents() {
            Some(agents) => {
                agents.with(f);
                true
            }
            None => false,
        }
    }

    /// The shell's connection to the real engine; `None` in memory.
    pub fn shell(&self) -> Option<&Client> {
        match &self.engine {
            Engine::Real { shell, .. } => Some(shell),
            Engine::Memory(_) => None,
        }
    }

    /// Purge every session of the app. Only the shell may purge, naming
    /// the app; the app's own purge is refused.
    pub async fn purge_app(&self) -> Result<PurgeReport, ClientError> {
        match &self.engine {
            Engine::Memory(host) => host.engine().client().agents().purge(Some(APP)).await,
            Engine::Real { shell, .. } => shell.agents().purge(Some(APP)).await,
        }
    }

    /// The app's client on a new connection, as when the app starts again.
    pub async fn reconnect_app(&self) -> AppClient {
        match &self.engine {
            Engine::Memory(host) => host.context::<Probe>().0.client().clone(),
            Engine::Real {
                runtime, socket, ..
            } => {
                let options = Options::new("conversation-features-again");
                let shell =
                    Client::start(runtime.handle(), engine_connector(socket.as_str()), options);
                connected(&shell, 30).await;
                let token = shell.grant(manifest()).await.expect("grant the app");
                shell.scoped(token)
            }
        }
    }

    /// How long one wait may take: 30 s in memory, longer for a real model.
    pub fn wait(&self) -> u64 {
        if self.in_memory() {
            30
        } else {
            var(env::WAIT).and_then(|s| s.parse().ok()).unwrap_or(300)
        }
    }
}

/// Wait until `client` is connected, or fail after `secs`.
pub async fn connected(client: &Client, secs: u64) {
    let mut live = client.live();
    let waiting = tokio::time::timeout(
        Duration::from_secs(secs),
        live.wait_for(|live| live.connected),
    );
    // Never hold the borrow `wait_for` returns.
    let up = matches!(waiting.await, Ok(Ok(_)));
    assert!(up, "the engine did not answer within {secs} s");
}

/// A scenario that cannot run here says why and returns.
#[macro_export]
macro_rules! skip {
    ($($why:tt)*) => {{
        println!("feature: skipped: {}", format!($($why)*));
        return;
    }};
}

/// The value of `name`, if set and not empty.
pub fn setting(name: &str) -> Option<String> {
    var(name)
}

/// The person's tokens from a real engine, asked for as the window does.
fn by_window(shell: isonomic_client::Agents) -> UserActions {
    Rc::new(move |session, target| {
        let (shell, target) = (shell.clone(), target.clone());
        let session = crate::steps::cross(session);
        async move {
            let app = Some(APP);
            let token = match &target {
                ActionTarget::Approval(id) => {
                    let id = crate::steps::cross(id);
                    shell.user_action(&session, &id, app).await
                }
                ActionTarget::Question(id) => {
                    let id = crate::steps::cross(id);
                    shell.question_user_action(&session, &id, app).await
                }
                ActionTarget::Result(id) => {
                    let (id, target) = (crate::steps::cross(id), CallTarget::Result);
                    shell.call_user_action(&session, &id, target, app).await
                }
                ActionTarget::Action(id) => {
                    let (id, target) = (crate::steps::cross(id), CallTarget::Action);
                    shell.call_user_action(&session, &id, target, app).await
                }
                _ => return Err(missing_user_action()),
            };
            let token = token.map_err(conversation_sdk::host_error)?;
            Ok(UserActionToken::new(token.as_str()))
        }
        .boxed_local()
    })
}

#[cfg(test)]
mod known_failure_tests {
    use super::known_failure;

    #[test]
    #[should_panic(expected = "this passes now: remove the known-failure mark for engine#1")]
    fn a_scenario_that_passes_fails_the_mark() {
        known_failure("engine#1", "did not run", || {});
    }

    #[test]
    fn a_failure_with_the_expected_message_passes() {
        let call = "call-7";
        known_failure("engine#1", "did not run", || {
            panic!("the tool call {call} did not run");
        });
        known_failure("engine#1", "did not run", || panic!("it did not run"));
    }

    #[test]
    #[should_panic(expected = "the turn ended in error")]
    fn any_other_failure_is_raised_again() {
        known_failure("engine#1", "did not run", || {
            panic!("the turn ended in error");
        });
    }

    #[test]
    fn a_failure_without_words_is_raised_again_as_it_was() {
        let raised = std::panic::catch_unwind(|| {
            known_failure("engine#1", "did not run", || std::panic::panic_any(7_u32));
        })
        .expect_err("raised again");
        assert_eq!(raised.downcast_ref::<u32>(), Some(&7));
    }
}
