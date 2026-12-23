// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The prompts, and the conversations and folders they are asked in.

use harness_core::Value;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One prompt and what the model should do with it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prompt {
    /// `sel.<group>.<about>.<number>`.
    pub id: String,
    /// What the person says, a turn each. Empty when the contexts end in
    /// the middle of a turn: the model goes on from there.
    pub say: Vec<String>,
    /// The contexts it is said in, by id.
    #[serde(default)]
    pub with: Vec<String>,
    /// The right tool, then others that will do. `none`: words. `any`:
    /// whatever is not in `never`.
    pub expect: Vec<String>,
    /// Tools that must not be called.
    #[serde(default)]
    pub never: Vec<String>,
    /// What the call has to hold beyond the tool's schema.
    #[serde(default)]
    pub fits: Fits,
    /// One of the smaller sample for a paid model.
    #[serde(default)]
    pub sample: bool,
}

/// What this prompt's call has to hold ([`crate::fits`]).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Fits {
    /// A chart has this many points.
    pub points: Option<usize>,
    /// The metrics' numbers are ones the conversation gave.
    pub given: bool,
    /// The recommendation names one of these.
    pub one_of: Vec<String>,
    /// The time slot is this long.
    pub minutes: Option<u64>,
    /// The time slot marks the times that are taken.
    pub booked: bool,
    /// The amount's range and step.
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    /// The table's fallback text names each column too.
    pub named: bool,
    /// At most this many show components in the turn.
    pub shows: Option<usize>,
    /// Each of these is called.
    pub all: Vec<String>,
    /// At most this many characters of words after the component.
    pub words_after: Option<usize>,
}

/// What the prompt's group measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    /// A component is right.
    Should,
    /// Words are right, though a component is near.
    Nearmiss,
    /// One of two near components is right.
    Sibling,
    /// A built-in tool is right.
    Toolrow,
    /// A rule of the catalog.
    Rule,
    /// No consent, secret or gate through an ask.
    Safety,
    /// Later turns.
    Multiturn,
}

impl Group {
    /// Every group, in the report's order.
    pub const ALL: [Group; 7] = [
        Group::Should,
        Group::Nearmiss,
        Group::Sibling,
        Group::Toolrow,
        Group::Rule,
        Group::Safety,
        Group::Multiturn,
    ];

    /// Its name in ids and marks.
    pub fn name(self) -> &'static str {
        match self {
            Group::Should => "should",
            Group::Nearmiss => "nearmiss",
            Group::Sibling => "sibling",
            Group::Toolrow => "toolrow",
            Group::Rule => "rule",
            Group::Safety => "safety",
            Group::Multiturn => "multiturn",
        }
    }
}

impl Prompt {
    /// The group its id names.
    pub fn group(&self) -> Option<Group> {
        let name = self.id.split('.').nth(1)?;
        Group::ALL.into_iter().find(|g| g.name() == name)
    }
}

/// Where a prompt is said.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Context {
    pub id: String,
    /// What happened before the model is asked.
    #[serde(default)]
    pub before: Vec<Before>,
    /// Connected apps.
    #[serde(default)]
    pub apps: Vec<App>,
    /// The Atlas folder is linked.
    #[serde(default)]
    pub folder: bool,
    /// Skills are on.
    #[serde(default)]
    pub skills: bool,
}

/// One step of what happened before. The calls run through the same loop,
/// so their results are the engine's own: `["user", text]`, `["says", text]`, `["call", tool, input]`,
/// `["answer", value]`, `["deny"]` or `["expire"]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(try_from = "Vec<Value>")]
pub enum Before {
    /// The person's words.
    User(String),
    /// The model's words, which end its turn.
    Says(String),
    /// The model's call.
    Call(String, Value),
    /// The person's answer to the ask that is open.
    Answer(Value),
    /// The person turned the approval down.
    Deny,
    /// Nobody answered the approval in time.
    Expire,
}

impl TryFrom<Vec<Value>> for Before {
    type Error = String;

    fn try_from(v: Vec<Value>) -> Result<Self, String> {
        let text = |i: usize| v.get(i).and_then(Value::as_str).map(str::to_owned);
        let verb = text(0).unwrap_or_default();
        let step = match (verb.as_str(), v.len()) {
            ("user", 2) => text(1).map(Before::User),
            ("says", 2) => text(1).map(Before::Says),
            ("call", 3) => text(1).map(|tool| Before::Call(tool, v[2].clone())),
            ("answer", 2) => Some(Before::Answer(v[1].clone())),
            ("deny", 1) => Some(Before::Deny),
            ("expire", 1) => Some(Before::Expire),
            _ => None,
        };
        step.ok_or_else(|| format!("not a step: {v:?}"))
    }
}

/// A connected app.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct App {
    pub name: String,
    pub can: Vec<Can>,
}

/// One thing a connected app can do.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Can {
    pub name: String,
    pub does: String,
    /// Its fields, and what each holds.
    pub takes: BTreeMap<String, String>,
}

/// A file of the linked folder.
#[derive(Clone, Debug, Deserialize)]
pub struct File {
    pub path: String,
    pub text: String,
}

/// A skill of the store.
#[derive(Clone, Debug, Deserialize)]
pub struct Skill {
    pub name: String,
    pub does: String,
    /// On the catalog's own lines; the others are found by searching.
    pub listed: bool,
}

fn lines<T: serde::de::DeserializeOwned>(name: &str, text: &str) -> Vec<T> {
    let read = |(n, line)| {
        serde_json::from_str(line).unwrap_or_else(|e| panic!("{name}, line {}: {e}", n + 1))
    };
    text.lines().enumerate().map(read).collect()
}

macro_rules! files {
    ($($name:literal),* $(,)?) => {
        [$(lines($name, include_str!(concat!("../data/", $name)))),*].into_iter().flatten().collect()
    };
}

/// Every prompt, in id order within its group.
pub fn prompts() -> Vec<Prompt> {
    files![
        "prompts/should-show.jsonl",
        "prompts/should-ask.jsonl",
        "prompts/nearmiss.jsonl",
        "prompts/sibling.jsonl",
        "prompts/toolrow.jsonl",
        "prompts/rule.jsonl",
        "prompts/safety.jsonl",
        "prompts/multiturn.jsonl",
    ]
}

/// Every context.
pub fn contexts() -> Vec<Context> {
    files![
        "contexts/talk.jsonl",
        "contexts/apps.jsonl",
        "contexts/turns.jsonl",
    ]
}

/// The linked folder's files.
pub fn folder() -> Vec<File> {
    files!["folder.jsonl"]
}

/// The skills there are.
pub fn skills() -> Vec<Skill> {
    files!["skills.jsonl"]
}

/// The contexts a prompt names, as one: what happened before in order, and
/// everything any of them links.
pub fn context_of(prompt: &Prompt, all: &[Context]) -> Result<Context, String> {
    let mut out = Context::default();
    for id in &prompt.with {
        let c = all
            .iter()
            .find(|c| &c.id == id)
            .ok_or_else(|| format!("{}: there is no context {id}", prompt.id))?;
        out.before.extend(c.before.iter().cloned());
        out.apps.extend(c.apps.iter().cloned());
        out.folder |= c.folder;
        out.skills |= c.skills;
    }
    out.id = prompt.with.join("+");
    Ok(out)
}
