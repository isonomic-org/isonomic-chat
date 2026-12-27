// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Registries and zones against the scripted host: the amount card, an
//! answered ask frozen for good, what a new session is told of the
//! components, a detail the person opens beside or in the turn, and a gate
//! drawn whatever bindings the app gives.

extern crate ui as gpui;

use conversation_host::{ConversationHost, ScriptedHost, ScriptedReply, ScriptedTool};
use conversation_model::schema::Value;
use conversation_model::{InstanceState, Reply, Turn, Zone, Zones};
use conversation_ui::{
    ConversationCopy, ConversationEvent, ConversationView, GateRegistry, ToolSurface,
    approval_card_id, ask_tool_specs, detail_button_id, surface_id,
};
use std::cell::RefCell;
use std::rc::Rc;
use ui::test::TestWindowExt as _;
use ui::{
    AppContext as _, Bounds, ElementId, Entity, TestAppContext, WindowBounds, WindowHandle,
    WindowOptions, base::Root, px, size,
};

struct Harness {
    window: WindowHandle<Root>,
    view: Entity<ConversationView>,
    host: ScriptedHost,
    events: Rc<RefCell<Vec<ConversationEvent>>>,
}

fn open(cx: &mut TestAppContext, host: ScriptedHost) -> Harness {
    cx.update(ui::init);
    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = events.clone();
    let (window, view) = cx.update(|cx| {
        let shared: Rc<dyn ConversationHost> = Rc::new(host.clone());
        let (window, view) = ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Default::default(),
                    size: size(px(900.), px(1400.)),
                })),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| {
                    ConversationView::new(shared, "test", ConversationCopy::default(), window, cx)
                })
            },
        )
        .expect("open the test window");
        cx.subscribe(&view, move |_, event: &ConversationEvent, _| {
            seen.borrow_mut().push(event.clone())
        })
        .detach();
        (window.downcast::<Root>().expect("a root view"), view)
    });
    Harness {
        window,
        view,
        host,
        events,
    }
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).expect("json")
}

const AMOUNT: &str = r#"{"label":"Your budget","min":100,"max":900,"step":50,"decimals":0,"unit":"$","unit_position":"before"}"#;

impl Harness {
    fn settle(&self, cx: &mut TestAppContext) {
        cx.run_until_parked();
        self.host.finish();
        cx.run_until_parked();
        cx.update_window(self.window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .expect("the window is open");
        cx.run_until_parked();
    }

    fn send(&self, cx: &mut TestAppContext, prompt: &str) {
        cx.update(|cx| {
            self.view
                .update(cx, |view, cx| view.send(prompt.into(), cx))
        });
        self.settle(cx);
    }

    fn shows(&self, cx: &mut TestAppContext, id: ElementId) -> bool {
        self.settle(cx);
        cx.update_window(self.window.into(), |_, window, _| {
            window.try_find(id).is_some()
        })
        .expect("the window is open")
    }

    fn click(&self, cx: &mut TestAppContext, id: ElementId) {
        self.settle(cx);
        cx.update_window(self.window.into(), |_, window, cx| window.click(id, cx))
            .expect("the window is open");
        self.settle(cx);
    }

    fn turns(&self, cx: &mut TestAppContext) -> Vec<Turn> {
        cx.update(|cx| self.view.read(cx).thread().turns().to_vec())
    }

    fn returned(&self) -> Vec<Value> {
        self.host
            .answers()
            .into_iter()
            .filter_map(|(_, _, reply)| match reply {
                Reply::Given(answer) => Some(answer),
                _ => None,
            })
            .collect()
    }
}

fn part(ask: &str, part: &str) -> ElementId {
    ElementId::Name(format!("ask-{part}-{ask}").into())
}

#[ui::test]
fn an_amount_goes_back_only_when_sent_and_then_is_frozen(cx: &mut TestAppContext) {
    let h = open(cx, ScriptedHost::new());
    h.host.script(
        ScriptedReply::text("Noted.").with_tool(ScriptedTool::ask_tool("ask_amount", json(AMOUNT))),
    );
    h.send(cx, "Plan my trip");
    let ask = cx
        .update(|cx| h.view.read(cx).open_ask())
        .expect("the amount waits");
    assert_eq!(ask.prompt, "Your budget");
    assert_eq!(ask.instance(true), InstanceState::Open);
    // The amount card, not the plain question card.
    assert!(h.shows(cx, part(ask.id.as_str(), "send")));
    assert!(h.returned().is_empty(), "nothing sent for the person");

    h.click(cx, part(ask.id.as_str(), "send"));
    assert_eq!(
        h.returned(),
        [json(r#"{"answered":true,"values":{"value":100.0}}"#)]
    );
    let turn = h.turns(cx).pop().expect("a turn");
    let frozen = turn.asks[0].instance(turn.state.is_open());
    assert_eq!(frozen, InstanceState::Answered);
    assert!(frozen.is_frozen());
    // Frozen: the card is gone, and answering again sends nothing.
    assert!(!h.shows(cx, part(ask.id.as_str(), "send")));
    cx.update(|cx| {
        h.view
            .update(cx, |view, cx| view.answer(Reply::Skipped, cx))
    });
    h.settle(cx);
    assert_eq!(h.host.answers().len(), 1);
}

#[ui::test]
fn an_amount_can_be_skipped(cx: &mut TestAppContext) {
    let h = open(cx, ScriptedHost::new());
    h.host.script(
        ScriptedReply::text("Fine.").with_tool(ScriptedTool::ask_tool("ask_amount", json(AMOUNT))),
    );
    h.send(cx, "Plan my trip");
    let ask = cx.update(|cx| h.view.read(cx).open_ask()).expect("open");
    h.click(cx, part(ask.id.as_str(), "skip"));
    assert_eq!(
        h.returned(),
        [json(r#"{"answered":false,"reason":"skipped"}"#)]
    );
    let turn = h.turns(cx).pop().expect("a turn");
    assert_eq!(turn.asks[0].instance(false), InstanceState::Skipped);
}

#[test]
fn the_amount_input_and_answers_follow_the_engines_spec() {
    use conversation_model::schema::ask::{validate, validate_answer};
    assert_eq!(validate("ask_amount", &json(AMOUNT)), Ok(()));
    for answer in [
        r#"{"answered":true,"values":{"value":100.0}}"#,
        r#"{"answered":false,"reason":"skipped"}"#,
    ] {
        assert_eq!(validate_answer("ask_amount", &json(answer)), Ok(()));
    }
}

#[ui::test]
fn a_new_session_is_told_the_components_only_by_a_host_that_takes_them(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    host.take_components(true);
    let h = open(cx, host);
    cx.update(|cx| {
        h.view
            .update(cx, |view, cx| view.set_ask_tools(ask_tool_specs(), cx))
    });
    h.host.script(ScriptedReply::text("Hello."));
    h.send(cx, "Hi");
    let created = h.host.created();
    let text = created[0].components.as_deref().expect("components sent");
    for name in ["show_table", "ask_user", "ask_form", "ask_amount"] {
        assert!(text.contains(&format!("- {name}:")), "{name} missing");
    }
    assert!(!text.contains("read_file"), "tool rows are not sent");

    // A host whose wire has no room for it is sent none.
    let h = open(cx, ScriptedHost::new());
    h.host.script(ScriptedReply::text("Hello."));
    h.send(cx, "Hi");
    assert_eq!(h.host.created()[0].components, None);
}

fn read_file() -> ScriptedTool {
    ScriptedTool::new(
        "read_file",
        json(r#"{"path":"notes/plan.md"}"#),
        "# Plan\nBook the room.",
    )
}

#[ui::test]
fn a_detail_opens_beside_only_when_the_person_opens_it(cx: &mut TestAppContext) {
    let h = open(cx, ScriptedHost::new());
    let wide = Zones::CONVERSATION.with(Zone::Panel);
    cx.update(|cx| h.view.update(cx, |view, cx| view.set_zones(wide, cx)));
    h.host
        .script(ScriptedReply::text("It says to book the room.").with_tool(read_file()));
    h.send(cx, "What does the plan say?");
    let call = h.turns(cx)[0].tools[0].call.clone();
    // Nothing opens by itself.
    assert!(cx.update(|cx| h.view.read(cx).detail(cx)).is_none());
    assert!(!h.shows(cx, surface_id(&call, ToolSurface::Detail)));

    h.click(cx, detail_button_id(&call));
    let zone = cx.update(|cx| h.view.read(cx).detail(cx).map(|(zone, _)| zone));
    assert_eq!(zone, Some(Zone::Panel));
    assert!(
        h.events
            .borrow()
            .contains(&ConversationEvent::DetailChanged)
    );

    // A narrow layout: the same detail goes in a sheet.
    let narrow = Zones::CONVERSATION.with(Zone::Sheet);
    cx.update(|cx| h.view.update(cx, |view, cx| view.set_zones(narrow, cx)));
    let zone = cx.update(|cx| h.view.read(cx).detail(cx).map(|(zone, _)| zone));
    assert_eq!(zone, Some(Zone::Sheet));

    // An open detail is closed by the kit's own close, not by the row.
    assert!(!h.shows(cx, detail_button_id(&call)));
    cx.update(|cx| h.view.update(cx, |view, cx| view.close_detail(cx)));
    assert!(cx.update(|cx| h.view.read(cx).detail(cx)).is_none());
    assert!(h.shows(cx, detail_button_id(&call)));
}

#[ui::test]
fn with_no_room_beside_a_detail_shows_in_the_turn(cx: &mut TestAppContext) {
    let h = open(cx, ScriptedHost::new());
    h.host
        .script(ScriptedReply::text("It says to book the room.").with_tool(read_file()));
    h.send(cx, "What does the plan say?");
    let call = h.turns(cx)[0].tools[0].call.clone();
    assert!(h.shows(cx, surface_id(&call, ToolSurface::Detail)));
    assert!(!h.shows(cx, detail_button_id(&call)));
    assert!(cx.update(|cx| h.view.read(cx).detail(cx)).is_none());
}

#[ui::test]
fn a_gate_is_drawn_whatever_bindings_the_app_gives(cx: &mut TestAppContext) {
    let h = open(cx, ScriptedHost::new());
    cx.update(|cx| {
        h.view
            .update(cx, |view, cx| view.set_gates(GateRegistry::empty(), cx))
    });
    let act = ScriptedTool::new(
        "connection_call",
        json(r#"{"connection":"Tasks","operation":"create_task","input":{"title":"Room"}}"#),
        "Created.",
    )
    .asking("connection_call create_task");
    h.host.script(ScriptedReply::text("Done.").with_tool(act));
    h.send(cx, "Add a task");
    let turn = h.turns(cx).pop().expect("a turn");
    let approval = turn.pending_approval().expect("it waits").clone();
    assert_eq!(approval.instance(true), InstanceState::Open);
    let allow = ElementId::NamedChild(approval_card_id(&approval.id).into(), "approve".into());
    assert!(h.shows(cx, allow));
}
