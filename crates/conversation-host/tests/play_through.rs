// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Play-through: an answer plays its own session's reply to the end, and
//! leaves every other open reply where it stood.

use conversation_host::{ConversationHost, NewSession, ScriptedHost, ScriptedReply, ScriptedTool};
use conversation_model::schema::{Block, QuestionId, SessionId};
use conversation_model::{Reply, Thread, Update};
use futures::executor::block_on;

fn open_question(host: &ScriptedHost, session: &SessionId) -> QuestionId {
    let mut thread = Thread::new();
    for event in host.events(session) {
        thread.apply(&Update::from(event));
    }
    thread
        .turns()
        .last()
        .and_then(|turn| turn.open_ask())
        .map(|ask| ask.id.clone())
        .expect("a question waits")
}

fn answered() -> Reply {
    Reply::Answered {
        selected: vec!["main".into()],
        text: None,
    }
}

#[test]
fn an_answer_plays_through_only_its_own_session() {
    let host = ScriptedHost::new();
    host.play_through(true);
    let asking = block_on(host.create(NewSession::default())).unwrap();
    let other = block_on(host.create(NewSession::default())).unwrap();
    let question = ScriptedTool::question("Which branch?", &[("main", "Main")]);
    host.script(ScriptedReply::text("Done with the docs.").with_tool(question));
    block_on(host.send(&asking, vec![Block::text("Update the docs")])).unwrap();
    host.finish();
    assert!(host.is_waiting(&asking));
    host.script(ScriptedReply::text("Still writing this one."));
    block_on(host.send(&other, vec![Block::text("Write")])).unwrap();
    let before = host.events(&other);

    let id = open_question(&host, &asking);
    block_on(host.answer(&asking, &id, answered())).unwrap();
    assert!(!host.is_waiting(&asking));
    assert!(host.is_busy(), "the other reply is still open");
    assert_eq!(
        host.events(&other),
        before,
        "the other session did not move"
    );
    let mut thread = Thread::new();
    for event in host.events(&asking) {
        thread.apply(&Update::from(event));
    }
    let turn = thread.turns().last().expect("the answered turn");
    assert!(
        !turn.state.is_open(),
        "the answered reply played to its end"
    );
    assert_eq!(turn.reply(), "Done with the docs.");

    // Only a pump moves the other reply on.
    host.finish();
    assert!(!host.is_busy());
}

#[test]
fn a_refused_answer_plays_nothing_through() {
    let host = ScriptedHost::new();
    host.play_through(true);
    let other = block_on(host.create(NewSession::default())).unwrap();
    host.script(ScriptedReply::text("Still writing this one."));
    block_on(host.send(&other, vec![Block::text("Write")])).unwrap();
    let before = host.events(&other);
    let unknown = QuestionId::new("qst_none");
    assert!(block_on(host.answer(&other, &unknown, answered())).is_err());
    assert_eq!(host.events(&other), before);
}
