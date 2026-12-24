// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Words as they are looked for: in lower case, without accents, and
//! nothing between them but a space. What was said and what is typed go
//! through the same, so that they meet.

use icu_normalizer::DecomposingNormalizerBorrowed;
use icu_normalizer::properties::CanonicalCombiningClassMapBorrowed;

/// How long a found line is at most, in characters.
const LINE: usize = 160;

/// Whether a letter is a word by itself, in writing without spaces.
fn alone(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}'
        | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}')
}

/// The words of a text, as they are looked for, with a space between them.
pub fn folded(text: &str) -> String {
    let marks = CanonicalCombiningClassMapBorrowed::new();
    let plain = DecomposingNormalizerBorrowed::new_nfkd().normalize(text);
    let mut folded = String::with_capacity(plain.len());
    let space = |folded: &mut String| {
        if !folded.is_empty() && !folded.ends_with(' ') {
            folded.push(' ');
        }
    };
    for c in plain.chars() {
        if marks.get_u8(c) != 0 {
            continue;
        }
        if !c.is_alphanumeric() {
            space(&mut folded);
        } else if alone(c) {
            space(&mut folded);
            folded.push(c);
            folded.push(' ');
        } else {
            for c in c.to_lowercase().filter(|c| marks.get_u8(*c) == 0) {
                // Written so only at the end of a word.
                folded.push(if c == '\u{3c2}' { '\u{3c3}' } else { c });
            }
        }
    }
    folded.truncate(folded.trim_end().len());
    folded
}

/// The words of what was typed.
pub fn words(typed: &str) -> Vec<String> {
    folded(typed)
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

/// How many of `words` a folded text has, or the beginning of.
fn has(folded: &str, words: &[String]) -> usize {
    let begins = |word: &&String| {
        folded
            .split(' ')
            .any(|said| said.starts_with(word.as_str()))
    };
    words.iter().filter(begins).count()
}

/// Whether a folded text has every one of `words`, or a word that begins so.
pub fn within(folded: &str, words: &[String]) -> bool {
    has(folded, words) == words.len()
}

/// Whether a text has every one of `words`, or a word that begins so.
pub fn holds(text: &str, words: &[String]) -> bool {
    within(&folded(text), words)
}

/// The line of a text that has the most of `words`, the first of them,
/// without the marks that style it, and cut around them when it is long.
pub fn line(text: &str, words: &[String]) -> String {
    let mut best = (0, "");
    for line in text.lines() {
        let found = has(&folded(line), words);
        if found > best.0 {
            best = (found, line);
            if found == words.len() {
                break;
            }
        }
    }
    let marks = |c: char| c.is_whitespace() || matches!(c, '#' | '>' | '*' | '-' | '|' | '`');
    let line = best
        .1
        .trim_matches(marks)
        .replace("**", "")
        .replace('`', "");
    if line.chars().count() <= LINE {
        return line;
    }
    // From a few words before the first one found.
    let mut starts = line.char_indices().filter(|(at, c)| {
        let before = line[..*at].chars().next_back();
        c.is_alphanumeric() && before.is_none_or(|before| !before.is_alphanumeric() || alone(*c))
    });
    let at = starts.find(|(at, _)| {
        let rest: String = line[*at..].chars().take(LINE).collect();
        let next = folded(&rest);
        let next = next.split(' ').next().unwrap_or_default();
        words.iter().any(|word| next.starts_with(word.as_str()))
    });
    let at = line[..at.map_or(0, |(at, _)| at)].chars().count();
    let from = at.saturating_sub(LINE / 4);
    let cut: String = line.chars().skip(from).take(LINE).collect();
    let (before, after) = (from > 0, from + LINE < line.chars().count());
    let dots = |cut: bool| if cut { "\u{2026}" } else { "" };
    format!("{}{}{}", dots(before), cut.trim(), dots(after))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_meet_whatever_their_case_accents_and_marks() {
        for (said, typed) in [
            ("Cr\u{e8}me BR\u{db}L\u{c9}E", "creme brulee"),
            ("creme brulee", "CR\u{c8}ME br\u{fb}"),
            (
                "the \u{5e9}\u{5c1}\u{5b8}\u{5dc}\u{5d5}\u{5b9}\u{5dd}",
                "\u{5e9}\u{5dc}\u{5d5}\u{5dd}",
            ),
            (
                "\u{39f}\u{394}\u{39f}\u{3a3}",
                "\u{3bf}\u{3b4}\u{3bf}\u{3c3}",
            ),
            ("see src/main.rs, don't", "main don't"),
            ("\u{6771}\u{4eac}\u{90fd}", "\u{4eac}\u{90fd}"),
            ("\u{ff21}\u{ff22}\u{ff23}", "abc"),
        ] {
            assert!(
                holds(said, &words(typed)),
                "{typed} in {said}: {}",
                folded(said)
            );
        }
        assert!(!holds("The launch", &words("launch plan")));
        assert!(!holds("relaunch", &words("launch")), "from a word's start");
        assert_eq!(words(" *** "), Vec::<String>::new());
    }

    #[test]
    fn the_line_that_has_them_is_shown() {
        let text = "Intro\n\n- **Launch** on `Monday`\n- Launch party plan\n";
        assert_eq!(line(text, &words("launch")), "Launch on Monday");
        assert_eq!(line(text, &words("launch plan")), "Launch party plan");
        let long = format!("{} the needle {}", "hay ".repeat(100), "more ".repeat(100));
        let shown = line(&long, &words("needle"));
        assert!(shown.contains("the needle more"), "{shown}");
        assert!(shown.starts_with('\u{2026}') && shown.ends_with('\u{2026}'));
        assert!(shown.chars().count() <= LINE + 2);
    }
}
