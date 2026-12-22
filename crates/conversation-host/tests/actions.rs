// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! User-action tokens through the scripted host: an answer with values and
//! an action on a shown component go with a token minted for their call;
//! without a way to mint one an action is refused and nothing is sent; a
//! component takes one action; and a token never shows.

use conversation_host::{
    ActionTarget, ConversationHost, NewSession, ScriptedHost, ScriptedReply, ScriptedTool,
    UserActionToken, UserActions, missing_user_action,
};
use conversation_model::schema::{
    Block, CallId, DisplayOutcome, Event, SessionId, ToolKind, Value,
};
use conversation_model::{ComponentAction, Thread};
use futures::executor::block_on;
use futures::{FutureExt as _, future};
use std::cell::RefCell;
use std::rc::Rc;

const SECRET: &str = "tok-secret-";

/// A minting closure that hands out numbered tokens and keeps each target.
fn minter() -> (UserActions, Rc<RefCell<Vec<ActionTarget>>>) {
    let minted = Rc::new(RefCell::new(Vec::new()));
    let seen = minted.clone();
    let mint: UserActions = Rc::new(move |_: &SessionId, target: &ActionTarget| {
        seen.borrow_mut().push(target.clone());
        let n = seen.borrow().len();
        future::ready(Ok(UserActionToken::new(format!("{SECRET}{n}")))).boxed_local()
    });
    (mint, minted)
}

fn cards() -> Value {
    let cards = ["Kite 13", "Arrow 2", "Dune 4"]
        .into_iter()
        .map(|title| Value::object([("title", Value::from(title))]))
        .collect::<Vec<_>>();
    Value::object([
        ("title", Value::from("Tents")),
        ("cards", Value::Array(cards)),
        ("fallback_text", Value::from("Kite 13, Arrow 2 or Dune 4.")),
    ])
}

/// A session whose first reply showed three cards, played to its end.
fn shown(host: &ScriptedHost) -> (SessionId, CallId) {
    let session = block_on(host.create(NewSession::default())).expect("a session");
    host.script(
        ScriptedReply::text("Here are three.")
            .with_tool(ScriptedTool::display("show_cards", cards())),
    );
    block_on(host.send(&session, vec![Block::text("Show me tents")])).expect("sent");
    host.finish();
    let thread = Thread::from_events(&host.events(&session));
    let call = thread.turns()[0].tools[0].clone();
    assert_eq!(call.kind, ToolKind::Display);
    assert_eq!(call.display, Some(DisplayOutcome::Shown));
    (session, call.call)
}

fn pick(call: &CallId, index: u64) -> ComponentAction {
    ComponentAction {
        component: "show_cards".into(),
        call: call.clone(),
        action: "pick".into(),
        values: Value::object([("index", Value::from(index))]),
        text: "I choose Arrow 2.".into(),
    }
}

fn turns(host: &ScriptedHost, session: &SessionId) -> usize {
    Thread::from_events(&host.events(session)).turns().len()
}

#[test]
fn an_action_goes_with_a_token_minted_for_its_call() {
    let host = ScriptedHost::new();
    let (mint, minted) = minter();
    host.with_user_actions(mint);
    host.take_actions(true);
    assert!(host.takes_actions());
    let (session, call) = shown(&host);

    host.script(ScriptedReply::text("Arrow 2 it is."));
    block_on(host.act(&session, pick(&call, 1))).expect("taken");
    assert_eq!(*minted.borrow(), [ActionTarget::Action(call.clone())]);
    let actions = host.actions();
    let [(action, token)] = actions.as_slice() else {
        panic!("one action: {actions:?}");
    };
    assert_eq!(action, &pick(&call, 1));
    assert_eq!(token, &UserActionToken::new(format!("{SECRET}1")));

    // It went as the person's message, sentence and action.
    host.finish();
    let thread = Thread::from_events(&host.events(&session));
    assert_eq!(thread.turns().len(), 2);
    assert_eq!(thread.action_on(&call), Some(&pick(&call, 1)));
    assert_eq!(thread.turns()[1].prompt, "I choose Arrow 2.");
}

#[test]
fn a_component_takes_one_action() {
    let host = ScriptedHost::new();
    host.with_user_actions(minter().0);
    host.take_actions(true);
    let (session, call) = shown(&host);
    host.script(ScriptedReply::text("Arrow 2 it is."))
        .script(ScriptedReply::text("Never sent."));
    block_on(host.act(&session, pick(&call, 1))).expect("taken");
    host.finish();
    let again = block_on(host.act(&session, pick(&call, 2))).expect_err("frozen");
    assert_eq!(again.code, "invalid_input");
    assert_eq!(host.actions().len(), 1);
    assert_eq!(turns(&host, &session), 2, "nothing more was sent");
}

#[test]
fn without_a_way_to_mint_tokens_an_action_is_refused_and_nothing_is_sent() {
    let host = ScriptedHost::new();
    host.take_actions(true);
    let (session, call) = shown(&host);
    host.script(ScriptedReply::text("Never sent."));
    let refused = block_on(host.act(&session, pick(&call, 1))).expect_err("refused");
    assert_eq!(refused, missing_user_action());
    assert_eq!(refused.code, "missing_user_action");
    assert!(host.actions().is_empty());
    assert_eq!(turns(&host, &session), 1);
}

#[test]
fn a_host_that_takes_no_actions_refuses_one_before_minting() {
    let host = ScriptedHost::new();
    let (mint, minted) = minter();
    host.with_user_actions(mint);
    assert!(!host.takes_actions(), "off unless set");
    let (session, call) = shown(&host);
    let refused = block_on(host.act(&session, pick(&call, 0))).expect_err("refused");
    assert_eq!(refused.code, "unsupported");
    assert!(minted.borrow().is_empty());
    assert_eq!(turns(&host, &session), 1);
}

#[test]
fn an_action_the_component_cannot_take_is_refused_and_leaves_it_open() {
    let host = ScriptedHost::new();
    host.with_user_actions(minter().0);
    host.take_actions(true);
    let (session, call) = shown(&host);
    host.script(ScriptedReply::text("Dune 4 it is."));
    // No fourth card, no such action, no such component, no such call.
    let refusals = [
        pick(&call, 3),
        ComponentAction {
            action: "accept".into(),
            ..pick(&call, 0)
        },
        ComponentAction {
            component: "show_recommendation".into(),
            ..pick(&call, 0)
        },
        pick(&CallId::new("call_9999"), 0),
    ];
    for action in refusals {
        let refused = block_on(host.act(&session, action.clone())).expect_err("refused");
        assert_eq!(refused.code, "invalid_input", "{action:?}");
    }
    assert_eq!(turns(&host, &session), 1);
    // The component is still open for a good one.
    block_on(host.act(&session, pick(&call, 2))).expect("taken");
    assert_eq!(host.actions().len(), 1);
}

#[test]
fn a_refused_send_leaves_the_component_open() {
    let host = ScriptedHost::new();
    host.with_user_actions(minter().0);
    host.take_actions(true);
    let (session, call) = shown(&host);
    // Nothing is scripted to reply: the send is refused.
    let refused = block_on(host.act(&session, pick(&call, 1))).expect_err("refused");
    assert_eq!(refused.code, "no_script");
    assert!(host.actions().is_empty());
    host.script(ScriptedReply::text("Arrow 2 it is."));
    block_on(host.act(&session, pick(&call, 1))).expect("taken on a second try");
    assert_eq!(host.actions().len(), 1);
}

fn review() -> ScriptedTool {
    ScriptedTool::ask_tool(
        "ask_review",
        Value::object([
            ("title", Value::from("Reply to Sam")),
            ("draft", Value::from("Thanks, Sam.")),
        ]),
    )
}

/// A session whose reply waits on an ask call; its call.
fn asking(host: &ScriptedHost) -> (SessionId, CallId) {
    let session = block_on(host.create(NewSession::default())).expect("a session");
    host.script(ScriptedReply::text("Sent.").with_tool(review()));
    block_on(host.send(&session, vec![Block::text("Draft a reply")])).expect("sent");
    host.finish();
    let thread = Thread::from_events(&host.events(&session));
    (session, thread.turns()[0].tools[0].call.clone())
}

fn answered(decision: &str) -> Value {
    Value::object([
        ("answered", Value::Bool(true)),
        (
            "values",
            Value::object([("decision", Value::from(decision))]),
        ),
    ])
}

#[test]
fn an_answer_with_values_goes_with_a_token_for_the_calls_result() {
    let host = ScriptedHost::new();
    let (mint, minted) = minter();
    host.with_user_actions(mint);
    let (session, call) = asking(&host);
    block_on(host.answer_call(&session, &call, answered("approve"))).expect("answered");
    assert_eq!(*minted.borrow(), [ActionTarget::Result(call.clone())]);
    assert_eq!(
        host.answer_tokens(),
        [(call, Some(UserActionToken::new(format!("{SECRET}1"))))]
    );
}

#[test]
fn a_skip_carries_no_token() {
    let host = ScriptedHost::new();
    let (mint, minted) = minter();
    host.with_user_actions(mint);
    let (session, call) = asking(&host);
    let skipped = Value::object([
        ("answered", Value::Bool(false)),
        ("reason", Value::from("skipped")),
    ]);
    block_on(host.answer_call(&session, &call, skipped)).expect("answered");
    assert!(minted.borrow().is_empty());
    assert_eq!(host.answer_tokens(), [(call, None)]);
}

#[test]
fn without_a_way_to_mint_tokens_an_answer_goes_as_before() {
    let host = ScriptedHost::new();
    let (session, call) = asking(&host);
    block_on(host.answer_call(&session, &call, answered("reject"))).expect("answered");
    assert_eq!(host.answer_tokens(), [(call, None)]);
    let result = host
        .events(&session)
        .into_iter()
        .find_map(|e| match e.event {
            Event::ToolResult(result) => Some(result),
            _ => None,
        });
    let content = result.expect("the call's result").content;
    assert_eq!(
        content,
        [Block::Json {
            value: answered("reject")
        }]
    );
}

#[test]
fn a_token_never_shows_in_what_the_host_reports() {
    let host = ScriptedHost::new();
    host.with_user_actions(minter().0);
    host.take_actions(true);
    let (session, call) = shown(&host);
    host.script(ScriptedReply::text("Arrow 2 it is."));
    block_on(host.act(&session, pick(&call, 1))).expect("taken");
    let (ask_session, ask_call) = asking(&host);
    block_on(host.answer_call(&ask_session, &ask_call, answered("approve"))).expect("answered");
    let printed = format!("{:?} {:?}", host.actions(), host.answer_tokens());
    assert!(!printed.contains(SECRET), "{printed}");
    assert!(printed.contains("UserActionToken(..)"));
    let token = UserActionToken::new(format!("{SECRET}7"));
    assert!(!format!("{token:?} {:#?}", Some(&token)).contains(SECRET));
    assert_eq!(token.as_str(), format!("{SECRET}7"));
}
