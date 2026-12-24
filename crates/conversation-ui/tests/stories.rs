// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every component's stories, with no model: what the engine's checks say
//! of an input, what the view draws for it, what the person can do, what
//! goes back, and what is left after a restart. The stories are in
//! `stories/cases`, one a line, as `docs/component-stories.md` describes.
//!
//! A story is one of:
//! - `do`: its steps, played here;
//! - `see`: the test elsewhere in this repository that proves it;
//! - `not_here`: why no test without a model or a real app can.
//!
//! A story with a `gap` names something known not to work yet. It is played
//! and has to fail: once it holds, its mark has to go.

extern crate ui as gpui;

#[path = "stories/checks.rs"]
mod checks;
#[path = "stories/log.rs"]
mod log;
#[path = "stories/made.rs"]
mod made;
#[path = "stories/rules.rs"]
mod rules;
#[path = "stories/stage.rs"]
mod stage;
#[path = "stories/steps.rs"]
mod steps;

use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use ui::TestAppContext;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Story {
    id: String,
    title: String,
    #[serde(default, rename = "do")]
    steps: Vec<Value>,
    see: Option<String>,
    not_here: Option<String>,
    gap: Option<String>,
    /// Where the gap is on file: `repository#number`.
    issue: Option<String>,
}

fn stories() -> Vec<Story> {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/stories/cases");
    let mut files: Vec<PathBuf> = std::fs::read_dir(cases)
        .expect("the cases")
        .map(|entry| entry.expect("a file").path())
        .collect();
    files.sort();
    let mut stories = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).expect("a case file");
        for (line, story) in text.lines().enumerate() {
            let story = serde_json::from_str(story)
                .unwrap_or_else(|e| panic!("{}:{}: {e}", file.display(), line + 1));
            stories.push(story);
        }
    }
    stories
}

/// Play the stories of one kind of check and say which did not hold.
fn play(cx: &mut TestAppContext, part: usize) {
    let mut wrong = Vec::new();
    let played = stories()
        .into_iter()
        .filter(|story| !story.steps.is_empty())
        .enumerate()
        .filter(|(n, _)| n % PARTS == part);
    for (_, story) in played {
        let only = std::env::var("STORY").unwrap_or_default();
        if !story.id.contains(&only) {
            continue;
        }
        let mut stage = stage::Stage::new(cx);
        let failed = story.steps.iter().enumerate().find_map(|(n, step)| {
            let result = steps::run(&mut stage, cx, step);
            result.err().map(|why| format!("step {}: {why}", n + 1))
        });
        match (failed, &story.gap) {
            (Some(why), None) => wrong.push(format!("{} {}\n    {why}", story.id, story.title)),
            // Shown with `--nocapture`: a gap must fail for its reason.
            (Some(why), Some(gap)) => println!("gap {}: {gap}\n    {why}", story.id),
            (None, Some(gap)) => wrong.push(format!(
                "{} {}\n    holds now: take off its gap, {gap:?}",
                story.id, story.title
            )),
            (None, None) => {}
        }
        stage.close(cx);
    }
    assert!(
        wrong.is_empty(),
        "{} stories:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// The stories are played in parts, side by side.
const PARTS: usize = 8;

macro_rules! parts {
    ($($name:ident $part:literal),*) => {$(
        #[ui::test]
        fn $name(cx: &mut TestAppContext) {
            play(cx, $part);
        }
    )*};
}

parts!(
    stories_1 0, stories_2 1, stories_3 2, stories_4 3, stories_5 4, stories_6 5, stories_7 6,
    stories_8 7
);

#[test]
fn every_story_is_told_once_and_one_way() {
    let mut seen = BTreeSet::new();
    let mut entries: BTreeMap<String, usize> = BTreeMap::new();
    for story in stories() {
        assert!(seen.insert(story.id.clone()), "{} is told twice", story.id);
        let ways = usize::from(!story.steps.is_empty())
            + usize::from(story.see.is_some())
            + usize::from(story.not_here.is_some());
        assert_eq!(ways, 1, "{}: steps, a test elsewhere or a reason", story.id);
        assert!(
            story.gap.is_none() || !story.steps.is_empty(),
            "{}: a gap is played",
            story.id
        );
        assert_eq!(
            story.gap.is_some(),
            story.issue.as_deref().is_some_and(is_on_file),
            "{}: a gap has its issue, repository#number, and nothing else has one",
            story.id
        );
        let entry = story.id.split('.').nth(1).expect("au.<entry>.<kind>.<n>");
        *entries.entry(entry.to_owned()).or_default() += 1;
    }
    for entry in conversation_model::CATALOG {
        assert!(entries.contains_key(entry.id), "{} has no story", entry.id);
    }
}

fn is_on_file(issue: &str) -> bool {
    issue.split_once('#').is_some_and(|(repository, number)| {
        repository.starts_with("isonomic-") && number.parse::<u32>().is_ok_and(|n| n > 0)
    })
}

#[test]
fn every_test_a_story_points_to_exists() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for story in stories() {
        let Some(see) = &story.see else { continue };
        let (file, name) = see.split_once("::").expect("file::test");
        let text = std::fs::read_to_string(crates.join(file))
            .unwrap_or_else(|e| panic!("{}: {file}: {e}", story.id));
        assert!(
            text.contains(&format!("fn {name}(")),
            "{}: {file} has no {name}",
            story.id
        );
    }
}
