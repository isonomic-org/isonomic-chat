// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a story's steps do. A step is a list led by its name; one that is
//! not here is a check (`checks.rs`).

use super::checks::check;
use super::log::{Log, recording};
use super::stage::{Stage, json, reply, value};
use conversation_host::{ActionTarget, UserActionToken};
use conversation_model::schema::{Decision, Event, Remember};
use conversation_model::{Reply, Zone, Zones};
use conversation_ui::{AskRegistry, GateRegistry, ReasoningDisplay, ToolRegistry, WidgetRegistry};
use futures::FutureExt as _;
use serde_json::Value as Json;
use std::rc::Rc;
use ui::TestAppContext;
use ui::test::TestWindowExt as _;

pub fn run(stage: &mut Stage, cx: &mut TestAppContext, step: &Json) -> Result<(), String> {
    let name = step[0].as_str().ok_or("a step is led by its name")?;
    let word = |n: usize| step[n].as_str().unwrap_or_default();
    let number = |n: usize| step[n].as_u64().unwrap_or_default() as usize;
    match name {
        // Before the conversation, or between turns.
        "tokens" => {
            let mint = |_: &_, _: &ActionTarget| {
                std::future::ready(Ok(UserActionToken::new("token"))).boxed_local()
            };
            stage.scripted.with_user_actions(Rc::new(mint));
        }
        "actions" => stage.scripted.take_actions(step[1] != Json::Bool(false)),
        "components" => stage.scripted.take_components(true),
        "finds" => stage.scripted.find_widgets(true),
        "without" => stage.update(cx, |view, cx| match word(1) {
            "widgets" => view.set_widgets(WidgetRegistry::empty(), cx),
            "asks" => view.set_ask_registry(AskRegistry::empty(), cx),
            "ask_tools" => view.set_ask_tools(Vec::new(), cx),
            "gates" => view.set_gates(GateRegistry::empty(), cx),
            _ => view.set_tool_rows(ToolRegistry::empty(), cx),
        }),
        "zones" => {
            let zones = zones(&step[1])?;
            stage.update(cx, |view, cx| view.set_zones(zones, cx));
            stage.settle(cx);
        }
        "read_only" => {
            let on = step[1] != Json::Bool(false);
            stage.update(cx, |view, cx| view.set_read_only(on, cx));
            stage.settle(cx);
        }
        "reasoning" => {
            let display = ReasoningDisplay::from_id(word(1));
            stage.update(cx, |view, cx| view.set_reasoning(display, cx));
            stage.settle(cx);
        }
        // What happens.
        "log" => stage.open_log(cx, &Log::read(&step[1])?),
        // A session recorded from a real model (`stories/recordings`).
        "recorded" => stage.open_log(cx, &recording(word(1))?),
        // The same steps, then again once the conversation was reopened.
        "and_reopened" => {
            let steps = step[1].as_array().ok_or("a list of steps")?;
            for (part, reopened) in [("", false), ("reopened, ", true)] {
                if reopened {
                    stage.reopen(cx, 900.);
                }
                for step in steps {
                    run(stage, cx, step).map_err(|why| format!("{part}{step}: {why}"))?;
                }
            }
        }
        "reply" => {
            stage.scripted.script(reply(&step[1], &step[2], &step[3])?);
        }
        "send" => {
            stage.update(cx, |view, cx| view.send(word(1).into(), cx));
            stage.settle(cx);
        }
        "send_only" => {
            stage.update(cx, |view, cx| view.send(word(1).into(), cx));
            cx.run_until_parked();
        }
        "write" => {
            stage.scripted.pump(number(1));
            cx.run_until_parked();
        }
        "settle" => stage.settle(cx),
        "stop" => {
            stage.update(cx, |view, cx| view.stop(cx));
            stage.settle(cx);
        }
        "resume" => {
            stage.update(cx, |view, cx| view.resume(cx));
            stage.settle(cx);
        }
        "retry" => {
            stage.update(cx, |view, cx| view.retry(cx));
            stage.settle(cx);
        }
        "again" => {
            stage.update(cx, |view, cx| view.regenerate(number(1), cx));
            stage.settle(cx);
        }
        "reopen" => stage.reopen(cx, step[1].as_f64().unwrap_or(900.) as f32),
        "compact" => {
            let session = stage.scripted.sessions().pop().ok_or("no session")?;
            stage.scripted.compact(&session, word(1));
            stage.settle(cx);
        }
        "click" | "corner" => {
            stage.click(cx, word(1), name == "corner")?;
            stage.settle(cx);
        }
        // Two clicks before anything the first sent can land.
        "twice" => {
            let id = stage.id(cx, word(1))?;
            stage.frame(cx, |window, cx| {
                window.click(id.clone(), cx);
                window.click(id, cx);
            });
            stage.settle(cx);
        }
        "press" => {
            stage.frame(cx, |window, cx| window.press(word(1), cx));
            stage.settle(cx);
        }
        "type" => {
            stage.frame(cx, |window, cx| window.input(word(1), cx));
            stage.settle(cx);
        }
        "answer" => {
            let reply = match word(1) {
                "skip" => Reply::Skipped,
                "pick" => Reply::Answered {
                    selected: vec![word(2).into()],
                    text: None,
                },
                "say" => Reply::Answered {
                    selected: Vec::new(),
                    text: Some(word(2).into()),
                },
                _ => Reply::Given(value(&step[2])),
            };
            stage.update(cx, |view, cx| view.answer(reply, cx));
            stage.settle(cx);
        }
        "decide" => {
            let turn = stage.turn(cx)?;
            let gate = turn.pending_approval().ok_or("no approval waits")?;
            let gate = gate.id.clone();
            let decision = match word(1) {
                "allow" => Decision::Allow,
                _ => Decision::Deny,
            };
            let remember = match word(2) {
                "session" => Some(Remember::Session),
                "always" => Some(Remember::Always),
                _ => None,
            };
            stage.update(cx, |view, cx| {
                view.decide_remembering(gate, decision, remember, cx)
            });
            stage.settle(cx);
        }
        "sort" => {
            let call = nth(&stage.turn(cx)?.tools, number(1))?.call.clone();
            stage.update(cx, |view, cx| view.sort_widget(call, number(2), cx));
            stage.settle(cx);
        }
        "detail" => {
            let call = nth(&stage.turn(cx)?.tools, number(1))?.call.clone();
            stage.update(cx, |view, cx| view.toggle_detail(call, cx));
            stage.settle(cx);
        }
        // A button named by its label.
        "push" => {
            stage.push(cx, word(1), 1)?;
            stage.settle(cx);
        }
        "push_twice" => {
            stage.push(cx, word(1), 2)?;
            stage.settle(cx);
        }
        "press_only" => stage.frame(cx, |window, cx| window.press(word(1), cx)),
        "focus_composer" => {
            let view = stage.view.clone();
            stage.frame(cx, |window, cx| {
                view.update(cx, |view, cx| view.focus_composer(window, cx))
            });
        }
        "frame" => stage.frame(cx, |_, _| ()),
        "row" => {
            stage.update(cx, |view, cx| view.scroll_to_row(number(1), cx));
            stage.settle(cx);
        }
        "version" => {
            stage.update(cx, |view, cx| view.show_version(number(1), number(2), cx));
            stage.settle(cx);
        }
        "refuse_resume" => {
            let error = conversation_host::HostError::new("busy", word(1));
            stage.scripted.refuse_resume(error);
        }
        // The host can never send the last event of this kind again.
        "lose" => {
            let session = stage.scripted.sessions().pop().ok_or("no session")?;
            let kind = |event: &Event| json(event)["type"].clone();
            let lost = stage.scripted.events(&session).into_iter().rev();
            let lost = lost.map(|e| (e.seq, kind(&e.event)));
            let (seq, _) = lost
                .into_iter()
                .find(|(_, kind)| *kind == step[1])
                .ok_or("none")?;
            stage.scripted.pass_over(&session, seq);
        }
        "at" => stage.turn = step[1].as_u64().map(|n| n as usize),
        _ => return check(stage, cx, step),
    }
    Ok(())
}

pub fn nth<T>(all: &[T], n: usize) -> Result<&T, String> {
    all.get(n).ok_or_else(|| format!("there is no number {n}"))
}

fn zones(names: &Json) -> Result<Zones, String> {
    let names = names.as_array().ok_or("zones are a list")?;
    names.iter().try_fold(Zones::NONE, |zones, name| {
        Zone::ALL
            .into_iter()
            .find(|zone| *name == format!("{zone:?}"))
            .map(|zone| zones.with(zone))
            .ok_or_else(|| format!("no zone {name}"))
    })
}
