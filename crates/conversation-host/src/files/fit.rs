// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fitting the texts of a message's files into what its model reads.

/// What the files of one message share on a model on this computer, in
/// characters: about 1,500 tokens.
pub const LOCAL_BUDGET: usize = 6_000;
/// What they share on a hosted model: about 60,000 tokens.
pub const HOSTED_BUDGET: usize = 240_000;
/// The most characters a message's own words hold. Where they and its
/// files' texts are mostly one byte each, as in English, they fit the 1 MiB
/// the engine takes in one request; text of wider characters may not, and
/// the engine refuses it in words. The composer holds send past it, and
/// keeps the words.
pub const WORDS_MOST: usize = 200_000;

/// How much of a text was kept, from its start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cut {
    /// Whole lines.
    Lines {
        /// Those kept.
        kept: usize,
        /// Those there are.
        of: usize,
    },
    /// Part of its first line, which is longer than the room there was.
    Characters {
        /// Those kept.
        kept: usize,
        /// Those there are in the whole text.
        of: usize,
    },
}

impl Cut {
    /// How much of a file's text went, from the text that went: what
    /// [`fit`] wrote in its last line.
    pub fn of_text(text: &str) -> Option<Self> {
        split_note(text).map(|(_, cut)| cut)
    }

    /// It as [`fit`] writes it in a text's last line.
    pub fn note(self) -> String {
        note(self)
    }
}

const NOTE_START: &str = "[Only the first ";
const NOTE_MIDDLE: &str = " of ";
const LINES_END: &str = " lines.]";
const CHARACTERS_END: &str = " characters.]";

fn note(cut: Cut) -> String {
    let (kept, of, end) = match cut {
        Cut::Lines { kept, of } => (kept, of, LINES_END),
        Cut::Characters { kept, of } => (kept, of, CHARACTERS_END),
    };
    format!("{NOTE_START}{kept}{NOTE_MIDDLE}{of}{end}")
}

/// A cut text without its note, and what the note says. Nothing follows a
/// note, not even the end of its line.
fn split_note(text: &str) -> Option<(&str, Cut)> {
    let (body, last) = text.rsplit_once('\n').unwrap_or(("", text));
    let counts = last.strip_prefix(NOTE_START)?;
    let read = |counts: &str| {
        let (kept, of) = counts.split_once(NOTE_MIDDLE)?;
        Some((kept.parse().ok()?, of.parse().ok()?))
    };
    let cut = if let Some(counts) = counts.strip_suffix(LINES_END) {
        read(counts).map(|(kept, of)| Cut::Lines { kept, of })
    } else {
        let counts = counts.strip_suffix(CHARACTERS_END)?;
        read(counts).map(|(kept, of)| Cut::Characters { kept, of })
    };
    cut.map(|cut| (body, cut))
}

/// A file's text, as much of it as any message can carry, with its whole
/// size. Counting a large text takes a while: make one off the main thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileText {
    head: String,
    /// Whether `head`, cut before, ends inside its first line.
    inside: bool,
    /// The characters in `head`.
    held: usize,
    /// Whether that is the whole text.
    whole: bool,
    /// The characters and the lines of the whole text; the characters are
    /// not known of one that was cut at a line before.
    chars: Option<usize>,
    lines: usize,
}

impl FileText {
    /// What a message needs of `text`.
    pub fn new(text: &str) -> Self {
        let end = text.char_indices().nth(HOSTED_BUDGET);
        let head = &text[..end.map_or(text.len(), |(at, _)| at)];
        Self {
            head: head.to_owned(),
            inside: false,
            held: head.chars().count(),
            whole: end.is_none(),
            chars: Some(text.chars().count()),
            lines: text.lines().count(),
        }
    }

    /// The text of a message that was not sent after all, as [`fit`] made
    /// it. What was cut off stays off, and is still counted.
    pub fn again(text: &str) -> Self {
        let Some((body, cut)) = split_note(text) else {
            return Self::new(text);
        };
        let (chars, lines) = match cut {
            Cut::Lines { of, .. } => (None, of),
            Cut::Characters { of, .. } => (Some(of), 1),
        };
        Self {
            head: body.to_owned(),
            inside: matches!(cut, Cut::Lines { kept: 0, .. }),
            held: body.chars().count(),
            whole: false,
            chars,
            lines,
        }
    }

    /// The most room it can use: a cut one has its note.
    fn wants(&self) -> usize {
        match self.whole {
            true => self.held,
            false => self.held + 1 + self.longest_note(),
        }
    }

    fn longest_note(&self) -> usize {
        let chars = self.chars.unwrap_or_default();
        let lines = self.lines;
        let notes = [
            note(Cut::Lines {
                kept: lines,
                of: lines,
            }),
            note(Cut::Characters {
                kept: chars,
                of: chars,
            }),
        ];
        notes.iter().map(String::len).max().unwrap_or_default()
    }

    fn cut_to(&self, room: usize) -> (String, Cut) {
        let room = room.saturating_sub(self.longest_note() + 1);
        let end = self.head.char_indices().nth(room);
        let end = end.map_or(self.head.len(), |(at, _)| at);
        let kept = &self.head[..end];
        // What was cut at a line before still ends at one.
        let ends_a_line = end == self.head.len() && self.chars.is_none() && !self.inside;
        let line_end = match ends_a_line {
            true => Some(end),
            false => kept.rfind('\n'),
        };
        let (kept, cut) = match (line_end, self.chars) {
            (Some(at), _) => {
                let kept = &kept[..at];
                // Empty lines at the end count too.
                let lines = kept.matches('\n').count() + 1;
                (
                    kept,
                    Cut::Lines {
                        kept: lines,
                        of: self.lines,
                    },
                )
            }
            (None, Some(of)) => {
                let chars = kept.chars().count();
                (kept, Cut::Characters { kept: chars, of })
            }
            // Part of a line, of a text whose size is not known any more.
            (None, None) => (
                kept,
                Cut::Lines {
                    kept: 0,
                    of: self.lines,
                },
            ),
        };
        (format!("{kept}\n{}", note(cut)), cut)
    }
}

/// Cut `texts` so that together they take at most `budget` characters, and
/// never more than [`HOSTED_BUDGET`]. A short one is kept whole and what it
/// leaves goes to the others. A text is cut at the end of a line, and says
/// so in its last line, for the model. A first line longer than the room is
/// cut inside, and says how many characters are left of the text.
pub fn fit(texts: &[&FileText], budget: usize) -> Vec<(String, Option<Cut>)> {
    let mut order: Vec<usize> = (0..texts.len()).collect();
    order.sort_by_key(|&at| texts[at].wants());
    let mut rooms = vec![0; texts.len()];
    let mut left = budget.min(HOSTED_BUDGET);
    for (done, &at) in order.iter().enumerate() {
        rooms[at] = texts[at].wants().min(left / (texts.len() - done));
        left -= rooms[at];
    }
    let each = texts.iter().zip(rooms);
    each.map(|(text, room)| match text.whole && text.held <= room {
        true => {
            let mut whole = text.head.clone();
            // Its own last line may read like the note of a cut.
            if Cut::of_text(&whole).is_some() {
                whole.push('\n');
            }
            (whole, None)
        }
        false => {
            let (kept, cut) = text.cut_to(room);
            (kept, Some(cut))
        }
    })
    .collect()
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
        let Cut::Lines { kept, of: 5_000 } = cut else {
            panic!("{cut:?}");
        };
        assert_eq!(Cut::of_text(text), Some(cut));
        assert_eq!(Cut::of_text(&long), None);
        let last = format!("line {kept}\n[Only the first {kept} of 5000 lines.]");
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
    #[test]
    fn a_line_cut_inside_never_says_it_went_whole() {
        let line = "x".repeat(40_002);
        for text in [line.clone(), format!("{line}\nb\nc")] {
            let (kept, cut) = fit(&[&text], LOCAL_BUDGET).remove(0);
            let Some(Cut::Characters { kept: n, of }) = cut else {
                panic!("{cut:?}");
            };
            assert_eq!(of, text.chars().count());
            assert_eq!(kept.split_once('\n').expect("a note").0.len(), n);
            let note = format!("[Only the first {n} of {of} characters.]");
            assert!(kept.ends_with(&note), "{}", &kept[kept.len() - 60..]);
            assert_eq!(Cut::of_text(&kept), cut);
        }
    }

    #[test]
    fn a_text_put_back_and_cut_again_keeps_its_count() {
        let long: String = (1..=50_000).map(|n| format!("{n}\n")).collect();
        let (sent, first) = fit(&[&long], LOCAL_BUDGET).remove(0);
        let back = FileText::again(&sent);
        assert_eq!(
            super::fit(&[&back], LOCAL_BUDGET),
            [(sent.clone(), first)],
            "nothing more is cut when there is room"
        );
        let other = FileText::new(&long);
        let (text, cut) = super::fit(&[&back, &other], LOCAL_BUDGET).remove(0);
        let Some(Cut::Lines { kept, of: 50_000 }) = cut else {
            panic!("{cut:?}");
        };
        assert!(text.contains(&format!("\n{kept}\n[Only")), "{kept}");
        assert_eq!(text.matches("[Only").count(), 1);

        let line = "x".repeat(40_002);
        let (sent, cut) = fit(&[&line], LOCAL_BUDGET).remove(0);
        let back = FileText::again(&sent);
        assert_eq!(super::fit(&[&back], LOCAL_BUDGET), [(sent, cut)]);
    }

    #[test]
    fn a_text_cut_three_times_still_says_part_of_a_line() {
        let lines = "y".repeat(3_000) + &"\nmore".repeat(12);
        let mut text = FileText::new(&lines);
        for (budget, whole) in [(3_050, true), (2_000, false), (1_000, false)] {
            let (cut, how) = super::fit(&[&text], budget).remove(0);
            let Some(Cut::Lines { kept, of: 13 }) = how else {
                panic!("{how:?}");
            };
            assert_eq!(kept > 0, whole, "{budget}");
            text = FileText::again(&cut);
        }
    }

    #[test]
    fn a_whole_text_that_ends_like_a_note_is_not_cut() {
        let text = "a\n[Only the first 3 of 9 lines.]";
        let (whole, cut) = fit(&[text], LOCAL_BUDGET).remove(0);
        assert_eq!((cut, Cut::of_text(&whole)), (None, None));
        assert_eq!(whole.trim_end(), text);
    }
}
