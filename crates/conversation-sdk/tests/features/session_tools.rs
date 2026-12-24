// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The tool desk (`SessionTools`) over the SDK's channel: the app's own
//! tools and its ask tools offered together, a call answered with no view
//! on its session, one result however often the app stops, and the tools
//! offered again once the engine is back.

use crate::backend::Rig;
use crate::steps::*;
use conversation_host::{ClientChannel, ClientOutcome, ConversationHost, HostChannel, HostFuture};
use conversation_model::schema::ask::{ASK_SPECS, ask_tool_spec};
use conversation_model::schema::{
    Block, CallId, Concurrency, Effect, ErrorInfo, SessionId, ToolKind, ToolOutcome, ToolSpec,
    Value,
};
use conversation_model::{Reply, Thread, ToolUse, TurnState};
use conversation_sdk::{AppTool, SdkChannel, SessionTools, ToolsEvent};
use futures::FutureExt as _;
use futures::future::{Either, LocalBoxFuture, select};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

const FORM: &str =
    r#"{"title":"Your booking","fields":[{"name":"name","label":"Name","kind":"text"}]}"#;

/// What the tool wrote, keyed by the call that wrote it.
type Rows = Rc<RefCell<BTreeMap<String, String>>>;

/// Writes a note, one a call however often it runs.
#[derive(Clone, Default)]
struct AddNote {
    rows: Rows,
    runs: Rc<RefCell<usize>>,
    effects: Vec<Effect>,
}

impl AppTool for AddNote {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "add_note".into(),
            description: "Add a note to the open document.".into(),
            input_schema: cross(&note_schema()),
            kind: ToolKind::Client,
            effects: self.effects.clone(),
            concurrency: Concurrency::Serial,
            scope: None,
        }
    }

    fn run(&self, _: &SessionId, call: &ToolUse) -> LocalBoxFuture<'static, ClientOutcome> {
        *self.runs.borrow_mut() += 1;
        let outcome = match call.input.get("note").and_then(Value::as_str) {
            Some(note) => {
                let key = call.call.as_str().to_owned();
                self.rows.borrow_mut().insert(key, note.to_owned());
                Ok(vec![Block::text(format!("Added {note}."))])
            }
            None => Err(ErrorInfo::new("tool.bad_input", "No note to add.")),
        };
        futures::future::ready(outcome).boxed_local()
    }
}

impl AddNote {
    fn notes(&self) -> Vec<String> {
        self.rows.borrow().values().cloned().collect()
    }
}

/// A channel whose answers never go out: an app killed after its tool
/// wrote and before it answered.
struct NeverAnswers(SdkChannel);

impl ClientChannel for NeverAnswers {
    fn register(&self, session: &SessionId, specs: Vec<ToolSpec>) -> HostFuture<()> {
        self.0.register(session, specs)
    }

    fn result(&self, _: &SessionId, _: &CallId, _: ClientOutcome) -> HostFuture<()> {
        futures::future::pending().boxed_local()
    }
}

fn desk(
    rig: &Rig,
    channel: impl ClientChannel + 'static,
) -> (SessionTools, LocalBoxFuture<'static, ()>) {
    SessionTools::new(
        Rc::new(rig.sdk.clone()),
        Rc::new(channel),
        Rc::new(|time: Duration| tokio::time::sleep(time).boxed_local()),
    )
}

fn channel(rig: &Rig) -> SdkChannel {
    SdkChannel::new(rig.app.agents())
}

fn tool(tool: &AddNote) -> [Rc<dyn AppTool>; 1] {
    [Rc::new(tool.clone())]
}

fn asks() -> Vec<ToolSpec> {
    let form = ASK_SPECS.iter().filter(|spec| spec.name == "ask_form");
    form.map(ask_tool_spec).collect()
}

/// `scenario`, with the desk's work going on beside it.
async fn beside<T>(work: LocalBoxFuture<'static, ()>, scenario: impl Future<Output = T>) -> T {
    match select(work, Box::pin(scenario)).await {
        Either::Right((done, _)) => done,
        Either::Left(_) => panic!("the desk's work ended"),
    }
}

async fn eventually(what: &str, holds: impl Fn() -> bool) {
    within(30, async {
        while !holds() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await;
    assert!(holds(), "{what}");
}

/// The session's log so far, folded.
async fn read(rig: &Rig, session: &SessionId, done: impl Fn(&Thread) -> bool) -> Thread {
    let (mut thread, mut updates) = rig.follow(session, 0).await;
    rig.until(&mut thread, &mut updates, done).await;
    thread
}

fn calls_note(rig: &Rig, note: &str, then: &str) {
    rig.script(|memory| {
        let input = format!(r#"{{"note":"{note}"}}"#);
        memory.model.calls(&[("add_note", &input)]);
        memory.model.text(then);
    });
}

fn offers(rig: &Rig) -> usize {
    let calls = rig.memory().expect("in memory").engine().calls();
    let offers = calls.iter().filter(|c| c.method == "tools.register_client");
    offers.count()
}

/// tools.desk-both
#[test]
fn an_app_tool_and_an_ask_in_one_turn_both_work() {
    let rig = Rig::new();
    if !rig.in_memory() {
        crate::skip!("the model is scripted");
    }
    let note = AddNote::default();
    let (desk, work) = desk(&rig, channel(&rig));
    desk.set_asks(asks());
    desk.add_tools(tool(&note));
    rig.run(beside(work, async {
        let session = rig.session().await;
        desk.open(&session);
        rig.script(|memory| {
            let calls = [("add_note", r#"{"note":"Milk"}"#), ("ask_form", FORM)];
            memory.model.calls(&calls);
            memory.model.text("Both done.");
        });
        let (mut thread, mut updates) = rig.follow(&session, 0).await;
        let sent = rig.sdk.send(&session, text("Note it, then ask me"));
        within(30, sent).await.expect("send");
        rig.until(&mut thread, &mut updates, |t| {
            t.turns().last().is_some_and(|turn| {
                turn.open_ask().is_some() && turn.tools.iter().any(|c| c.outcome.is_some())
            })
        })
        .await;
        assert_eq!(note.notes(), ["Milk"]);
        assert_eq!(offers(&rig), 1, "one offer holds both");

        // The ask stays the person's: the desk never answered it.
        let ask = thread.turns()[0].open_ask().expect("open").clone();
        let call = ask.call.expect("a call");
        assert!(!desk.handled(&call));
        let given = Value::object([("name", Value::String("Ana".into()))]);
        let answer = Reply::Given(given).envelope().expect("an envelope");
        let answered = rig.sdk.answer_call(&session, &call, answer);
        within(30, answered).await.expect("answer");
        rig.until(&mut thread, &mut updates, |t| over(t, 0)).await;
        assert_eq!(thread.turns()[0].state, TurnState::Done);
        assert_eq!(thread.turns()[0].reply(), "Both done.");
    }));
}

/// tools.desk-off-screen
#[test]
fn a_session_no_view_shows_uses_a_tool() {
    let rig = Rig::new();
    if !rig.in_memory() {
        crate::skip!("the model is scripted");
    }
    let note = AddNote::default();
    // Through the host's own calls, as a view's desk does.
    let (desk, work) = desk(&rig, HostChannel(Rc::new(rig.sdk.clone())));
    desk.add_tools(tool(&note));
    rig.run(beside(work, async {
        let (shown, hidden) = (rig.session().await, rig.session().await);
        desk.open(&hidden);
        desk.open(&shown);
        calls_note(&rig, "Bread", "Added.");
        let sent = rig.sdk.send(&hidden, text("Note bread"));
        within(30, sent).await.expect("send");
        let thread = read(&rig, &hidden, |t| over(t, 0)).await;
        assert_eq!(thread.turns()[0].reply(), "Added.");
        assert_eq!(note.notes(), ["Bread"]);
        eventually("nothing runs any more", || desk.running() == 0).await;
    }));
}

/// tools.desk-app-killed
#[test]
fn an_app_killed_before_its_answer_leaves_one_result() {
    let rig = Rig::new();
    if !rig.in_memory() {
        crate::skip!("the model is scripted");
    }
    let note = AddNote::default();
    rig.run(async {
        let session = rig.session().await;
        let (first, work) = desk(&rig, NeverAnswers(channel(&rig)));
        first.add_tools(tool(&note));
        beside(work, async {
            first.open(&session);
            calls_note(&rig, "Eggs", "Added.");
            let sent = rig.sdk.send(&session, text("Note eggs"));
            within(30, sent).await.expect("send");
            eventually("the tool wrote", || !note.notes().is_empty()).await;
        })
        .await;
        // The app is gone: its work was dropped with the call unanswered.
        let waiting = read(&rig, &session, |t| {
            t.turns().last().is_some_and(|turn| !turn.tools.is_empty())
        })
        .await;
        assert_eq!(waiting.turns()[0].tools[0].outcome, None);

        // It starts again and looks at its sessions, with no view on any.
        let (again, work) = desk(&rig, channel(&rig));
        again.add_tools(tool(&note));
        beside(work, async {
            again.catch_up(0);
            let thread = read(&rig, &session, |t| over(t, 0)).await;
            let turn = &thread.turns()[0];
            assert_eq!(turn.state, TurnState::Done);
            assert_eq!(turn.tools.len(), 1);
            assert_eq!(turn.tools[0].outcome, Some(ToolOutcome::Ok));
        })
        .await;
        assert_eq!(*note.runs.borrow(), 2, "it ran again");
        assert_eq!(note.notes(), ["Eggs"], "and wrote one row");
    });
}

/// tools.desk-engine-back
#[test]
fn the_tools_are_offered_again_once_the_engine_is_back() {
    let rig = Rig::new();
    if !rig.in_memory() {
        crate::skip!("a real engine's connection is dropped by restarting it");
    }
    let note = AddNote::default();
    let (desk, work) = desk(&rig, channel(&rig));
    desk.add_tools(tool(&note));
    rig.run(beside(work, async {
        let session = rig.session().await;
        desk.open(&session);
        calls_note(&rig, "One", "Added one.");
        let sent = rig.sdk.send(&session, text("Note one"));
        within(30, sent).await.expect("send");
        read(&rig, &session, |t| over(t, 0)).await;
        eventually("the first is answered", || desk.running() == 0).await;
        let before = offers(&rig);

        let engine = rig.memory().expect("in memory").engine();
        engine.go_offline();
        tokio::time::sleep(Duration::from_millis(300)).await;
        engine.go_online();
        eventually("offered again", || offers(&rig) > before).await;

        calls_note(&rig, "Two", "Added two.");
        let sent = rig.sdk.send(&session, text("Note two"));
        within(30, sent).await.expect("send");
        let thread = read(&rig, &session, |t| over(t, 1)).await;
        assert_eq!(thread.turns()[1].reply(), "Added two.");
        assert_eq!(*note.runs.borrow(), 2, "the first did not run again");
    }));
}

/// tools.desk-deny-safe
#[test]
fn a_tool_that_acts_waits_for_the_person_and_a_denied_one_never_runs() {
    let rig = Rig::new();
    if !rig.in_memory() {
        crate::skip!("the model is scripted");
    }
    let note = AddNote {
        effects: vec![Effect::ActsOutward],
        ..AddNote::default()
    };
    let (desk, work) = desk(&rig, channel(&rig));
    desk.add_tools(tool(&note));
    rig.run(beside(work, async {
        for (allow, runs) in [(false, 0), (true, 1)] {
            let session = rig.session().await;
            desk.open(&session);
            calls_note(&rig, "Post it", "Done.");
            let sent = rig.sdk.send(&session, text("Post a note"));
            within(30, sent).await.expect("send");
            let (mut thread, mut updates) = rig.follow(&session, 0).await;
            rig.until(&mut thread, &mut updates, |t| {
                t.turns()
                    .last()
                    .is_some_and(|turn| turn.pending_approval().is_some())
            })
            .await;
            rig.settle(100, &mut thread, &mut updates).await;
            assert_eq!(*note.runs.borrow(), 0, "nothing runs before the answer");
            let approval = thread.turns()[0].pending_approval().expect("waits").clone();
            let decision = match allow {
                true => conversation_model::schema::Decision::Allow,
                false => conversation_model::schema::Decision::Deny,
            };
            let decided = rig.sdk.decide(&session, &approval.id, decision);
            within(30, decided).await.expect("decide");
            rig.until(&mut thread, &mut updates, |t| over(t, 0)).await;
            assert_eq!(*note.runs.borrow(), runs);
        }
    }));
}

/// tools.desk-refused
#[test]
fn a_failed_tool_gives_its_reason_and_a_refused_offer_is_told() {
    let rig = Rig::new();
    if !rig.in_memory() {
        crate::skip!("the model is scripted");
    }
    let note = AddNote::default();
    let (desk, work) = desk(&rig, channel(&rig));
    desk.add_tools(tool(&note));
    let mut events = desk.events();
    rig.run(beside(work, async {
        let session = rig.session().await;
        desk.open(&session);
        rig.script(|memory| {
            memory.model.calls(&[("add_note", r#"{"note":7}"#)]);
            memory.model.text("It failed.");
        });
        let sent = rig.sdk.send(&session, text("Note seven"));
        within(30, sent).await.expect("send");
        let thread = read(&rig, &session, |t| over(t, 0)).await;
        assert_eq!(thread.turns()[0].tools[0].outcome, Some(ToolOutcome::Error));

        desk.open(&SessionId::new("ses_none"));
        within(30, async {
            use futures::StreamExt as _;
            while !matches!(
                events.next().await,
                Some(ToolsEvent::Refused {
                    session: Some(_),
                    ..
                })
            ) {}
        })
        .await;
    }));
}

/// tools.desk-history
#[test]
fn a_session_opened_again_runs_nothing_already_answered() {
    const TURNS: usize = 45;
    let rig = Rig::new();
    if !rig.in_memory() {
        crate::skip!("the model is scripted");
    }
    let note = AddNote {
        effects: vec![Effect::ActsOutward],
        ..AddNote::default()
    };
    rig.run(async {
        let session = rig.session().await;
        let (first, work) = desk(&rig, channel(&rig));
        first.add_tools(tool(&note));
        beside(work, async {
            first.open(&session);
            for index in 0..TURNS {
                calls_note(&rig, "Post it", "Done.");
                let sent = rig.sdk.send(&session, text("Post a note"));
                within(30, sent).await.expect("send");
                let waits = |t: &Thread| {
                    let turn = t.turns().get(index);
                    turn.is_some_and(|turn| turn.pending_approval().is_some())
                };
                let thread = read(&rig, &session, waits).await;
                let approval = thread.turns()[index].pending_approval().expect("waits");
                let allow = conversation_model::schema::Decision::Allow;
                let decided = rig.sdk.decide(&session, &approval.id, allow);
                within(30, decided).await.expect("decide");
                read(&rig, &session, |t| over(t, index)).await;
            }
        })
        .await;
        assert_eq!(*note.runs.borrow(), TURNS);
        let log = rig
            .memory()
            .expect("in memory")
            .engine()
            .agents()
            .log(&session.0.as_str().into());
        assert!(
            log.len() > 512,
            "more than is folded in together: {}",
            log.len()
        );

        // The app starts again, many times: the old calls and their
        // approvals are in the log, and so are their results.
        for start in 0..20 {
            let (again, work) = desk(&rig, channel(&rig));
            again.add_tools(tool(&note));
            beside(work, async {
                match start % 2 {
                    0 => again.open(&session),
                    _ => again.catch_up(0),
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            })
            .await;
        }
        assert_eq!(*note.runs.borrow(), TURNS, "an answered call ran again");

        // The desk still runs what comes next.
        let (again, work) = desk(&rig, channel(&rig));
        let plain = AddNote::default();
        again.add_tools(tool(&plain));
        beside(work, async {
            again.open(&session);
            calls_note(&rig, "New", "Added.");
            let sent = rig.sdk.send(&session, text("Note this"));
            within(30, sent).await.expect("send");
            read(&rig, &session, |t| over(t, TURNS)).await;
        })
        .await;
        assert_eq!(plain.notes(), ["New"]);
    });
}

/// tools.desk-after-outage
#[test]
fn a_session_opened_after_an_outage_has_its_tools_before_the_next_message() {
    let rig = Rig::new();
    if !rig.in_memory() {
        crate::skip!("a real engine's connection is dropped by restarting it");
    }
    let (desk, work) = desk(&rig, channel(&rig));
    desk.set_asks(asks());
    rig.run(beside(work, async {
        let session = rig.session().await;
        let engine = rig.memory().expect("in memory").engine();
        engine.go_offline();
        tokio::time::sleep(Duration::from_millis(50)).await;
        // Refused, and now waiting to try again, longer each time.
        desk.open(&session);
        tokio::time::sleep(Duration::from_millis(900)).await;
        engine.go_online();
        within(30, async {
            while rig.sdk.list(Default::default()).await.is_err() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await;
        rig.script(|memory| memory.model.text("Hello."));
        let sent = desk.first(&session, rig.sdk.send(&session, text("Hi")));
        within(30, sent).await.expect("send");
        let order: Vec<String> = engine.calls().into_iter().map(|c| c.method).collect();
        let at = |method: &str| order.iter().rposition(|m| m == method);
        let offered = at("tools.register_client").expect("offered");
        assert!(offered < at("sessions.send").expect("sent"), "{order:?}");
    }));
}

/// tools.desk-first
#[test]
fn a_message_waits_for_the_newest_tools() {
    let rig = Rig::new();
    if !rig.in_memory() {
        crate::skip!("reads the engine's record of its calls");
    }
    let (desk, work) = desk(&rig, channel(&rig));
    rig.run(beside(work, async {
        let session = rig.session().await;
        // The asks' offer is still on its way when the tools join it.
        desk.set_asks(asks());
        desk.open(&session);
        desk.add_tools(tool(&AddNote::default()));
        calls_note(&rig, "First", "Added.");
        let sent = desk.first(&session, rig.sdk.send(&session, text("Note this")));
        within(30, sent).await.expect("send");
        let thread = read(&rig, &session, |t| over(t, 0)).await;
        assert_eq!(thread.turns()[0].tools[0].tool, "add_note");
        let engine = rig.memory().expect("in memory").engine();
        let order: Vec<String> = engine.calls().into_iter().map(|c| c.method).collect();
        let at = |method: &str| order.iter().rposition(|m| m == method);
        let offered = at("tools.register_client").expect("offered");
        assert!(offered < at("sessions.send").expect("sent"), "{order:?}");
    }));
}
