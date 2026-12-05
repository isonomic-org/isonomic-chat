// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A coordinator's thread, as a demo plays it: a workspace names its
//! thread, and the scripted host answers whatever the person writes there
//! with its standing reply, played through at once.

use conversation_host::WorkerSource as _;
use conversation_host::workers::Workspace;
use conversation_host::{ConversationHost, MemoryWorkers, NewSession, ScriptedHost, ScriptedReply};
use conversation_model::schema::{Block, SessionId};
use conversation_model::{Thread, Update};
use futures::executor::block_on;

fn reply_text(host: &ScriptedHost, session: &SessionId) -> Vec<String> {
    let mut thread = Thread::new();
    for event in host.events(session) {
        thread.apply(&Update::from(event));
    }
    thread.turns().iter().map(|turn| turn.reply()).collect()
}

#[test]
fn a_workspace_names_its_thread() {
    let source = MemoryWorkers::new(vec![Workspace {
        id: "ws".into(),
        name: "Release".into(),
        repositories: Vec::new(),
        workers: Vec::new(),
        thread: Some(SessionId::new("ses_1")),
    }]);
    let read = block_on(source.workspaces()).expect("read");
    assert_eq!(read[0].thread, Some(SessionId::new("ses_1")));
}

#[test]
fn a_standing_reply_answers_once_the_script_runs_out() {
    let host = ScriptedHost::new();
    let session = block_on(host.create(NewSession::default())).expect("a session");
    // Nothing scripted and no standing reply: refused.
    let refused = block_on(host.send(&session, vec![Block::text("Hello")]));
    assert_eq!(refused.map_err(|e| e.code), Err("no_script".to_string()));

    host.script(ScriptedReply::text("First."));
    host.standing_reply(ScriptedReply::text("Noted."));
    host.play_sends_through(true);
    for prompt in ["One", "Two", "Three"] {
        block_on(host.send(&session, vec![Block::text(prompt)])).expect("sent");
        // Played through: nothing is left open to pump.
        assert!(!host.is_busy());
    }
    assert_eq!(reply_text(&host, &session), ["First.", "Noted.", "Noted."]);
}

#[test]
fn without_play_sends_through_a_sent_reply_waits_to_be_pumped() {
    let host = ScriptedHost::new();
    let session = block_on(host.create(NewSession::default())).expect("a session");
    host.standing_reply(ScriptedReply::text("Noted."));
    // Answers playing through leave a sent reply to its pump.
    host.play_through(true);
    block_on(host.send(&session, vec![Block::text("One")])).expect("sent");
    assert!(host.is_busy());
    host.finish();
    assert!(!host.is_busy());
}
