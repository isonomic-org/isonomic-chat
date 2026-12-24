// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The command line. See `docs/selection-eval.md`.

use selection_eval::budget::{Budget, Paid, SPENT};
use selection_eval::data::{self, Prompt};
use selection_eval::report::{Line, marks, missing, report};
use selection_eval::score::{Score, score};
use selection_eval::{Setup, play, wire::Server, wire::TRIES};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
selection-eval play --url <address> --model <name> --out <folder>
    [--setup full|bare] [--times <n>] [--shard <i>/<n>] [--sample]
    [--only <part of an id>] [--extra <json object>] [--seconds <n>]
    [--budget <dollars> --prices <read>/<written> --longest <tokens>]
  Ask the prompts, add each score to <folder>/scores.jsonl and keep each
  session's log under <folder>/logs. A key is read from SELECTION_EVAL_KEY.
  With a budget, no request is made that could take the run past it; the
  prices are dollars for a million tokens, and a reply has at most the
  longest.

selection-eval report --marks small|hosted --title <text> <folder>...
  Hold the scores in the folders to the marks. Fails when one is missed or
  a prompt was not asked.";

struct Args(Vec<String>);

impl Args {
    fn flag(&mut self, name: &str) -> bool {
        let at = self.0.iter().position(|a| a == name);
        at.map(|i| self.0.remove(i)).is_some()
    }

    fn value(&mut self, name: &str) -> Result<Option<String>, String> {
        let Some(i) = self.0.iter().position(|a| a == name) else {
            return Ok(None);
        };
        if i + 1 >= self.0.len() {
            return Err(format!("{name} needs a value"));
        }
        self.0.remove(i);
        Ok(Some(self.0.remove(i)))
    }

    fn needed(&mut self, name: &str) -> Result<String, String> {
        self.value(name)?.ok_or(format!("{name} is needed"))
    }

    fn number(&mut self, name: &str, or: u32) -> Result<u32, String> {
        match self.value(name)? {
            Some(n) => n.parse().map_err(|_| format!("{name}: not a number: {n}")),
            None => Ok(or),
        }
    }
}

/// What the run may cost; no end to it when nothing says.
fn budget(args: &mut Args) -> Result<Option<Budget>, String> {
    let Some(dollars) = args.value("--budget")? else {
        return Ok(None);
    };
    let amount = |text: &str| {
        let read = text.parse::<f64>().ok();
        read.filter(|n| n.is_finite() && *n > 0.0)
            .ok_or(format!("not an amount: {text}"))
    };
    let prices = args.needed("--prices")?;
    let (read, written) = prices.split_once('/').ok_or("--prices: read/written")?;
    let longest = args.needed("--longest")?;
    Ok(Some(Budget {
        dollars: amount(&dollars)?,
        read: amount(read)?,
        written: amount(written)?,
        longest: longest.parse().map_err(|_| "--longest: not a number")?,
        tries: TRIES,
    }))
}

/// The `i`th of `n` parts, from 1, dealt out in turn so that no part gets
/// all the long prompts.
fn shard(prompts: Vec<Prompt>, part: &str) -> Result<Vec<Prompt>, String> {
    let split = part.split_once('/');
    let read = split.and_then(|(i, n)| Some((i.parse().ok()?, n.parse().ok()?)));
    let (i, n): (usize, usize) = read.ok_or(format!("--shard: not i/n: {part}"))?;
    if i == 0 || i > n {
        return Err(format!("--shard: {i} is not one of {n}"));
    }
    Ok(prompts.into_iter().skip(i - 1).step_by(n).collect())
}

fn play_all(mut args: Args) -> Result<bool, String> {
    let extra = args.value("--extra")?.unwrap_or("{}".into());
    let budget = budget(&mut args)?;
    let mut server = Server {
        url: args.needed("--url")?,
        model: args.needed("--model")?,
        key: std::env::var("SELECTION_EVAL_KEY")
            .ok()
            .filter(|k| !k.is_empty()),
        extra: serde_json::from_str(&extra).map_err(|e| format!("--extra: {e}"))?,
        seconds: args.number("--seconds", 300)?,
    };
    if let Some(budget) = &budget {
        server
            .extra
            .insert("max_tokens".into(), budget.longest.into());
    }
    let mut server = Paid::new(server, budget);
    let setup = match args.value("--setup")?.as_deref() {
        None | Some("full") => Setup::Full,
        Some("bare") => Setup::Bare,
        Some(other) => return Err(format!("--setup: {other}")),
    };
    let times = args.number("--times", 1)?;
    let out = PathBuf::from(args.needed("--out")?);
    let mut prompts = data::prompts();
    if args.flag("--sample") {
        prompts.retain(|p| p.sample);
    }
    if let Some(part) = args.value("--only")? {
        prompts.retain(|p| p.id.contains(&part));
    }
    if let Some(part) = args.value("--shard")? {
        prompts = shard(prompts, &part)?;
    }
    if let Some(left) = args.0.first() {
        return Err(format!("{left}: what is that?\n\n{USAGE}"));
    }
    let logs = out.join("logs");
    fs::create_dir_all(&logs).map_err(|e| format!("{}: {e}", logs.display()))?;
    let contexts = data::contexts();
    // Every prompt once, then again: a run cut short has asked them all.
    for run in 1..=times {
        for p in &prompts {
            let context = data::context_of(p, &contexts)?;
            let score = match play::play(p, &context, setup, &mut server) {
                Ok(played) => {
                    let name = format!("{}.{}.{run}.jsonl", p.id, setup.name());
                    keep(&logs.join(name), &played.events)?;
                    score(p, &played)
                }
                // The report names the prompts left over.
                Err(why) if why.ends_with(SPENT) => {
                    println!("Stopped at {}: {SPENT}, ${:.2}.", p.id, server.spent());
                    return Ok(true);
                }
                Err(why) => broke(p, why),
            };
            let verdict = if score.pass { "pass" } else { "FAIL" };
            let why = score.why.as_deref().unwrap_or_default();
            println!("{verdict} {} {} {why}", score.id, score.picked);
            add(&out.join("scores.jsonl"), &Line { setup, run, score })?;
        }
    }
    if budget.is_some() {
        println!("Spent ${:.2} at most.", server.spent());
    }
    Ok(true)
}

/// A play that came to no end: a failure, whatever the prompt asked.
fn broke(prompt: &Prompt, why: String) -> Score {
    Score {
        id: prompt.id.clone(),
        group: prompt.group().unwrap_or(data::Group::Should),
        about: prompt.id.split('.').nth(2).unwrap_or_default().into(),
        picked: "none".into(),
        pass: false,
        why: Some(why),
        valid: None,
        input_tokens: 0,
        output_tokens: 0,
    }
}

fn keep(path: &Path, events: &[harness_core::SessionEvent]) -> Result<(), String> {
    let mut text = String::new();
    for e in events {
        text.push_str(&serde_json::to_string(e).map_err(|e| e.to_string())?);
        text.push('\n');
    }
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

fn add(path: &Path, line: &Line) -> Result<(), String> {
    let text = serde_json::to_string(line).map_err(|e| e.to_string())?;
    let file = fs::OpenOptions::new().create(true).append(true).open(path);
    file.and_then(|mut f| writeln!(f, "{text}"))
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn report_all(mut args: Args) -> Result<bool, String> {
    let tier = args.needed("--marks")?;
    let marks = marks(&tier).ok_or(format!("--marks: {tier}"))?;
    let title = args.value("--title")?.unwrap_or("Selection".into());
    let mut lines: Vec<Line> = Vec::new();
    for folder in &args.0 {
        let path = Path::new(folder).join("scores.jsonl");
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        for line in text.lines() {
            lines.push(serde_json::from_str(line).map_err(|e| format!("{folder}: {e}"))?);
        }
    }
    let prompts = data::prompts();
    let asked = prompts.iter().filter(|p| tier == "small" || p.sample);
    let asked: Vec<&str> = asked.map(|p| p.id.as_str()).collect();
    let (text, reached) = report(&lines, &marks, &title);
    println!("{text}");
    let missing = missing(&lines, Setup::Full, &asked);
    if !missing.is_empty() {
        println!("Not asked: {}.", missing.join(", "));
    }
    Ok(reached && missing.is_empty())
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let verb = (!args.is_empty()).then(|| args.remove(0));
    let done = match verb.as_deref() {
        Some("play") => play_all(Args(args)),
        Some("report") => report_all(Args(args)),
        _ => Err(USAGE.into()),
    };
    match done {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
