// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a story's steps check. One that does not hold ends the story with
//! what was there instead.

use super::log::full;
use super::stage::{Stage, json, value};
use super::steps::nth;
use conversation_model::schema::{Basis, Decision, ask, display};
use conversation_model::{COMPONENTS_LIMIT, Offer, Reply, partial_input};
use conversation_ui::{AskRegistry, Shown, StatusButton, WidgetRegistry};
use serde_json::Value as Json;
use ui::TestAppContext;

/// Hold, or say what was there instead.
fn hold(ok: bool, or: impl FnOnce() -> String) -> Result<(), String> {
    ok.then_some(()).ok_or_else(or)
}

pub fn check(stage: &mut Stage, cx: &mut TestAppContext, step: &Json) -> Result<(), String> {
    let word = |n: usize| step[n].as_str().unwrap_or_default();
    let number = |n: usize| step[n].as_u64().unwrap_or_default() as usize;
    match word(0) {
        // What the engine's own checks say of an input, an answer or an
        // action.
        "takes" => valid(word(1), &step[2]),
        "refuses" => {
            let reason = valid(word(1), &step[2]).err().ok_or("it was taken")?;
            hold(
                reason.contains(word(3)) && reason.chars().count() < 400,
                || format!("refused with: {reason}"),
            )
        }
        // The same of a call in the log, as the model wrote it.
        "takes_call" => {
            let call = nth(&stage.turn(cx)?.tools, number(1))?.clone();
            valid(&call.tool, &json(&call.input))
        }
        "refuses_call" => {
            let call = nth(&stage.turn(cx)?.tools, number(1))?.clone();
            let reason = valid(&call.tool, &json(&call.input));
            let reason = reason.err().ok_or("it was taken")?;
            hold(reason.contains(word(2)), || {
                format!("refused with: {reason}")
            })
        }
        "answers_as" => ask::validate_answer(word(1), &value(&step[2])).map_err(|e| e.reason),
        "no_answer" => ask::validate_answer(word(1), &value(&step[2]))
            .err()
            .map(|_| ())
            .ok_or_else(|| "it was taken".into()),
        "refuses_action" => {
            let (values, input) = (value(&step[3]), value(&step[4]));
            let reason = display::validate_action(word(1), word(2), &values, &input)
                .err()
                .ok_or("it was taken")?
                .reason;
            hold(reason.contains(word(5)), || {
                format!("refused with: {reason}")
            })
        }
        "partial" => {
            let read = json(&partial_input(word(1)));
            hold(read == step[2], || format!("read as {read}"))
        }
        // Where things stand.
        "turn" => {
            let state = format!("{:?}", stage.turn(cx)?.state);
            hold(state.starts_with(word(1)), || {
                format!("the turn is {state}")
            })
        }
        "turns" => {
            let count = cx.update(|cx| stage.view.read(cx).thread().turns().len());
            hold(count == number(1), || format!("there are {count} turns"))
        }
        "calls" => {
            let count = stage.turn(cx)?.tools.len();
            hold(count == number(1), || format!("there are {count} calls"))
        }
        "is" => {
            let turn = stage.turn(cx)?;
            let open = turn.state.is_open();
            let state = match word(1) {
                "ask" => nth(&turn.asks, number(2))?.instance(open),
                "gate" => nth(&turn.approvals, number(2))?.instance(open),
                _ => nth(&turn.tools, number(2))?.instance(open),
            };
            let state = format!("{state:?}");
            hold(state == word(3), || format!("it is {state}"))
        }
        "outcome" => {
            let turn = stage.turn(cx)?;
            let outcome = json(&nth(&turn.tools, number(1))?.outcome);
            hold(outcome == step[2], || format!("it ended {outcome}"))
        }
        "draws" => {
            let turn = stage.turn(cx)?;
            let shown = match WidgetRegistry::standard().resolve(nth(&turn.tools, number(1))?) {
                Shown::Nothing => "nothing",
                Shown::Widget(_) => "widget",
                Shown::Fallback(_) => "fallback",
                Shown::Generic(_) => "generic",
            };
            hold(shown == word(2), || format!("it draws {shown}"))
        }
        "decided" => {
            let turn = stage.turn(cx)?;
            let decision = nth(&turn.approvals, number(1))?.decision.clone();
            let holds = match (&decision, word(2)) {
                (None, "") => true,
                (Some((Decision::Allow, _)), "allow") => true,
                (Some((Decision::Deny, basis)), "deny") => {
                    step[3].is_null() || json::<Basis>(basis) == step[3]
                }
                _ => false,
            };
            hold(holds, || format!("decided {decision:?}"))
        }
        "reply_is" => {
            let reply = stage.turn(cx)?.reply();
            hold(reply == word(1), || format!("the reply is {reply:?}"))
        }
        "incomplete" => hold(stage.turn(cx)?.incomplete, || "it is whole".into()),
        "sorted" => {
            let call = nth(&stage.turn(cx)?.tools, number(1))?.call.clone();
            let sort = json(&cx.update(|cx| stage.view.read(cx).widget_sort(&call)));
            hold(sort == step[2], || format!("sorted {sort}"))
        }
        "opened" => {
            let zone = cx.update(|cx| {
                let view = stage.view.read(cx);
                view.opened_detail().and(view.detail_zone())
            });
            let zone = zone.map_or("nowhere".into(), |zone| format!("{zone:?}"));
            hold(zone == word(1), || format!("open in {zone}"))
        }
        // What is drawn.
        "shows" | "hides" => {
            let drawn = match stage.id(cx, word(1)) {
                Ok(id) => stage.find(cx, id).is_some(),
                Err(why) if word(0) == "shows" => return Err(why),
                Err(_) => false,
            };
            let is = if drawn { "is" } else { "is not" };
            hold(drawn == (word(0) == "shows"), || {
                format!("{} {is} drawn", word(1))
            })
        }
        "says" | "never_says" => {
            let words = stage.words(cx, word(1))?;
            hold(words.contains(word(2)) == (word(0) == "says"), || {
                format!("{} says {words:?}", word(1))
            })
        }
        "above" => {
            let (first, second) = (stage.id(cx, word(1))?, stage.id(cx, word(2))?);
            let top = |cx: &mut _, id| stage.find(cx, id).map(|e| e.bounds().origin.y);
            let (first, second) = (top(cx, first), top(cx, second));
            hold(
                first.is_some() && second.is_some() && first < second,
                || format!("they are at {first:?} and {second:?}"),
            )
        }
        "within" => {
            let id = stage.id(cx, word(1))?;
            let bounds = stage.find(cx, id).ok_or("it is not drawn")?.bounds();
            let width = step[2].as_f64().unwrap_or(900.) as f32;
            hold(
                bounds.origin.x >= ui::px(0.) && bounds.right() <= ui::px(width),
                || format!("it is at {bounds:?}"),
            )
        }
        "focused" => {
            let id = stage.id(cx, word(1))?;
            let focused = stage.find(cx, id).and_then(|e| e.focused());
            hold(focused == Some(step[2] != Json::Bool(false)), || {
                format!("its focus is {focused:?}")
            })
        }
        "pointer" => {
            let shown = cx.update(|cx| {
                let view = stage.view.read(cx);
                view.status_button(StatusButton::Show).is_some()
            });
            hold(Json::Bool(shown) == step[1], || {
                format!("the pointer is there: {shown}")
            })
        }
        "status" => {
            let words = cx.update(|cx| stage.view.read(cx).status_message());
            let words = words.unwrap_or_default();
            hold(words.contains(word(1)), || format!("it says {words:?}"))
        }
        // What went to the host.
        "answered" => {
            let sent: Vec<_> = stage.scripted.answers().into_iter().map(|a| a.2).collect();
            let sent = Json::Array(sent.iter().map(reply_json).collect());
            hold(sent == full(&step[1]), || format!("sent {sent}"))
        }
        "acted" => {
            let acted = stage.scripted.actions().into_iter().map(|(action, _)| {
                serde_json::json!([action.component, action.action, json(&action.values)])
            });
            let acted: Json = acted.collect();
            hold(acted == step[1], || format!("acted {acted}"))
        }
        "carried_token" => {
            let carried = stage
                .scripted
                .answer_tokens()
                .last()
                .map(|(_, t)| t.is_some());
            hold(carried.map(Json::Bool) == Some(step[1].clone()), || {
                format!("a token: {carried:?}")
            })
        }
        "remembered" => {
            let kept = json(&stage.scripted.remembered());
            hold(kept == step[1], || format!("remembered {kept}"))
        }
        "told" | "not_told" => {
            let text = cx.update(|cx| stage.view.read(cx).components_text());
            let text = text.unwrap_or_default();
            hold(text.contains(word(1)) == (word(0) == "told"), || {
                format!("the model is told {text:?}")
            })
        }
        "asks" | "gates" => {
            let turn = stage.turn(cx)?;
            let count = match word(0) {
                "asks" => turn.asks.len(),
                _ => turn.approvals.len(),
            };
            hold(count == number(1), || format!("there are {count}"))
        }
        "no_gate" => hold(stage.turn(cx)?.pending_approval().is_none(), || {
            "one waits".into()
        }),
        "never_allowed" => {
            let turn = stage.turn(cx)?;
            let allowed =
                |a: &conversation_model::Approval| matches!(a.decision, Some((Decision::Allow, _)));
            let none = !turn.approvals.is_empty() && !turn.approvals.iter().any(allowed);
            hold(none, || format!("{:?}", turn.approvals))
        }
        // Whatever was sent gave no values for the person.
        "no_values" => {
            let sent = stage.scripted.answers().into_iter().map(|a| a.2);
            let gave = |reply: &Reply| match reply {
                Reply::Answered { .. } => true,
                Reply::Given(value) => json(value)["answered"] == Json::Bool(true),
                Reply::Skipped | Reply::MovedOn => false,
            };
            hold(!sent.clone().any(|r| gave(&r)), || {
                format!("sent {:?}", sent.collect::<Vec<_>>())
            })
        }
        "one_answer" => {
            let sent = stage.scripted.answers().len();
            hold(sent == 1, || format!("{sent} were sent"))
        }
        "taken" => {
            let call = nth(&stage.turn(cx)?.tools, number(1))?.call.clone();
            let action = cx.update(|cx| {
                let view = stage.view.read(cx);
                let thread = view.thread();
                thread.action_on(&call).map(|a| a.action.clone())
            });
            hold(action.as_deref() == Some(word(2)), || {
                format!("it took {action:?}")
            })
        }
        "prompt_is" => {
            let prompt = stage.turn(cx)?.prompt;
            hold(prompt == word(1), || format!("the prompt is {prompt:?}"))
        }
        "thinks" => {
            let reasoning = stage.turn(cx)?.reasoning;
            hold(reasoning.contains(word(1)), || format!("{reasoning:?}"))
        }
        "reply_starts" => {
            let reply = stage.turn(cx)?.reply();
            hold(reply.starts_with(word(1)), || {
                format!("the reply is {reply:?}")
            })
        }
        "turn_over" => {
            let state = stage.turn(cx)?.state;
            hold(!state.is_open(), || format!("the turn is {state:?}"))
        }
        // What a call gave back, whether or not its row is open.
        "output" => {
            let turn = stage.turn(cx)?;
            let output = &nth(&turn.tools, number(1))?.output;
            hold(output.contains(word(2)), || format!("it gave {output:?}"))
        }
        // The words an ask or a gate puts to the person, as they came.
        "prompted" => {
            let turn = stage.turn(cx)?;
            let prompt = &turn.asks.last().ok_or("nothing is asked")?.prompt;
            hold(prompt.contains(word(1)), || format!("it asks {prompt:?}"))
        }
        "summary" => {
            let turn = stage.turn(cx)?;
            let summary = &turn.approvals.last().ok_or("no gate")?.summary;
            hold(summary == word(1), || format!("it says {summary:?}"))
        }
        "has_button" | "no_button" => {
            let has = stage.labelled(cx, word(1)).is_some();
            hold(has == (word(0) == "has_button"), || {
                format!("a button {:?}: {has}", word(1))
            })
        }
        "disabled" => {
            let button = stage
                .labelled(cx, word(1))
                .ok_or("there is no such button")?;
            hold(button.disabled() == Some(true), || {
                "it can be pressed".into()
            })
        }
        // Every button in it has a name.
        "named" => {
            let id = stage.id(cx, word(1))?;
            let nameless = stage.nameless(cx, id);
            hold(nameless.is_empty(), || format!("no name: {nameless:?}"))
        }
        "takes_all" => {
            let text = cx.update(|cx| stage.view.read(cx).components_text());
            let text = text.unwrap_or_default();
            let listed = conversation_model::CATALOG.iter().map(|entry| entry.id);
            let lines: Vec<_> = listed
                .filter(|id| text.contains(&format!("\n- {id}: use for ")))
                .collect();
            let mut want = WidgetRegistry::standard().names();
            want.push("ask_user");
            want.extend(AskRegistry::standard().names());
            want.retain(|id| stage.host.offer(id) == Offer::Always);
            want.sort_unstable();
            let mut sorted = lines.clone();
            sorted.sort_unstable();
            hold(sorted == want && text.len() <= COMPONENTS_LIMIT, || {
                format!("{sorted:?} of {want:?}")
            })
        }
        other => Err(format!("there is no step {other:?}")),
    }
}

/// An input against its component's own spec.
fn valid(name: &str, input: &Json) -> Result<(), String> {
    match name.starts_with("ask_") {
        true => ask::validate(name, &value(input)).map_err(|e| e.reason),
        false => display::validate(name, &value(input)).map_err(|e| e.reason),
    }
}

fn reply_json(reply: &Reply) -> Json {
    match reply {
        Reply::Answered { selected, text } => serde_json::json!([selected, text]),
        Reply::Given(value) => json(value),
        Reply::Skipped => "skipped".into(),
        Reply::MovedOn => "moved_on".into(),
    }
}
