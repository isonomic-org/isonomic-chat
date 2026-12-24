// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A few lines of a text at a time, as a model reads them.

/// The most bytes one reading answers with: more would crowd the
/// conversation out of a small model.
const PAGE: usize = 8_000;
/// A longer line counts as several, so that all of it can be read.
const LINE: usize = 2_000;

/// The lines of `text`, the longest ones in parts.
fn lines(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    for mut line in text.lines() {
        while line.len() > LINE {
            let (part, rest) = line.split_at(line.floor_char_boundary(LINE));
            found.push(part);
            line = rest;
        }
        found.push(line);
    }
    found
}

/// At most `count` lines of `text` from the line `from` on, counted from 1,
/// under a line that names it and says what is left. `None` when it ends
/// before `from`.
pub(super) fn page(name: &str, text: &str, from: usize, count: usize) -> Result<String, usize> {
    let lines = lines(text);
    let from = from.max(1);
    let of = lines.len();
    let Some(rest) = lines.get(from - 1..).filter(|rest| !rest.is_empty()) else {
        return Err(of);
    };
    let mut size = 0;
    let fits = rest.iter().take(count.max(1)).take_while(|line| {
        size += line.len() + 1;
        size <= PAGE
    });
    let shown = &rest[..fits.count()];
    let to = from - 1 + shown.len();
    let mut head = name.to_owned();
    if from > 1 || to < of {
        head += &format!(", lines {from} to {to} of {of}");
    }
    if to < of {
        head += &format!(". Not all of it: read on with from_line {}.", to + 1);
    }
    Ok(format!("{head}\n\n{}", shown.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_is_read_once_page_after_page() {
        let text: String = (1..=5_000).map(|n| format!("line {n}\n")).collect();
        let (mut from, mut read) = (1, Vec::new());
        while let Ok(page) = page("a.txt", &text, from, usize::MAX) {
            let (head, body) = page.split_once("\n\n").expect("a head");
            assert!(body.len() <= PAGE, "{}", body.len());
            read.extend(body.lines().map(str::to_owned));
            let next = head.rsplit_once("from_line ").map(|(_, n)| n);
            let Some(next) = next else { break };
            from = next.trim_end_matches('.').parse().expect("a line");
        }
        assert_eq!(read, text.lines().collect::<Vec<_>>());
        assert_eq!(page("a.txt", &text, 5_001, 10), Err(5_000));
    }

    #[test]
    fn a_short_one_comes_whole_and_an_endless_line_in_parts() {
        assert_eq!(page("a", "x\n\ny", 0, 99).as_deref(), Ok("a\n\nx\n\ny"));
        assert_eq!(page("a", "", 1, 9), Err(0));
        let line = "\u{5e9}".repeat(30_000);
        let first = page("a", &line, 1, usize::MAX).expect("a page");
        assert!(
            first.starts_with("a, lines 1 to 3 of 30. "),
            "{}",
            &first[..60]
        );
        assert_eq!(lines(&line).concat(), line);
        let two = page("a", "1\n2\n3\n4", 2, 2);
        let head = "a, lines 2 to 3 of 4. Not all of it: read on with from_line 4.";
        assert_eq!(two, Ok(format!("{head}\n\n2\n3")));
    }
}
