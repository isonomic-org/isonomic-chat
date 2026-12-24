// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every screen of Chat, in every state `qa/inventory/chat.yaml` lists, at
//! each window size. A story opens the screen, scrolls through all of it
//! and tabs through all of it, and at every stop checks what `looks.rs`
//! says. `docs/screen-stories.md` describes the sizes and the known faults.
//!
//! ```sh
//! cargo test -p isonomic-chat --all-features --test screen_stories
//! SCREEN_ROWS=W3,W6 SCREEN=thread cargo test -p isonomic-chat --all-features --test screen_stories
//! ```

extern crate ui as gpui;

#[path = "screenshots/asks.rs"]
mod asks;
#[path = "screen_stories/files.rs"]
mod files;
#[path = "screen_stories/inventory.rs"]
mod inventory;
#[path = "screen_stories/looks.rs"]
mod looks;
#[path = "screen_stories/paint.rs"]
mod paint;
#[path = "screen_stories/parts.rs"]
mod parts;
#[path = "screen_stories/play.rs"]
mod play;
#[allow(dead_code)]
#[path = "screenshots/scene.rs"]
mod scene;
#[allow(dead_code)]
#[path = "screenshots/scenes.rs"]
mod scenes;
#[path = "screen_stories/states.rs"]
mod states;

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use inventory::{Item, Known};
use play::{Played, ROWS, Row};

/// The rows this run plays: those `SCREEN_ROWS` names, or the three that
/// run on every pull request.
fn rows() -> Vec<&'static Row> {
    let named = std::env::var("SCREEN_ROWS").unwrap_or_default();
    let named = if named.is_empty() { "W1,W2,W3" } else { &named };
    let find = |name: &str| ROWS.iter().find(|row| row.id == name.trim());
    named
        .split(',')
        .map(|name| find(name).unwrap_or_else(|| panic!("there is no row {name}")))
        .collect()
}

#[test]
fn every_screen_holds_at_every_size() {
    let only = std::env::var("SCREEN").unwrap_or_default();
    let states = states::all();
    let jobs: Vec<_> = rows()
        .into_iter()
        .flat_map(|row| states.iter().map(move |state| (state, row)))
        .filter(|(state, _)| state.id.contains(&only))
        .collect();
    assert!(!jobs.is_empty(), "no screen's id holds {only:?}");

    let next = AtomicUsize::new(0);
    let played: Mutex<Vec<Played>> = Mutex::default();
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some((state, row)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let one = play::play(state, row);
                    played.lock().unwrap().push(one);
                }
            });
        }
    });
    let mut played = played.into_inner().unwrap();
    played.sort_by(|a, b| (a.row, &a.id).cmp(&(b.row, &b.id)));

    let known = inventory::known();
    let mut met = BTreeSet::new();
    let mut wrong = Vec::new();
    let mut table = String::from("row\tscreen\tms\tfaults\tknown\n");
    for one in &played {
        let mut news = Vec::new();
        for (check, says) in &one.wrong {
            match known.iter().position(|k| k.covers(one, check, says)) {
                Some(at) => _ = met.insert(at),
                None => news.push(format!("    {check}: {says}")),
            }
        }
        table += &format!(
            "{}\t{}\t{}\t{}\t{}\n",
            one.row,
            one.id,
            one.took.as_millis(),
            news.len(),
            one.wrong.len() - news.len()
        );
        if !news.is_empty() {
            wrong.push(format!("{} {}\n{}", one.row, one.id, news.join("\n")));
        }
    }
    // A mark outlives its fault when nothing it covers fails any more.
    if only.is_empty() {
        let rows: Vec<&str> = rows().iter().map(|row| row.id).collect();
        for (at, fault) in known.iter().enumerate() {
            if fault.plays_at(&rows) && !met.contains(&at) {
                wrong.push(format!("holds now: take off {:?}", fault.why));
            }
        }
    }
    save(&table);
    assert!(
        wrong.is_empty(),
        "{} of {} screens:\n{}",
        wrong.len(),
        played.len(),
        wrong.join("\n")
    );
}

/// Keep the run's table where a workflow can publish it.
fn save(table: &str) {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/qa");
    std::fs::create_dir_all(folder).expect("target/qa");
    std::fs::write(format!("{folder}/screens.tsv"), table).expect("screens.tsv");
}

#[test]
fn every_screen_in_the_inventory_has_a_story() {
    let items = inventory::items();
    let told: BTreeSet<String> = states::all().into_iter().map(|state| state.id).collect();
    let mut seen = BTreeSet::new();
    for Item { id, not_here, .. } in &items {
        assert!(seen.insert(id.clone()), "{id} is listed twice");
        match not_here {
            None => assert!(told.contains(id), "{id} has no story"),
            Some(why) => assert!(!told.contains(id) && !why.is_empty(), "{id} has a story"),
        }
    }
    for id in &told {
        assert!(seen.contains(id), "{id} is not in the inventory");
    }
    for entry in conversation_model::CATALOG {
        let id = format!("component.{}", entry.id);
        assert!(seen.contains(&id), "{id} is not in the inventory");
    }
}

#[test]
fn every_design_page_is_in_the_inventory() {
    let folder = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/design/v0.2/screens"
    );
    let designs: BTreeSet<String> = inventory::items().into_iter().map(|i| i.design).collect();
    for file in std::fs::read_dir(folder).expect("the design's screens") {
        let name = file.expect("a file").file_name();
        let name = name.to_string_lossy().replace(".md", "");
        assert!(designs.contains(&name), "nothing is listed from {name}.md");
    }
}

#[test]
fn every_known_fault_has_its_issue() {
    for Known { why, issue, .. } in inventory::known() {
        let (repository, number) = issue.split_once('#').expect("repository#number");
        assert!(repository.starts_with("isonomic-"), "{why}: {issue}");
        assert!(number.parse::<u32>().is_ok_and(|n| n > 0), "{why}: {issue}");
    }
}
