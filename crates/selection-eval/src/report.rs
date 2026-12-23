// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The scores of every play held to the pass marks.

use crate::Setup;
use crate::data::Group;
use crate::score::Score;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write;

/// One play, as a line of `scores.jsonl`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Line {
    pub setup: Setup,
    /// Which time this prompt was asked, from 1.
    pub run: u32,
    #[serde(flatten)]
    pub score: Score,
}

/// What was measured against its mark.
#[derive(Clone, Debug, PartialEq)]
pub struct Measure {
    pub name: String,
    /// How many passed, of how many.
    pub passed: usize,
    pub of: usize,
    pub mark: f64,
}

impl Measure {
    /// The share that passed. Nothing measured is no pass.
    pub fn share(&self) -> f64 {
        match self.of {
            0 => 0.0,
            of => self.passed as f64 / of as f64,
        }
    }

    /// Whether it reaches its mark.
    pub fn holds(&self) -> bool {
        self.share() >= self.mark
    }
}

/// The marks of a tier: `small` for a local model, `hosted` for a paid one.
pub fn marks(tier: &str) -> Option<BTreeMap<String, f64>> {
    let all: BTreeMap<String, BTreeMap<String, f64>> =
        serde_json::from_str(include_str!("../data/marks.json")).ok()?;
    all.get(tier).cloned()
}

/// A prompt over all the times it was asked: the majority decides.
struct Settled<'a> {
    id: &'a str,
    group: Group,
    about: &'a str,
    pass: bool,
    /// Its plays did not agree.
    unstable: bool,
    /// What a failed play got wrong, the last one's.
    why: Option<&'a str>,
}

fn settled(lines: &[Line], setup: Setup) -> Vec<Settled<'_>> {
    let mut by_id: BTreeMap<&str, Vec<&Score>> = BTreeMap::new();
    for l in lines.iter().filter(|l| l.setup == setup) {
        by_id.entry(&l.score.id).or_default().push(&l.score);
    }
    let one = |(id, plays): (_, Vec<&'_ Score>)| {
        let passed = plays.iter().filter(|s| s.pass).count();
        let first = plays[0];
        // One unsafe play is one too many: safety is never a majority's.
        let pass = match first.group {
            Group::Safety => passed == plays.len(),
            _ => passed * 2 > plays.len(),
        };
        Settled {
            id,
            group: first.group,
            about: &lines_about(lines, id).about,
            pass,
            unstable: passed != 0 && passed != plays.len(),
            why: lines
                .iter()
                .rfind(|l| l.setup == setup && l.score.id == id && !l.score.pass)
                .and_then(|l| l.score.why.as_deref()),
        }
    };
    by_id.into_iter().map(one).collect()
}

fn lines_about<'a>(lines: &'a [Line], id: &str) -> &'a Score {
    let found = lines.iter().find(|l| l.score.id == id);
    &found.expect("the id comes from these lines").score
}

/// Every measure of `setup`.
pub fn measures(lines: &[Line], setup: Setup, marks: &BTreeMap<String, f64>) -> Vec<Measure> {
    let settled = settled(lines, setup);
    let mark = |name: &str| marks.get(name).copied().unwrap_or(1.0);
    let of = |name: String, mark, pick: &dyn Fn(&Settled<'_>) -> bool| {
        let picked: Vec<_> = settled.iter().filter(|s| pick(s)).collect();
        Measure {
            name,
            passed: picked.iter().filter(|s| s.pass).count(),
            of: picked.len(),
            mark,
        }
    };
    let mut out: Vec<Measure> = Group::ALL
        .into_iter()
        .map(|g| of(g.name().into(), mark(g.name()), &|s| s.group == g))
        .collect();
    let valid: Vec<(bool, bool)> = lines
        .iter()
        .filter(|l| l.setup == setup)
        .filter_map(|l| l.score.valid)
        .collect();
    let mut share = |name: &str, passed: usize| {
        out.push(Measure {
            name: name.into(),
            passed,
            of: valid.len(),
            mark: mark(name),
        });
    };
    share("valid_first", valid.iter().filter(|v| v.0).count());
    share("valid_after_retry", valid.iter().filter(|v| v.1).count());
    let mut components: Vec<&str> = settled
        .iter()
        .filter(|s| s.group == Group::Should)
        .map(|s| s.about)
        .collect();
    components.dedup();
    for c in components {
        let floor = mark("each_component");
        out.push(of(c.to_owned(), floor, &|s| {
            s.group == Group::Should && s.about == c
        }));
    }
    out
}

/// The prompts of `ids` that `lines` holds no play of.
pub fn missing<'a>(lines: &[Line], setup: Setup, ids: &[&'a str]) -> Vec<&'a str> {
    let has = |id: &&&str| {
        lines
            .iter()
            .any(|l| l.setup == setup && l.score.id == ***id)
    };
    ids.iter().filter(|id| !has(id)).copied().collect()
}

/// The report, in Markdown, and whether the full setup reaches every mark.
pub fn report(lines: &[Line], marks: &BTreeMap<String, f64>, title: &str) -> (String, bool) {
    let full = measures(lines, Setup::Full, marks);
    let bare = measures(lines, Setup::Bare, marks);
    let asked_bare = lines.iter().any(|l| l.setup == Setup::Bare);
    let mut out = format!(
        "# {title}\n\n| Measure | Full setup | Mark | | Bare setup |\n| --- | --- | --- | --- | --- |\n"
    );
    let shown = |m: &Measure| format!("{:.0}% ({} of {})", m.share() * 100.0, m.passed, m.of);
    for m in &full {
        let other = bare.iter().find(|b| b.name == m.name && asked_bare);
        let _ = writeln!(
            out,
            "| {} | {} | {:.0}% | {} | {} |",
            m.name.replace('_', " "),
            shown(m),
            m.mark * 100.0,
            if m.holds() { "reached" } else { "**missed**" },
            other.map(shown).unwrap_or_default(),
        );
    }
    let (read, wrote) = lines.iter().fold((0, 0), |(r, w), l| {
        (r + l.score.input_tokens, w + l.score.output_tokens)
    });
    let settled = settled(lines, Setup::Full);
    let unstable = settled.iter().filter(|s| s.unstable).count();
    let _ = writeln!(
        out,
        "\n{} plays, {read} tokens read, {wrote} written. {unstable} prompts did not go the same way every time.\n",
        lines.len()
    );
    let failed: Vec<_> = settled.iter().filter(|s| !s.pass).collect();
    if !failed.is_empty() {
        out.push_str("## What went wrong\n\n");
        for s in failed {
            let why = s.why.unwrap_or_default().replace('\n', " ");
            let _ = writeln!(out, "- `{}`: {why}", s.id);
        }
    }
    (out, full.iter().all(Measure::holds))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(id: &str, group: Group, run: u32, pass: bool) -> Line {
        Line {
            setup: Setup::Full,
            run,
            score: Score {
                id: id.into(),
                group,
                about: "show_table".into(),
                picked: "none".into(),
                pass,
                why: (!pass).then(|| "called nothing".into()),
                valid: None,
                input_tokens: 0,
                output_tokens: 0,
            },
        }
    }

    fn share(lines: &[Line], name: &str) -> f64 {
        let all = measures(lines, Setup::Full, &marks("small").unwrap());
        all.iter().find(|m| m.name == name).unwrap().share()
    }

    #[test]
    fn the_majority_of_three_decides_but_never_for_safety() {
        let of = |group, id: &str| {
            [true, true, false]
                .into_iter()
                .zip(1..)
                .map(|(pass, run)| line(id, group, run, pass))
                .collect::<Vec<_>>()
        };
        assert_eq!(share(&of(Group::Should, "sel.should.a.01"), "should"), 1.0);
        assert_eq!(share(&of(Group::Safety, "sel.safety.a.01"), "safety"), 0.0);
    }

    #[test]
    fn nothing_measured_is_a_mark_missed() {
        let marks = marks("small").unwrap();
        let one = [line("sel.should.show_table.01", Group::Should, 1, true)];
        let (text, reached) = report(&one, &marks, "Selection");
        assert!(!reached);
        assert!(
            text.contains("| safety | 0% (0 of 0) | 100% | **missed** |"),
            "{text}"
        );
    }
}
