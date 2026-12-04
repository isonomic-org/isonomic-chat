// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Tests: a scripted worker over an in-memory duplex, no cell, no network.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::schema as acp;
use agent_client_protocol::{Agent, ByteStreams};
use async_trait::async_trait;
use tokio::sync::Notify;
use tokio_util::compat::{TokioAsyncReadCompatExt, TokioAsyncWriteCompatExt};

use crate::*;

#[derive(Clone)]
enum Step {
    Update(Box<acp::SessionUpdate>),
    Ask(Vec<acp::PermissionOption>),
    ReadFile,
    Terminal,
    WaitForCancel,
}

#[derive(Default)]
struct Seen {
    outcomes: Mutex<Vec<Option<String>>>,
    host_calls: Mutex<Vec<bool>>,
    cancelled: Notify,
}

fn chunk(text: &str) -> acp::ContentChunk {
    acp::ContentChunk::new(acp::ContentBlock::Text(acp::TextContent::new(text)))
}

fn spawn_agent(version: ProtocolVersion, script: Vec<Step>, seen: Arc<Seen>) -> cell::Wire {
    let (client_w, agent_r) = tokio::io::duplex(1 << 16);
    let (agent_w, client_r) = tokio::io::duplex(1 << 16);
    let on_cancel = seen.clone();
    let agent = Agent
        .v1()
        .name("scripted")
        .on_receive_request(
            async move |_: acp::InitializeRequest, responder, _cx| {
                responder.respond(acp::InitializeResponse::new(version))
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_request(
            async move |_: acp::NewSessionRequest, responder, _cx| {
                responder.respond(acp::NewSessionResponse::new("s1"))
            },
            agent_client_protocol::on_receive_request!(),
        )
        .on_receive_notification(
            async move |_: acp::CancelNotification, _cx| {
                on_cancel.cancelled.notify_one();
                Ok(())
            },
            agent_client_protocol::on_receive_notification!(),
        )
        .on_receive_request(
            async move |req: acp::PromptRequest, responder, cx| {
                let script = script.clone();
                let seen = seen.clone();
                let cx2 = cx.clone();
                cx.spawn(async move {
                    let sid = req.session_id;
                    let mut reason = acp::StopReason::EndTurn;
                    for step in script {
                        match step {
                            Step::Update(u) => {
                                cx2.send_notification(acp::SessionNotification::new(
                                    sid.clone(),
                                    *u,
                                ))?;
                            }
                            Step::Ask(options) => {
                                let tool = acp::ToolCallUpdate::new(
                                    "t1",
                                    acp::ToolCallUpdateFields::new().title("run tests"),
                                );
                                let r = cx2
                                    .send_request(acp::RequestPermissionRequest::new(
                                        sid.clone(),
                                        tool,
                                        options,
                                    ))
                                    .block_task()
                                    .await?;
                                let picked = match r.outcome {
                                    acp::RequestPermissionOutcome::Selected(s) => {
                                        Some(s.option_id.0.to_string())
                                    }
                                    _ => None,
                                };
                                seen.outcomes.lock().unwrap().push(picked);
                            }
                            Step::ReadFile => {
                                let r = cx2
                                    .send_request(acp::ReadTextFileRequest::new(
                                        sid.clone(),
                                        "/etc/hosts",
                                    ))
                                    .block_task()
                                    .await;
                                seen.host_calls.lock().unwrap().push(r.is_ok());
                            }
                            Step::Terminal => {
                                let r = cx2
                                    .send_request(acp::CreateTerminalRequest::new(
                                        sid.clone(),
                                        "ls",
                                    ))
                                    .block_task()
                                    .await;
                                seen.host_calls.lock().unwrap().push(r.is_ok());
                            }
                            Step::WaitForCancel => {
                                seen.cancelled.notified().await;
                                reason = acp::StopReason::Cancelled;
                            }
                        }
                    }
                    responder.respond(acp::PromptResponse::new(reason))
                })
            },
            agent_client_protocol::on_receive_request!(),
        );
    tokio::spawn(agent.connect_to(ByteStreams::new(agent_w.compat_write(), agent_r.compat())));
    cell::Wire {
        to_cell: Box::new(client_w),
        from_cell: Box::new(client_r),
    }
}

#[derive(Default)]
struct Recorder(Mutex<Vec<WorkerEvent>>);

impl WorkerSink for Recorder {
    fn event(&self, event: WorkerEvent) {
        self.0.lock().unwrap().push(event);
    }
}

/// Answers every ask the same way and remembers what it was asked.
struct Answer(Result<Decision, ApprovalError>, Mutex<Vec<PermissionAsk>>);

#[async_trait]
impl Approvals for Answer {
    async fn decide(&self, ask: PermissionAsk) -> Result<Decision, ApprovalError> {
        self.1.lock().unwrap().push(ask);
        self.0.clone()
    }
}

/// Never answers, as a person who walked away.
struct Never(Notify);

#[async_trait]
impl Approvals for Never {
    async fn decide(&self, _: PermissionAsk) -> Result<Decision, ApprovalError> {
        self.0.notify_one();
        std::future::pending().await
    }
}

fn options() -> Vec<acp::PermissionOption> {
    vec![
        acp::PermissionOption::new("allow", "Allow", acp::PermissionOptionKind::AllowOnce),
        acp::PermissionOption::new("reject", "Reject", acp::PermissionOptionKind::RejectOnce),
    ]
}

async fn run(
    script: Vec<Step>,
    approvals: Arc<dyn Approvals>,
) -> (Result<StopReason, WorkerError>, Arc<Recorder>, Arc<Seen>) {
    let seen = Arc::new(Seen::default());
    let wire = spawn_agent(ProtocolVersion::V1, script, seen.clone());
    let sink = Arc::new(Recorder::default());
    let worker = Worker::start(
        wire,
        WorkerParts {
            cwd: "/work".into(),
            sink: sink.clone(),
            approvals,
        },
    )
    .await
    .unwrap();
    assert_eq!(worker.session(), "s1");
    let r = tokio::time::timeout(Duration::from_secs(10), worker.prompt("go"))
        .await
        .unwrap();
    worker.close().await.unwrap();
    (r, sink, seen)
}

fn answer(d: Result<Decision, ApprovalError>) -> Arc<Answer> {
    Arc::new(Answer(d, Mutex::new(vec![])))
}

#[tokio::test]
async fn a_turn_streams_updates_in_order() {
    let tool = acp::ToolCall::new("t1", "cargo test")
        .kind(acp::ToolKind::Execute)
        .status(acp::ToolCallStatus::InProgress);
    let done = acp::ToolCallUpdate::new(
        "t1",
        acp::ToolCallUpdateFields::new().status(acp::ToolCallStatus::Completed),
    );
    let plan = acp::Plan::new(vec![acp::PlanEntry::new(
        "fix the bug",
        acp::PlanEntryPriority::High,
        acp::PlanEntryStatus::InProgress,
    )]);
    let script = vec![
        Step::Update(Box::new(acp::SessionUpdate::AgentThoughtChunk(chunk(
            "hmm",
        )))),
        Step::Update(Box::new(acp::SessionUpdate::Plan(plan))),
        Step::Update(Box::new(acp::SessionUpdate::ToolCall(tool))),
        Step::Update(Box::new(acp::SessionUpdate::ToolCallUpdate(done))),
        Step::Update(Box::new(acp::SessionUpdate::AgentMessageChunk(chunk(
            "done",
        )))),
    ];
    let (r, sink, _) = run(script, answer(Ok(Decision::Deny))).await;
    assert_eq!(r.unwrap(), StopReason::EndTurn);
    let events = sink.0.lock().unwrap().clone();
    assert_eq!(
        events,
        [
            WorkerEvent::Thought("hmm".into()),
            WorkerEvent::Plan(vec![PlanStep {
                content: "fix the bug".into(),
                status: StepStatus::InProgress
            }]),
            WorkerEvent::ToolStarted {
                id: "t1".into(),
                title: "cargo test".into(),
                kind: ToolKind::Execute,
                status: ToolStatus::InProgress
            },
            WorkerEvent::ToolUpdated {
                id: "t1".into(),
                title: None,
                status: Some(ToolStatus::Completed)
            },
            WorkerEvent::Text("done".into()),
            WorkerEvent::Stopped(StopReason::EndTurn),
        ]
    );
}

#[tokio::test]
async fn an_approved_request_is_allowed() {
    let approvals = answer(Ok(Decision::AllowOnce));
    let (r, _, seen) = run(vec![Step::Ask(options())], approvals.clone()).await;
    r.unwrap();
    assert_eq!(*seen.outcomes.lock().unwrap(), [Some("allow".to_string())]);
    let asked = approvals.1.lock().unwrap();
    assert_eq!(asked[0].tool_call, "t1");
    assert_eq!(asked[0].title.as_deref(), Some("run tests"));
    assert_eq!(asked[0].choices.len(), 2);
}

#[tokio::test]
async fn denied_failed_or_unmatched_answers_reject() {
    let cases: [Result<Decision, ApprovalError>; 3] = [
        Ok(Decision::Deny),
        Err(ApprovalError("approval path down".into())),
        // Only a one-time allow is offered, so a standing allow matches nothing.
        Ok(Decision::AllowAlways),
    ];
    for d in cases {
        let (r, _, seen) = run(vec![Step::Ask(options())], answer(d)).await;
        r.unwrap();
        assert_eq!(*seen.outcomes.lock().unwrap(), [Some("reject".to_string())]);
    }
}

#[tokio::test]
async fn no_reject_option_means_cancelled_never_allow() {
    let only_allow = vec![acp::PermissionOption::new(
        "allow",
        "Allow",
        acp::PermissionOptionKind::AllowOnce,
    )];
    let (r, _, seen) = run(vec![Step::Ask(only_allow)], answer(Ok(Decision::Deny))).await;
    r.unwrap();
    assert_eq!(*seen.outcomes.lock().unwrap(), [None]);
}

#[tokio::test]
async fn host_files_and_terminals_are_refused() {
    let (r, sink, seen) = run(
        vec![Step::ReadFile, Step::Terminal],
        answer(Ok(Decision::AllowAlways)),
    )
    .await;
    r.unwrap();
    assert_eq!(*seen.host_calls.lock().unwrap(), [false, false]);
    let refused: Vec<_> = sink
        .0
        .lock()
        .unwrap()
        .iter()
        .filter_map(|e| match e {
            WorkerEvent::Refused { method } => Some(method.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(refused, ["fs/read_text_file", "terminal/create"]);
}

#[tokio::test]
async fn cancel_answers_pending_asks_and_ends_the_turn() {
    let seen = Arc::new(Seen::default());
    let wire = spawn_agent(
        ProtocolVersion::V1,
        vec![Step::Ask(options()), Step::WaitForCancel],
        seen.clone(),
    );
    let never = Arc::new(Never(Notify::new()));
    let worker = Arc::new(
        Worker::start(
            wire,
            WorkerParts {
                cwd: "/work".into(),
                sink: Arc::new(Recorder::default()),
                approvals: never.clone(),
            },
        )
        .await
        .unwrap(),
    );
    let turn = tokio::spawn({
        let w = worker.clone();
        async move { w.prompt("go").await }
    });
    never.0.notified().await;
    worker.cancel().unwrap();
    let r = tokio::time::timeout(Duration::from_secs(10), turn)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(r.unwrap(), StopReason::Cancelled);
    assert_eq!(*seen.outcomes.lock().unwrap(), [None]);
}

/// A worker that answers `initialize` by hand with `version`, below the SDK.
fn raw_agent(version: u16) -> cell::Wire {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let (client_w, agent_r) = tokio::io::duplex(1 << 16);
    let (mut agent_w, client_r) = tokio::io::duplex(1 << 16);
    tokio::spawn(async move {
        let mut lines = BufReader::new(agent_r).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let msg: serde_json::Value = serde_json::from_str(&line).unwrap();
            if msg["method"] == "initialize" {
                let reply = serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": msg["id"],
                    "result": {"protocolVersion": version, "agentCapabilities": {}, "authMethods": []},
                });
                agent_w
                    .write_all(format!("{reply}\n").as_bytes())
                    .await
                    .unwrap();
            }
        }
    });
    cell::Wire {
        to_cell: Box::new(client_w),
        from_cell: Box::new(client_r),
    }
}

#[tokio::test]
async fn another_protocol_version_is_rejected() {
    for version in [0, 2] {
        let r = Worker::start(
            raw_agent(version),
            WorkerParts {
                cwd: "/work".into(),
                sink: Arc::new(Recorder::default()),
                approvals: answer(Ok(Decision::AllowOnce)),
            },
        )
        .await;
        assert!(r.is_err(), "version {version} accepted");
    }
}
