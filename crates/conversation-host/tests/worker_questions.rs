// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A worker that waits on the person: the memory source's transcript host
//! clears its question once the host takes the person's answer, and
//! reports it; a refused answer leaves it waiting.

use conversation_host::workers::{Repository, Worker, WorkerChange, WorkerState, Workspace};
use conversation_host::{
    ConversationHost, MemoryWorkers, NewSession, ScriptedHost, ScriptedReply, ScriptedTool,
    WorkerSource,
};
use conversation_model::schema::{Block, QuestionId, SessionId};
use conversation_model::{Reply, Thread, Update};
use futures::StreamExt as _;
use futures::executor::block_on;
use std::rc::Rc;

const ASKED: &str = "Release 0.4 or main?";

/// A source with one worker whose session waits on a question, and that
/// question's id.
fn asking() -> (
    MemoryWorkers,
    Rc<dyn ConversationHost>,
    SessionId,
    QuestionId,
) {
    let host = ScriptedHost::new();
    let session = block_on(host.create(NewSession::default())).expect("a session");
    let question = ScriptedTool::question(ASKED, &[("release", "Release"), ("main", "Main")]);
    host.script(ScriptedReply::text("Done.").with_tool(question));
    block_on(host.send(&session, vec![Block::text("Update the docs")])).expect("sent");
    host.finish();
    let mut thread = Thread::new();
    for event in host.events(&session) {
        thread.apply(&Update::from(event));
    }
    let id = thread
        .turns()
        .last()
        .and_then(|turn| turn.open_ask())
        .map(|ask| ask.id.clone())
        .expect("a question waits");
    let source = MemoryWorkers::new(vec![Workspace {
        thread: None,
        id: "ws".into(),
        name: "Release".into(),
        repositories: vec![Repository {
            name: "sdk".into(),
            branch: None,
        }],
        workers: vec![Worker {
            state: WorkerState::Running,
            session: Some(session.clone()),
            question: Some(ASKED.into()),
            ..Worker::new("w1", "Update the docs", "sdk")
        }],
    }])
    .with_transcripts(Rc::new(host));
    let transcripts = source.transcripts().expect("a transcript host");
    (source, transcripts, session, id)
}

fn question_of(source: &MemoryWorkers) -> Option<String> {
    let workspaces = block_on(source.workspaces()).expect("a read");
    workspaces[0].workers[0].question.clone()
}

#[test]
fn an_answer_the_host_takes_clears_the_question_and_is_reported() {
    let (source, transcripts, session, question) = asking();
    let mut changes = source.changes().expect("changes");
    let reply = Reply::Answered {
        selected: vec!["main".into()],
        text: None,
    };
    block_on(transcripts.answer(&session, &question, reply)).expect("answered");
    assert_eq!(question_of(&source), None);
    match block_on(changes.next()) {
        Some(WorkerChange::Updated { workspace, worker }) => {
            assert_eq!(workspace, "ws");
            assert_eq!(worker.id, "w1");
            assert_eq!(worker.question, None);
        }
        other => panic!("expected the worker's change, got {other:?}"),
    }
    // Nothing else waits on that session now.
    assert!(!source.answered_in(&session));
}

#[test]
fn a_refused_answer_leaves_the_worker_waiting() {
    let (source, transcripts, session, _) = asking();
    let unknown = QuestionId::new("qst_none");
    let reply = Reply::Answered {
        selected: vec!["main".into()],
        text: None,
    };
    assert!(block_on(transcripts.answer(&session, &unknown, reply)).is_err());
    assert_eq!(question_of(&source).as_deref(), Some(ASKED));
}
