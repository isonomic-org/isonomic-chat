// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fitting the texts of a message's files into what its model reads.

/// What the files of one message share on a model on this computer, in
/// characters: about 1,500 tokens.
pub const LOCAL_BUDGET: usize = 6_000;
/// What they share on a hosted model: about 60,000 tokens.
pub const HOSTED_BUDGET: usize = 240_000;

/// How much of a text was kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    /// The lines kept, from the first.
    pub lines: usize,
    /// The lines there are.
    pub of: usize,
}

impl Cut {
    /// How much of a file's text went, from the text that went: what
    /// [`fit`] wrote in its last line.
    pub fn of_text(text: &str) -> Option<Self> {
        let last = text.lines().next_back()?;
        let (lines, of) = last
            .strip_prefix(NOTE_START)?
            .strip_suffix(NOTE_END)?
            .split_once(NOTE_MIDDLE)?;
        Some(Self {
            lines: lines.parse().ok()?,
            of: of.parse().ok()?,
        })
    }
}

const NOTE_START: &str = "[Only the first ";
const NOTE_MIDDLE: &str = " of ";
const NOTE_END: &str = " lines.]";

/// A file's text, as much of it as any message can carry, with its whole
/// size. Counting a large text takes a while: make one off the main thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileText {
    head: String,
    chars: usize,
    lines: usize,
}

impl FileText {
    /// What a message needs of `text`.
    pub fn new(text: &str) -> Self {
        let end = text.char_indices().nth(HOSTED_BUDGET);
        let end = end.map_or(text.len(), |(at, _)| at);
        Self {
            head: text[..end].to_owned(),
            chars: text.chars().count(),
            lines: text.lines().count(),
        }
    }
}

/// Cut `texts` so that together they take at most `budget` characters, and
/// never more than [`HOSTED_BUDGET`]. A short one is kept whole and what it
/// leaves goes to the others. A text is cut at the end of a line, and says
/// so in its last line, for the model. One long first line is cut inside.
pub fn fit(texts: &[&FileText], budget: usize) -> Vec<(String, Option<Cut>)> {
    let mut order: Vec<usize> = (0..texts.len()).collect();
    order.sort_by_key(|&at| texts[at].chars);
    let mut rooms = vec![0; texts.len()];
    let mut left = budget.min(HOSTED_BUDGET);
    for (done, &at) in order.iter().enumerate() {
        rooms[at] = texts[at].chars.min(left / (texts.len() - done));
        left -= rooms[at];
    }
    let each = texts.iter().zip(rooms);
    each.map(|(text, room)| match text.chars <= room {
        true => (text.head.clone(), None),
        false => {
            let (kept, cut) = first_lines(text, room);
            (kept, Some(cut))
        }
    })
    .collect()
}

fn note(cut: Cut) -> String {
    let Cut { lines, of } = cut;
    format!("{NOTE_START}{lines}{NOTE_MIDDLE}{of}{NOTE_END}")
}

fn first_lines(text: &FileText, room: usize) -> (String, Cut) {
    let (text, of) = (text.head.as_str(), text.lines);
    // The note is the longest when every line is counted in it.
    let room = room.saturating_sub(note(Cut { lines: of, of }).chars().count() + 1);
    let end = text.char_indices().nth(room);
    let end = end.map_or(text.len(), |(at, _)| at);
    let kept = match text[..end].rfind('\n') {
        Some(at) => &text[..at],
        None => &text[..end],
    };
    let cut = Cut {
        lines: kept.lines().count(),
        of,
    };
    (format!("{kept}\n{}", note(cut)), cut)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fit(texts: &[&str], budget: usize) -> Vec<(String, Option<Cut>)> {
        let texts: Vec<FileText> = texts.iter().map(|text| FileText::new(text)).collect();
        super::fit(&texts.iter().collect::<Vec<_>>(), budget)
    }

    #[test]
    fn what_fits_is_kept_whole() {
        assert_eq!(
            fit(&["a\nb", ""], 10),
            [("a\nb".into(), None), (String::new(), None)]
        );
        assert!(fit(&[], 10).is_empty());
    }

    #[test]
    fn a_long_text_is_cut_at_a_line_and_says_so() {
        let long: String = (1..=5_000).map(|n| format!("line {n}\n")).collect();
        let fitted = fit(&["short", &long], LOCAL_BUDGET);
        assert_eq!(fitted[0], ("short".into(), None));
        let (text, cut) = &fitted[1];
        let cut = cut.expect("it was cut");
        assert_eq!(cut.of, 5_000);
        assert_eq!(Cut::of_text(text), Some(cut));
        assert_eq!(Cut::of_text(&long), None);
        let last = format!(
            "line {}\n[Only the first {} of 5000 lines.]",
            cut.lines, cut.lines
        );
        assert!(text.ends_with(&last), "{}", &text[text.len() - 80..]);
        let all: usize = fitted.iter().map(|(text, _)| text.chars().count()).sum();
        assert!((LOCAL_BUDGET - 60..=LOCAL_BUDGET).contains(&all), "{all}");
    }

    #[test]
    fn many_files_and_one_endless_line_stay_inside() {
        let line = "\u{5e9}".repeat(50_000);
        let texts = vec![line.as_str(); 20];
        let fitted = fit(&texts, LOCAL_BUDGET);
        let all: usize = fitted.iter().map(|(text, _)| text.chars().count()).sum();
        assert!(all <= LOCAL_BUDGET, "{all}");
        assert!(
            fitted
                .iter()
                .all(|(text, cut)| cut.is_some() && text.starts_with('\u{5e9}'))
        );
    }
}
