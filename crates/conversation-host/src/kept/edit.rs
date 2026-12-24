// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Changing a text by pieces: each piece to replace must be in it exactly
//! once, so a change never lands in the wrong place.

use super::{BAD_INPUT, Change, NO_MATCH};
use crate::HostError;
use std::collections::HashSet;

/// One piece to replace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    /// The text to find, exactly once.
    pub find: String,
    /// What goes in its place.
    pub replace: String,
}

/// The most characters of a line an answer quotes.
const QUOTE: usize = 160;

/// `body`, changed. Every edit is made, or none.
pub(super) fn apply(body: &str, change: &Change) -> Result<String, HostError> {
    match change {
        Change::Content(content) if content.trim().is_empty() => {
            Err(HostError::new(BAD_INPUT, "The new content is empty."))
        }
        Change::Content(content) => Ok(content.clone()),
        Change::Append(more) => {
            let apart = body.is_empty() || body.ends_with('\n') || more.starts_with('\n');
            Ok(format!("{body}{}{more}", if apart { "" } else { "\n" }))
        }
        Change::Edits(edits) if edits.is_empty() => {
            Err(HostError::new(BAD_INPUT, "There is no edit to make."))
        }
        Change::Edits(edits) => {
            let mut text = body.to_owned();
            for (index, edit) in edits.iter().enumerate() {
                text = one(&text, edit).map_err(|why| {
                    let which = match edits.len() {
                        1 => String::new(),
                        _ => format!("Edit {}: ", index + 1),
                    };
                    HostError::new(why.code, format!("{which}{} Nothing changed.", why.message))
                })?;
            }
            Ok(text)
        }
    }
}

fn one(text: &str, edit: &Edit) -> Result<String, HostError> {
    let find = edit.find.as_str();
    if find.is_empty() {
        return Err(HostError::new(BAD_INPUT, "`find` is empty."));
    }
    let Some(at) = text.find(find) else {
        let near = match nearest(text, find) {
            Some((line, words)) => format!(" The nearest is line {line}: {words}"),
            None => String::new(),
        };
        let message = format!("`find` is not in the newest version.{near}");
        return Err(HostError::new(NO_MATCH, message));
    };
    // One that overlaps the first counts too.
    let next = at + find.chars().next().map_or(1, char::len_utf8);
    if text[next..].contains(find) {
        let message = "`find` is there more than once. Give more of the text around it.";
        return Err(HostError::new(NO_MATCH, message));
    }
    let after = &text[at + find.len()..];
    Ok(format!("{}{}{after}", &text[..at], edit.replace))
}

/// The line most like the first line of `find` that says something, from 1.
fn nearest(text: &str, find: &str) -> Option<(usize, String)> {
    let sought = pairs(find.lines().find(|line| !line.trim().is_empty())?);
    let like = |line: &str| {
        let has = pairs(line);
        let shared = sought.intersection(&has).count();
        shared * 1_000 / (sought.len() + has.len()).max(1)
    };
    let lines = text
        .lines()
        .enumerate()
        .map(|(n, line)| (like(line), n, line));
    // The first of the most like.
    let (score, n, line) = lines.max_by_key(|(score, n, _)| (*score, std::cmp::Reverse(*n)))?;
    (score > 100).then(|| (n + 1, line.trim().chars().take(QUOTE).collect()))
}

/// The pairs of letters next to each other in a line.
fn pairs(line: &str) -> HashSet<(char, char)> {
    let letters: Vec<char> = (line.trim().chars().take(QUOTE * 2))
        .flat_map(char::to_lowercase)
        .collect();
    letters.windows(2).map(|pair| (pair[0], pair[1])).collect()
}
