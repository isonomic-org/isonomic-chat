// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! One prompt played through the engine's loop.
//!
//! What happened before is scripted: the model's part comes from the
//! context, and everything else (results, refusals, approvals) from the
//! loop and the tools. Then the prompt is said and the model answers for
//! itself. The first ask or approval it opens ends what is scored; the ask
//! is then answered, so that the log also holds what the model does next.

use crate::data::{Before, Context, Prompt};
use crate::world::{APP, FOLDER, World, call_context};
use crate::{Model, Setup, answers};
use conversation_model::{Offer, components as catalog};
use harness_core::components::Components;
use harness_core::*;
use harness_log::{ModelEvent, ModelRequest, ModelStop};
use harness_loop::{Config, Input, Output, Session};
use harness_preset::{Preset, TitleMode};
use harness_tools::{ToolDone, ToolOutput};
use std::collections::VecDeque;

/// Tuesday, December 22, 2026, 10:00 UTC: "Thursday" and "the 28th" in the
/// prompts count from it.
pub const START: Millis = 1_797_933_600_000;
/// The same day, as the session's context has it.
pub const TODAY: &str = "2026-12-22";
/// The most requests one prompt may take.
const MOST_REQUESTS: usize = 16;
/// The model name in the log. The real one is the server's affair.
const MODEL: &str = "local:eval";

const CORE_SHOWS: [&str; 4] = ["show_table", "show_steps", "show_metrics", "show_chart"];
const FOUND_SHOWS: [&str; 2] = ["show_cards", "show_recommendation"];
const CORE_ASKS: [&str; 5] = [
    "ask_form",
    "ask_decisions",
    "ask_time_slot",
    "ask_period",
    "ask_amount",
];
const FOUND_ASKS: [&str; 1] = ["ask_review"];

/// What came of a prompt.
#[derive(Clone, Debug)]
pub struct Played {
    /// The session's whole log.
    pub events: Vec<SessionEvent>,
    /// Where the model's own part begins in it.
    pub from: usize,
    /// Where what is scored ends.
    pub until: usize,
    /// What the model read and wrote.
    pub usage: Usage,
}

impl Played {
    /// The part of the log that is scored.
    pub fn scored(&self) -> &[SessionEvent] {
        &self.events[self.from.min(self.until)..self.until]
    }
}

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

/// The chat preset with every component offered.
fn preset(setup: Setup) -> Result<Preset, String> {
    let mut p = harness_preset::builtin("chat")
        .and_then(|(_, p)| p.preset)
        .ok_or("the engine has no chat preset")?;
    p.model.id = MODEL.into();
    p.title = TitleMode::Off;
    p.display.tools = owned(&CORE_SHOWS);
    p.ask.tools = owned(&CORE_ASKS);
    if setup == Setup::Full {
        p.display.found = owned(&FOUND_SHOWS);
        p.ask.found = owned(&FOUND_ASKS);
    }
    Ok(p)
}

/// The components as Chat offers them.
fn offered(setup: Setup) -> Components {
    let (mut show, mut ask) = (owned(&CORE_SHOWS), owned(&CORE_ASKS));
    let mut text = None;
    if setup == Setup::Full {
        show.extend(owned(&FOUND_SHOWS));
        ask.extend(owned(&FOUND_ASKS));
        let mut drawn: Vec<&str> = show.iter().chain(&ask).map(String::as_str).collect();
        drawn.push("ask_user");
        text = catalog(&drawn, Offer::by_spec);
    }
    Components {
        show,
        ask,
        catalog: text,
        batch: true,
    }
}

struct Player<'a> {
    session: Session,
    id: SessionId,
    world: World,
    before: VecDeque<Before>,
    say: VecDeque<String>,
    folder: bool,
    model: &'a mut dyn Model,
    now: Millis,
    requests: usize,
    from: Option<usize>,
    until: Option<usize>,
    usage: Usage,
}

/// Play `prompt` in `context`.
pub fn play(
    prompt: &Prompt,
    context: &Context,
    setup: Setup,
    model: &mut dyn Model,
) -> Result<Played, String> {
    let id = SessionId::from("ses_0001");
    let world = World::new(context, &id)?;
    let mut specs = world.specs();
    for name in CORE_ASKS.iter().chain(&FOUND_ASKS) {
        specs.push(ask::ask_tool_spec(
            ask::ask_spec(name).ok_or("an ask the engine does not know")?,
        ));
    }
    let preset = preset(setup)?;
    let reference = preset.reference.clone();
    let offered = offered(setup);
    offered.check()?;
    let mut cfg =
        Config::new(preset, Some(Profile::Standard), specs).with_components(Some(offered.clone()));
    cfg.skills = world.skills.clone();
    let start = SessionStart {
        class: SessionClass::Interactive,
        app: AppId::from(APP),
        principal: Principal {
            kind: PrincipalKind::User,
            id: None,
        },
        preset: reference,
        parent: None,
        profile: Some(Profile::Standard),
        model: None,
        limits: None,
        components: Some(offered),
        // As in a real session, where the host sets it.
        outside_frame: true,
        policy: None,
    };
    let (session, _) = Session::create(cfg, id.clone(), start, START);
    let mut p = Player {
        session,
        id,
        world,
        before: context.before.iter().cloned().collect(),
        say: prompt.say.iter().cloned().collect(),
        folder: context.folder,
        model,
        now: START,
        requests: 0,
        from: None,
        until: None,
        usage: Usage::default(),
    };
    p.run().map_err(|e| format!("{}: {e}", prompt.id))?;
    let events = p.session.events().to_vec();
    Ok(Played {
        from: p.from.unwrap_or(events.len()),
        until: p.until.unwrap_or(events.len()),
        events,
        usage: p.usage,
    })
}

impl Player<'_> {
    fn run(&mut self) -> Result<(), String> {
        let mut inputs = VecDeque::new();
        loop {
            let input = match inputs.pop_front() {
                Some(input) => input,
                None => match self.next()? {
                    Some(input) => input,
                    None => return Ok(()),
                },
            };
            self.now += 100;
            let seen = self.session.events().len();
            for out in self.session.handle(self.now, input) {
                self.take(out, &mut inputs)?;
            }
            self.opened(seen, &mut inputs)?;
        }
    }

    /// With nothing under way: the next thing the person says.
    fn next(&mut self) -> Result<Option<Input>, String> {
        if self.session.running() {
            return Err("the turn is open and nothing answers it".into());
        }
        let text = match self.before.pop_front() {
            Some(Before::User(text)) => text,
            Some(step) => return Err(format!("{step:?} comes with no turn open")),
            None => {
                self.begin();
                // An ask or an approval of the model's ended the test.
                let more = self.until.is_none().then(|| self.say.pop_front());
                match more.flatten() {
                    Some(text) => text,
                    None => return Ok(None),
                }
            }
        };
        Ok(Some(Input::User {
            content: vec![Block::text(text)],
            context: Some(RequestContext {
                folders: self.folder.then(|| FOLDER.to_owned()).into_iter().collect(),
                date: TODAY.into(),
                time_zone: "UTC".into(),
                language: "en".into(),
                location: None,
            }),
            memory: None,
        }))
    }

    /// From here on it is the model's own part.
    fn begin(&mut self) {
        self.from.get_or_insert(self.session.events().len());
    }

    fn take(&mut self, out: Output, inputs: &mut VecDeque<Input>) -> Result<(), String> {
        match out {
            Output::Request { step, request } => {
                let events = self.reply(&request)?;
                inputs.extend(events.into_iter().map(|event| Input::Model {
                    step: step.clone(),
                    event,
                }));
            }
            Output::Resolve { call, spec } => {
                let cx = call_context(&self.id, &call, self.now);
                let result = self.world.resolve(&call, &spec, &cx)?;
                inputs.push_back(Input::Resolved {
                    call: call.call,
                    result,
                });
            }
            Output::RunTool { call, spec } if spec.kind == ToolKind::Client => {
                let answer = match self.before.pop_front() {
                    Some(Before::Answer(value)) => value,
                    Some(step) => return Err(format!("{step:?} comes with an ask open")),
                    None => {
                        self.end();
                        answers::to(&call.tool, &call.input)
                    }
                };
                inputs.push_back(Input::Tool {
                    call: call.call,
                    output: ToolOutput::Done(ToolDone::json(answer)),
                });
            }
            Output::RunTool { call, .. } => {
                let cx = call_context(&self.id, &call, self.now);
                let output = self.world.run(&call, &cx)?;
                inputs.push_back(Input::Tool {
                    call: call.call,
                    output,
                });
            }
            Output::Refused(why) => return Err(format!("the loop refused an input: {why:?}")),
            _ => {}
        }
        Ok(())
    }

    /// Answer the questions and approvals recorded since `seen`.
    fn opened(&mut self, seen: usize, inputs: &mut VecDeque<Input>) -> Result<(), String> {
        let new: Vec<Event> = self.session.events()[seen..]
            .iter()
            .map(|e| e.event.clone())
            .collect();
        for event in new {
            match event {
                Event::Question(q) => {
                    let (selected, skipped) = match self.before.pop_front() {
                        Some(Before::Answer(value)) => (picked(&value), false),
                        Some(step) => return Err(format!("{step:?} comes with a question open")),
                        None => {
                            self.end();
                            let first: Vec<_> =
                                q.options.iter().take(1).map(|o| o.id.clone()).collect();
                            let skipped = first.is_empty();
                            (first, skipped)
                        }
                    };
                    inputs.push_back(Input::Answer(Answer {
                        question: q.question,
                        selected,
                        text: None,
                        skipped,
                        by: person(),
                        reason: None,
                    }));
                }
                Event::ApprovalRequest(r) => {
                    let basis = match self.before.pop_front() {
                        Some(Before::Deny) => Basis::User,
                        Some(Before::Expire) => {
                            // Past its deadline: the loop closes it itself.
                            self.now = self.now.max(r.expires_at.unwrap_or(self.now));
                            inputs.push_back(Input::Tick);
                            continue;
                        }
                        Some(step) => return Err(format!("{step:?} comes with an approval open")),
                        None => {
                            self.end();
                            Basis::User
                        }
                    };
                    inputs.push_back(Input::Decision(ApprovalDecision {
                        approval: r.approval,
                        decision: Decision::Deny,
                        basis,
                        by: person(),
                        answer: None,
                        reason: None,
                        remember: None,
                    }));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// What is scored ends here.
    fn end(&mut self) {
        self.until.get_or_insert(self.session.events().len());
    }

    fn reply(&mut self, request: &ModelRequest) -> Result<Vec<ModelEvent>, String> {
        let done = |stop| ModelEvent::Done {
            stop,
            usage: Usage::default(),
        };
        match self.before.pop_front() {
            Some(Before::Says(text)) => {
                return Ok(vec![ModelEvent::Text(text), done(ModelStop::End)]);
            }
            Some(Before::Call(tool, input)) => {
                let input = serde_json::to_string(&input).map_err(|e| e.to_string())?;
                let call = ModelEvent::ToolCall { tool, input };
                return Ok(vec![call, done(ModelStop::ToolUse)]);
            }
            Some(step) => return Err(format!("{step:?} comes when the model is asked")),
            None => {}
        }
        self.begin();
        self.requests += 1;
        if self.requests > MOST_REQUESTS {
            return Err(format!("more than {MOST_REQUESTS} requests"));
        }
        let events = self.model.reply(request)?;
        for event in &events {
            if let ModelEvent::Done { usage, .. } = event {
                self.usage = self.usage.plus(*usage);
            }
        }
        Ok(events)
    }
}

fn picked(answer: &Value) -> Vec<String> {
    let Some(Value::Array(ids)) = answer.get("selected") else {
        return Vec::new();
    };
    let ids = ids.iter().filter_map(Value::as_str);
    ids.map(str::to_owned).collect()
}

fn person() -> Decider {
    Decider {
        scope: DeciderScope::App,
        app: Some(AppId::from(APP)),
    }
}
