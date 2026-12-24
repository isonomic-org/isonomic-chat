// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Static data for the shell and home while the kit and the host are not
//! wired. Development data only: none of it ships as a default.

use ui::SharedString;

/// One chat in the sidebar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionSummary {
    /// Stable id.
    pub id: SharedString,
    /// Title shown in the sidebar and header.
    pub title: SharedString,
    /// Pinned chats sort first and show a pin.
    pub pinned: bool,
    /// When anything in the chat last changed, in milliseconds since the
    /// epoch: the newest of its versions. `None` when unknown.
    pub active_at: Option<u64>,
    /// The model picked when it was started; `None` when the preset's runs.
    pub model: Option<String>,
}

impl SessionSummary {
    /// A chat with an id and a title.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>, pinned: bool) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            pinned,
            active_at: None,
            model: None,
        }
    }

    /// The same chat, started on `model`.
    pub fn on_model(mut self, model: Option<String>) -> Self {
        self.model = model;
        self
    }

    /// The same chat, last active at `at` (milliseconds since the epoch).
    pub fn active_at(mut self, at: u64) -> Self {
        self.active_at = Some(at);
        self
    }
}

/// The sidebar's chats: one pinned, then recent ones.
pub fn sessions() -> Vec<SessionSummary> {
    const MINUTE: u64 = 60_000;
    const HOUR: u64 = 60 * MINUTE;
    const DAY: u64 = 24 * HOUR;
    let now = crate::clock::now_ms();
    [
        ("s1", "Getting started with Isonomic Chat", true, 3 * DAY),
        (
            "s2",
            "Public-key cryptography explained",
            false,
            20 * MINUTE,
        ),
        ("s3", "Refactor a slow loop", false, 2 * HOUR),
        ("s4", "Explaining quantum entanglement", false, 5 * HOUR),
        ("s5", "Summarize this paper", false, DAY),
        ("s6", "Ideas for a weekend away", false, 3 * DAY),
        ("s7", "Optimize a slow query", false, 8 * DAY),
        ("s8", "Write a SQL migration", false, 22 * DAY),
    ]
    .into_iter()
    .map(|(id, title, pinned, ago)| {
        SessionSummary::new(id, title, pinned).active_at(now.saturating_sub(ago))
    })
    .collect()
}

/// The person's first name, for the greeting.
pub const FIRST_NAME: &str = "Alex";

/// Example inference settings: the platforms a gateway might offer, by
/// their sign-in, and one compatible endpoint on this machine. Demo mode
/// only: keys are held in memory and nowhere else.
pub fn inference() -> conversation_host::MemoryInference {
    use conversation_host::inference::{
        API_KEY, ApiKey, BASE_URL, CredentialField, EndpointDraft, EndpointKind, Platform,
    };
    let platforms = vec![
        Platform {
            id: "keys".into(),
            label: "Cloud platform (access keys)".into(),
            fields: vec![
                CredentialField::text("access_key_id", "Access key ID"),
                CredentialField::secret("secret_access_key", "Secret access key"),
                CredentialField::text("region", "Region").hint("Where the models run."),
            ],
        },
        Platform {
            id: "service-account".into(),
            label: "Cloud platform (service account)".into(),
            fields: vec![
                CredentialField::secret("service_account", "Service account key")
                    .hint("The key file's contents."),
                CredentialField::text("location", "Location"),
            ],
        },
        Platform {
            id: "tenant".into(),
            label: "Cloud platform (tenant)".into(),
            fields: vec![
                CredentialField::text("resource", "Resource URL"),
                CredentialField::secret("key", "Key"),
                CredentialField::text("deployment", "Deployment").optional(),
            ],
        },
    ];
    let source = conversation_host::MemoryInference::new(platforms);
    let local = EndpointDraft {
        name: "Workstation".into(),
        kind: Some(EndpointKind::Compatible),
        values: [(
            BASE_URL.to_string(),
            "http://192.168.1.20:8080/v1".to_string(),
        )]
        .into(),
        secrets: [(API_KEY.to_string(), ApiKey::new("example-key"))].into(),
        models: vec!["coder-32b".into(), "general-8b".into()],
        ..Default::default()
    };
    let _ = source.save_now(local);
    source
}

/// The prompt the example running worker was given.
pub const WORKER_PROMPT: &str = "Fix the flaky gateway test in the engine.";
/// What the example running worker answered.
pub const WORKER_REPLY: &str = "The gateway test waited on a fixed port. It now asks the system for a free one, and the test passed 50 runs in a row.";

/// What the example asking worker asks the person.
pub const WORKER_QUESTION: &str = "Should the wire docs describe release 0.4 or what is on main?";
/// What the example asking worker says once answered.
pub const WORKER_ANSWERED: &str = "Thanks. The docs now describe that version.";

/// What the person asked the example coordinator.
pub const COORDINATOR_PROMPT: &str = "Get release 0.4 of the engine ready.";
/// What the example coordinator answered.
pub const COORDINATOR_REPLY: &str = "I split it into three tasks: the flaky gateway test, the wire docs and the harness pin. Two workers are on the first two; the pin waits for a cell.";
/// What the example coordinator says to anything else the person writes.
pub const COORDINATOR_NOTED: &str =
    "Noted. I will fold it into the plan and tell you here when a worker picks it up.";

/// The example sessions behind the projects.
pub struct DemoSessions {
    /// The scripted host they are on, apart from any backend.
    pub host: conversation_host::ScriptedHost,
    /// The running worker's finished transcript.
    pub done: conversation_model::schema::SessionId,
    /// The asking worker's transcript, whose question waits on the person.
    pub asking: conversation_model::schema::SessionId,
    /// The engine project's coordinator thread.
    pub thread: conversation_model::schema::SessionId,
}

/// The example workers' own transcripts and the coordinator's thread: a
/// scripted host, apart from any backend. Whatever the person writes in
/// the thread, the coordinator answers at once.
pub fn worker_transcripts() -> DemoSessions {
    use conversation_host::{
        ConversationHost as _, NewSession, ScriptedHost, ScriptedReply, ScriptedTool,
    };
    use conversation_model::schema::Block;
    use futures::FutureExt as _;
    let host = ScriptedHost::new();
    let session = |title: &str, prompt: &str, reply: ScriptedReply| {
        let session = host
            .create(NewSession {
                preset: "worker".into(),
                title: Some(title.into()),
                ..Default::default()
            })
            .now_or_never()
            .and_then(Result::ok)
            .expect("the scripted host creates a session at once");
        host.script(reply);
        let sent = host
            .send(&session, vec![Block::text(prompt)])
            .now_or_never();
        debug_assert!(matches!(sent, Some(Ok(()))), "the scripted reply starts");
        host.finish();
        session
    };
    let done = session(
        "Fix the flaky gateway test",
        WORKER_PROMPT,
        ScriptedReply::text(WORKER_REPLY),
    );
    let question = ScriptedTool::question(
        WORKER_QUESTION,
        &[("release", "Release 0.4"), ("main", "What is on main")],
    );
    let asking = session(
        "Update the wire docs",
        "Update the wire docs for the new approval fields.",
        ScriptedReply::text(WORKER_ANSWERED).with_tool(question),
    );
    let thread = session(
        "Engine release",
        COORDINATOR_PROMPT,
        ScriptedReply::text(COORDINATOR_REPLY),
    );
    // Once answered, the asking worker finishes its reply at once, and so
    // does the coordinator once written to.
    host.play_through(true);
    host.play_sends_through(true);
    host.standing_reply(ScriptedReply::text(COORDINATOR_NOTED));
    DemoSessions {
        host,
        done,
        asking,
        thread,
    }
}

/// Example workspaces with workers in every state, reported relative to
/// `now` (milliseconds since the epoch). Their transcripts open on
/// [`worker_transcripts`], never on a backend.
pub fn workers(now: u64) -> conversation_host::MemoryWorkers {
    use conversation_host::workers::{Cell, Repository, Worker, WorkerState, Workspace};
    let repo = |name: &str, branch: Option<&str>| Repository {
        name: name.into(),
        branch: branch.map(Into::into),
    };
    let worker = |id: &str, task: &str, repository: &str, state: WorkerState, cell: Cell| Worker {
        state,
        cell,
        reported_at: Some(now.saturating_sub(90_000)),
        ..Worker::new(id, task, repository)
    };
    let remote = || Cell::Remote("build-eu-1".into());
    let DemoSessions {
        host: transcripts,
        done: session,
        asking,
        thread,
    } = worker_transcripts();
    conversation_host::MemoryWorkers::new(vec![
        Workspace {
            thread: Some(thread),
            id: "engine".into(),
            name: "Engine release".into(),
            repositories: vec![repo("engine", Some("release/0.4")), repo("sdk", None)],
            workers: vec![
                Worker {
                    progress: Some(0.6),
                    steps: 42,
                    spent_cents: 118,
                    session: Some(session),
                    ..worker(
                        "w1",
                        "Fix the flaky gateway test",
                        "engine",
                        WorkerState::Running,
                        Cell::Local,
                    )
                },
                Worker {
                    progress: Some(0.25),
                    steps: 9,
                    spent_cents: 31,
                    session: Some(asking),
                    question: Some(WORKER_QUESTION.into()),
                    ..worker(
                        "w2",
                        "Update the wire docs",
                        "sdk",
                        WorkerState::Running,
                        remote(),
                    )
                },
                Worker {
                    reported_at: None,
                    ..worker(
                        "w3",
                        "Bump the pinned harness",
                        "sdk",
                        WorkerState::Queued,
                        remote(),
                    )
                },
            ],
        },
        Workspace {
            thread: None,
            id: "site".into(),
            name: "Docs site".into(),
            repositories: vec![repo("site", Some("main"))],
            workers: vec![
                Worker {
                    steps: 77,
                    spent_cents: 204,
                    progress: Some(1.),
                    ..worker(
                        "w4",
                        "Write the install guide",
                        "site",
                        WorkerState::Done,
                        Cell::Local,
                    )
                },
                Worker {
                    steps: 13,
                    spent_cents: 22,
                    error: Some("The link checker timed out.".into()),
                    ..worker(
                        "w5",
                        "Check every link",
                        "site",
                        WorkerState::Failed,
                        remote(),
                    )
                },
                Worker {
                    steps: 4,
                    spent_cents: 6,
                    progress: Some(0.1),
                    ..worker(
                        "w6",
                        "Tidy the changelog",
                        "site",
                        WorkerState::Paused,
                        Cell::Local,
                    )
                },
            ],
        },
    ])
    .with_transcripts(std::rc::Rc::new(transcripts))
}
