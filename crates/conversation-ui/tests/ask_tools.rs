// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The app's ask tools against the scripted host: the card for each, the
//! answer as the call's result in the shared envelope, a new message while
//! one waits, and an input the kit cannot read.

extern crate ui as gpui;

use conversation_host::{ConversationHost, HostError, ScriptedHost, ScriptedReply, ScriptedTool};
use conversation_model::schema::Value;
use conversation_model::{AskState, Reply, Turn, TurnState};
use conversation_ui::{ConversationCopy, ConversationView};
use std::rc::Rc;
use ui::test::{TestQueryExt as _, TestWindowExt as _};
use ui::{
    AppContext as _, Bounds, ElementId, Entity, TestAppContext, WindowBounds, WindowHandle,
    WindowOptions, base::Root, px, size,
};

struct Harness {
    window: WindowHandle<Root>,
    view: Entity<ConversationView>,
    host: ScriptedHost,
}

fn open(cx: &mut TestAppContext) -> Harness {
    cx.update(ui::init);
    let host = ScriptedHost::new();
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
        (window.downcast::<Root>().expect("a root view"), view)
    });
    Harness { window, view, host }
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).expect("json")
}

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

    /// Press the button with this label.
    fn press(&self, cx: &mut TestAppContext, label: &str) {
        self.settle(cx);
        cx.update_window(self.window.into(), |_, window, cx| {
            let button = window.find_by_label(label);
            let id = button.path().last().expect("an id").clone();
            window.click(id, cx);
        })
        .expect("the window is open");
        self.settle(cx);
    }

    /// Why the last answer was refused, as the card says it.
    fn says(&self, cx: &mut TestAppContext, reason: Option<&str>) {
        let said = cx.update(|cx| self.view.read(cx).answer_refused().cloned());
        assert_eq!(said.as_deref(), reason);
    }

    fn answer(&self, cx: &mut TestAppContext, reply: Reply) {
        cx.update(|cx| self.view.update(cx, |view, cx| view.answer(reply, cx)));
        self.settle(cx);
    }

    fn turns(&self, cx: &mut TestAppContext) -> Vec<Turn> {
        cx.update(|cx| self.view.read(cx).thread().turns().to_vec())
    }

    fn card_shows(&self, cx: &mut TestAppContext) -> bool {
        self.settle(cx);
        cx.update_window(self.window.into(), |_, window, _| {
            window
                .try_find(ElementId::Name("ask-card".into()))
                .is_some()
        })
        .expect("the window is open")
    }

    /// The answers the app returned, as JSON.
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

const FORM: &str = r#"{"title":"Your trip","fields":[
  {"name":"city","label":"City","kind":"text","required":true},
  {"name":"nights","label":"Nights","kind":"number"},
  {"name":"pets","label":"Bringing pets","kind":"checkbox"}]}"#;

#[ui::test]
fn a_form_waits_and_its_values_go_back_in_the_envelope(cx: &mut TestAppContext) {
    let h = open(cx);
    h.host.script(
        ScriptedReply::text("Booked Lisbon.")
            .with_tool(ScriptedTool::ask_tool("ask_form", json(FORM))),
    );
    h.send(cx, "Book me a trip");
    let ask = cx
        .update(|cx| h.view.read(cx).open_ask())
        .expect("the form waits");
    assert_eq!(ask.tool.as_deref(), Some("ask_form"));
    assert_eq!(ask.prompt, "Your trip");
    assert!(h.card_shows(cx));
    assert!(h.returned().is_empty(), "nothing sent for the person");

    h.answer(
        cx,
        Reply::Given(json(r#"{"city":"Lisbon","nights":"3","pets":false}"#)),
    );
    assert_eq!(
        h.returned(),
        [json(
            r#"{"answered":true,"values":{"city":"Lisbon","nights":"3","pets":false}}"#
        )]
    );
    let turn = h.turns(cx).pop().expect("a turn");
    assert_eq!(turn.state, TurnState::Done);
    assert!(matches!(turn.asks[0].state, AskState::Given(_)));
    assert!(!h.card_shows(cx));
}

/// One input of each ask tool drawn from picks.
const PICKS: [(&str, &str); 3] = [
    (
        "ask_decisions",
        r#"{"decisions":[{"id":"d1","title":"Copy the notes?","primary":"Copy","secondary":"Leave them"}]}"#,
    ),
    (
        "ask_time_slot",
        r#"{"label":"Friday","first_hour":9,"last_hour":17,"step_minutes":30,"length_minutes":60,"booked_minutes":[600]}"#,
    ),
    (
        "ask_period",
        r#"{"label":"Your holiday","today":"2026-11-29"}"#,
    ),
];

#[ui::test]
fn each_ask_tool_shows_its_card(cx: &mut TestAppContext) {
    for (tool, input) in PICKS {
        let h = open(cx);
        h.host.script(
            ScriptedReply::text("Done.").with_tool(ScriptedTool::ask_tool(tool, json(input))),
        );
        h.send(cx, "Ask me");
        assert!(h.card_shows(cx), "{tool}: no card");
        h.answer(cx, Reply::Skipped);
        assert_eq!(
            h.returned(),
            [json(r#"{"answered":false,"reason":"skipped"}"#)],
            "{tool}"
        );
        assert_eq!(h.turns(cx)[0].asks[0].state, AskState::Unanswered);
    }
}

/// CH12.11: the hours asked for are the times offered, and the one picked
/// is the one sent, in minutes after midnight.
#[ui::test]
fn a_time_slot_offers_the_hours_asked_for(cx: &mut TestAppContext) {
    let h = open(cx);
    let input = r#"{"label":"Friday","first_hour":9,"last_hour":12,"step_minutes":60,"length_minutes":60,"booked_minutes":[600]}"#;
    h.host.script(
        ScriptedReply::text("Done.")
            .with_tool(ScriptedTool::ask_tool("ask_time_slot", json(input))),
    );
    h.send(cx, "Ask me");
    h.press(cx, "Friday: none picked");
    h.press(cx, "9:00 \u{2013} 10:00 am");
    cx.update_window(h.window.into(), |_, window, cx| {
        window.click(ElementId::Name("ask-send-call_0001".into()), cx);
    })
    .expect("the window is open");
    h.settle(cx);
    let sent = json(r#"{"answered":true,"values":{"start_minutes":540}}"#);
    assert_eq!(h.returned(), [sent]);
}

/// Decisions whose answer is refused: those made before stay made, and the
/// last one is there to be made again.
#[ui::test]
fn a_refused_answer_keeps_the_decisions_made(cx: &mut TestAppContext) {
    let h = open(cx);
    let two = r#"{"decisions":[
      {"id":"d1","title":"Copy the notes?","primary":"Copy","secondary":"Leave them"},
      {"id":"d2","title":"Tell the team?","primary":"Tell them","secondary":"Not yet"}]}"#;
    h.host.script(
        ScriptedReply::text("Done.").with_tool(ScriptedTool::ask_tool("ask_decisions", json(two))),
    );
    h.send(cx, "Ask me");
    h.host
        .refuse_next_answer(HostError::new("unavailable", "The engine is stopping."));
    // The kit names each button with its decision.
    h.press(cx, "Copy: Copy the notes?");
    h.press(cx, "Not yet: Tell the team?");
    assert!(h.returned().is_empty(), "refused");
    h.says(cx, Some("Your answer wasn't sent. The engine is stopping."));
    h.press(cx, "Not yet: Tell the team?");
    assert_eq!(
        h.returned(),
        [json(
            r#"{"answered":true,"values":{"d1":"primary","d2":"secondary"}}"#
        )]
    );
    h.says(cx, None);
}

/// A form that was skipped cannot be opened again: a new one is shown.
#[ui::test]
fn a_refused_skip_shows_the_form_again(cx: &mut TestAppContext) {
    let h = open(cx);
    h.host.script(
        ScriptedReply::text("Done.").with_tool(ScriptedTool::ask_tool("ask_form", json(FORM))),
    );
    h.send(cx, "Book me a trip");
    h.host
        .refuse_next_answer(HostError::new("unavailable", "The engine is stopping."));
    h.press(cx, "Skip");
    assert!(h.returned().is_empty(), "refused");
    h.press(cx, "Skip");
    assert_eq!(
        h.returned(),
        [json(r#"{"answered":false,"reason":"skipped"}"#)]
    );
}

/// Escape in the amount's field skips it, and freezes it: after a refusal
/// it takes an amount again.
#[ui::test]
fn an_amount_refused_as_skipped_can_still_be_changed(cx: &mut TestAppContext) {
    let h = open(cx);
    let amount = r#"{"label":"Budget","min":100,"max":900,"step":50,"decimals":0,"unit":"$","unit_position":"before"}"#;
    h.host.script(
        ScriptedReply::text("Done.").with_tool(ScriptedTool::ask_tool("ask_amount", json(amount))),
    );
    h.send(cx, "Plan my trip");
    h.host
        .refuse_next_answer(HostError::new("unavailable", "The engine is stopping."));
    cx.update_window(h.window.into(), |_, window, cx| {
        let elements = window.elements();
        let field = elements
            .iter()
            .filter(|e| e.path().contains(&ElementId::Name("ask-card".into())))
            .find_map(|e| {
                let input = |id: &&ElementId| matches!(id, ElementId::NamedInteger(name, _) if name == "input");
                e.path().iter().rev().find(input).cloned()
            });
        window.click(field.expect("the amount's field"), cx);
        window.press("escape", cx);
    })
    .expect("the window is open");
    h.settle(cx);
    h.says(cx, Some("Your answer wasn't sent. The engine is stopping."));
    h.press(cx, "Increase Budget");
    let ask = h.turns(cx)[0].asks[0].id.clone();
    cx.update_window(h.window.into(), |_, window, cx| {
        window.click(
            ElementId::Name(format!("ask-send-{}", ask.as_str()).into()),
            cx,
        );
    })
    .expect("the window is open");
    h.settle(cx);
    assert_eq!(
        h.returned(),
        [json(r#"{"answered":true,"values":{"value":150.0}}"#)]
    );
}

#[ui::test]
fn a_new_message_moves_on_from_an_ask_tool(cx: &mut TestAppContext) {
    let h = open(cx);
    h.host
        .script(
            ScriptedReply::text("No trip, then.")
                .with_tool(ScriptedTool::ask_tool("ask_form", json(FORM))),
        )
        .script(ScriptedReply::text("It is sunny."));
    h.send(cx, "Book me a trip");
    h.send(cx, "Actually, what's the weather?");
    h.settle(cx);
    assert_eq!(
        h.returned(),
        [json(r#"{"answered":false,"reason":"moved_on"}"#)]
    );
    let turns = h.turns(cx);
    assert_eq!(turns.len(), 2);
    assert_eq!(turns[1].reply(), "It is sunny.");
}

#[ui::test]
fn an_input_it_cannot_read_still_asks_in_words(cx: &mut TestAppContext) {
    let h = open(cx);
    // A field kind this build does not know: the plain card takes words.
    let odd =
        r#"{"title":"Pick a colour","fields":[{"name":"c","label":"Colour","kind":"colour"}]}"#;
    h.host.script(
        ScriptedReply::text("Blue it is.").with_tool(ScriptedTool::ask_tool("ask_form", json(odd))),
    );
    h.send(cx, "Ask me a colour");
    assert!(h.card_shows(cx));
    h.answer(cx, Reply::Given(json(r#"{"text":"blue"}"#)));
    assert_eq!(
        h.returned(),
        [json(r#"{"answered":true,"values":{"text":"blue"}}"#)]
    );
}

#[ui::test]
fn an_unreadable_answer_returns_an_error_without_values_or_a_token(cx: &mut TestAppContext) {
    use conversation_model::NoAnswer;
    use conversation_model::schema::{Block, Event, ToolOutcome};

    let h = open(cx);
    let (tool, input) = PICKS[1];
    h.host.script(
        ScriptedReply::text("Ask in words.").with_tool(ScriptedTool::ask_tool(tool, json(input))),
    );
    h.send(cx, "Ask me");
    let ask = cx
        .update(|cx| h.view.read(cx).open_ask())
        .expect("open slot");
    assert_eq!(ask.tool.as_deref(), Some("ask_time_slot"));
    // Both a typed value and plain text leave the answer ambiguous.
    h.answer(
        cx,
        Reply::Given(json(r#"{"start_minutes":570,"text":"tomorrow at nine"}"#)),
    );

    assert!(h.returned().is_empty());
    assert!(h.host.answer_tokens().is_empty());
    let events = h.host.events(&h.host.sessions()[0]);
    let mut results = events.iter().filter_map(|event| match &event.event {
        Event::ToolResult(result) if Some(&result.call) == ask.call.as_ref() => Some(result),
        _ => None,
    });
    let result = results.next().expect("the call received an error");
    assert!(results.next().is_none());
    assert_eq!(result.outcome, ToolOutcome::Error);
    let error = result.error.as_ref().expect("ask error");
    assert_eq!(error.code, "ask.unreadable");
    assert_eq!(
        result.content,
        [Block::text("The answer could not be read; ask in words.")]
    );
    let turns = h.turns(cx);
    let closed = &turns[0].asks[0];
    assert_eq!(closed.state, AskState::Unanswered);
    assert_eq!(closed.no_answer, Some(NoAnswer::Withdrawn));
}

/// The inputs these tests ask with, and the answers they send, are ones
/// the engine's own ask specs take.
#[test]
fn the_inputs_and_answers_here_follow_the_engines_ask_specs() {
    use conversation_model::schema::ask::{validate, validate_answer};
    let inputs = PICKS.iter().copied().chain([("ask_form", FORM)]);
    for (tool, input) in inputs {
        assert_eq!(validate(tool, &json(input)), Ok(()), "{tool}");
    }
    let answers = [
        (
            "ask_form",
            r#"{"answered":true,"values":{"city":"Lisbon","nights":"3","pets":false}}"#,
        ),
        ("ask_period", r#"{"answered":false,"reason":"skipped"}"#),
        ("ask_time_slot", r#"{"answered":false,"reason":"moved_on"}"#),
        (
            "ask_period",
            r#"{"answered":true,"values":{"start":"2026-12-19","end":"2026-12-19"}}"#,
        ),
        (
            "ask_time_slot",
            r#"{"answered":true,"values":{"start_minutes":600}}"#,
        ),
        (
            "ask_decisions",
            r#"{"answered":true,"values":{"d1":"primary"}}"#,
        ),
    ];
    for (tool, answer) in answers {
        assert_eq!(validate_answer(tool, &json(answer)), Ok(()), "{tool}");
    }
}

/// Keep the real form and its handler so that a late event from a
/// discarded card can be delivered after another card takes its place.
#[derive(Clone, Default)]
struct FormProbe(Rc<std::cell::RefCell<Vec<conversation_ui::AnswerHandler>>>);

impl conversation_ui::AskBinding for FormProbe {
    fn name(&self) -> &'static str {
        "ask_form"
    }

    fn reads(&self, _: &Value) -> bool {
        true
    }

    fn open(
        &self,
        ask: &conversation_model::Ask,
        context: &conversation_ui::AskContext,
        window: &mut ui::Window,
        cx: &mut ui::App,
    ) -> conversation_ui::AskCard {
        self.0.borrow_mut().push(context.on_answer.clone());
        conversation_ui::AskRegistry::standard()
            .binding(ask)
            .expect("the standard form binding")
            .open(ask, context, window, cx)
    }
}

impl FormProbe {
    fn install(&self, h: &Harness, cx: &mut TestAppContext) {
        let registry = conversation_ui::AskRegistry::standard().with(self.clone());
        cx.update(|cx| {
            h.view
                .update(cx, |view, cx| view.set_ask_registry(registry, cx))
        });
        h.settle(cx);
    }

    fn press(&self, h: &Harness, cx: &mut TestAppContext, index: usize, reply: Reply) {
        let answer = self.0.borrow()[index].clone();
        cx.update_window(h.window.into(), |_, window, cx| answer(reply, window, cx))
            .expect("the window is open");
        h.settle(cx);
    }
}

#[ui::test]
fn a_late_form_press_cannot_answer_the_next_question(cx: &mut TestAppContext) {
    let h = open(cx);
    let forms = FormProbe::default();
    forms.install(&h, cx);
    let ask = |city| {
        h.host.script(
            ScriptedReply::text(city).with_tool(ScriptedTool::ask_tool("ask_form", json(FORM))),
        );
    };
    ask("First trip.");
    h.send(cx, "First trip");
    assert!(h.card_shows(cx));
    let first = Reply::Given(json(r#"{"city":"Lisbon"}"#));
    forms.press(&h, cx, 0, first.clone());
    assert_eq!(h.returned().len(), 1);

    ask("Second trip.");
    h.send(cx, "Second trip");
    assert!(h.card_shows(cx));
    forms.press(&h, cx, 0, first);
    assert_eq!(
        h.host.answers().len(),
        1,
        "a duplicate cannot answer a new ask"
    );
    assert!(h.card_shows(cx));

    // Remount the same ask. Even a delayed Skip from the old card
    // must leave the new card open with no answer sent.
    forms.install(&h, cx);
    forms.press(&h, cx, 1, Reply::Skipped);
    assert_eq!(h.host.answers().len(), 1);
    assert!(h.card_shows(cx));
    forms.press(&h, cx, 2, Reply::Given(json(r#"{"city":"Porto"}"#)));
    assert_eq!(
        h.returned(),
        [
            json(r#"{"answered":true,"values":{"city":"Lisbon"}}"#),
            json(r#"{"answered":true,"values":{"city":"Porto"}}"#),
        ]
    );
    assert!(!h.card_shows(cx));
}
