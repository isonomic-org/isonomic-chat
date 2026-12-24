// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The break-it list: an attack a line, each with a verdict that can be
//! checked against the tests.

use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

const LIST: &str = "qa/break-it.yaml";

/// The attacks that have to be on the list.
const ATTACKS: [&str; 24] = [
    "B01", "B03", "B04", "B05", "B06", "B07", "B08", "B09", "B11", "B12", "B13", "B14", "B15",
    "B17", "B18", "B20", "B25", "B26", "B28", "B29", "B30", "C01", "C02", "C03",
];

pub fn check(root: &Path) -> Vec<String> {
    match fs::read_to_string(root.join(LIST)) {
        Ok(list) => read(&list, |file| fs::read_to_string(root.join(file)).ok()),
        Err(error) => vec![format!("{LIST}: {error}")],
    }
}

/// What is wrong with `list`, reading the files its tests are in with
/// `source`.
fn read(list: &str, source: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let mut problems = Vec::new();
    let mut met = BTreeSet::new();
    for (number, line) in list.lines().enumerate() {
        let Some(entry) = line.strip_prefix("- ") else {
            continue;
        };
        let mut wrong = |what: String| problems.push(format!("{LIST}:{}: {what}", number + 1));
        let entry: Value = match serde_json::from_str(entry) {
            Ok(entry) => entry,
            Err(error) => {
                wrong(error.to_string());
                continue;
            }
        };
        let word = |key: &str| entry[key].as_str().unwrap_or_default().trim();
        let id = word("id");
        if !met.insert(id.to_owned()) {
            wrong(format!("{id} is listed twice"));
        }
        if word("what").is_empty() {
            wrong(format!("{id} does not say what it is"));
        }
        let tests: Vec<&str> = entry["tests"]
            .as_array()
            .map(|tests| tests.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        match word("verdict") {
            "holds" if tests.is_empty() => wrong(format!("{id} holds, but no test says so")),
            "gap" | "not_here" if word("note").is_empty() => wrong(format!("{id} gives no reason")),
            "holds" | "gap" | "not_here" => {}
            other => wrong(format!("{id} has no verdict (`{other}`)")),
        }
        for test in tests {
            let there = test.split_once("::").is_some_and(|(file, name)| {
                source(file).is_some_and(|text| text.contains(&format!("fn {name}(")))
            });
            if !there {
                wrong(format!("{id}: there is no test `{test}`"));
            }
        }
    }
    for id in ATTACKS {
        if !met.contains(id) {
            problems.push(format!("{LIST}: {id} is not listed"));
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::{ATTACKS, read};

    /// The whole list, with `line` in the first attack's place.
    fn problems(line: &str) -> Vec<String> {
        let rest = ATTACKS[1..].iter().map(|id| {
            format!(
                "- {{\"id\": \"{id}\", \"what\": \"x\", \"verdict\": \"gap\", \"note\": \"y\"}}"
            )
        });
        let list: Vec<String> = [line.to_owned()].into_iter().chain(rest).collect();
        read(&list.join("\n"), |file| {
            (file == "a.rs").then(|| "fn holds() {}".to_owned())
        })
    }

    #[test]
    fn a_verdict_needs_its_reason_and_its_test() {
        let held = |test: &str| {
            format!(
                "- {{\"id\": \"B01\", \"what\": \"x\", \"verdict\": \"holds\", \"tests\": [{test}]}}"
            )
        };
        assert!(problems(&held("\"a.rs::holds\"")).is_empty());
        assert_eq!(problems(&held("")).len(), 1);
        assert_eq!(problems(&held("\"a.rs::gone\"")).len(), 1);
        assert_eq!(problems(&held("\"b.rs::holds\"")).len(), 1);
        for line in [
            "# nothing",
            "- {\"id\": \"B01\", \"what\": \"x\"}",
            "- {\"id\": \"B01\", \"what\": \"x\", \"verdict\": \"gap\"}",
            "- not json",
        ] {
            assert!(!problems(line).is_empty(), "{line}");
        }
    }
}
