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

/// Cut `texts` so that together they take at most `budget` characters. A
/// short one is kept whole and what it leaves goes to the others. A text is
/// cut at the end of a line, and says so in its last line, for the model.
/// One long first line is cut inside.
pub fn fit(texts: &[&str], budget: usize) -> Vec<(String, Option<Cut>)> {
    let sizes: Vec<usize> = texts.iter().map(|text| text.chars().count()).collect();
    let mut order: Vec<usize> = (0..texts.len()).collect();
    order.sort_by_key(|&at| sizes[at]);
    let mut rooms = vec![0; texts.len()];
    let mut left = budget;
    for (done, &at) in order.iter().enumerate() {
        rooms[at] = sizes[at].min(left / (texts.len() - done));
        left -= rooms[at];
    }
    let each = texts.iter().zip(sizes).zip(rooms);
    each.map(|((text, size), room)| match size <= room {
        true => ((*text).to_owned(), None),
        false => {
            let (kept, cut) = first_lines(text, room);
            (kept, Some(cut))
        }
    })
    .collect()
}

fn note(cut: Cut) -> String {
    format!("[Only the first {} of {} lines.]", cut.lines, cut.of)
}

fn first_lines(text: &str, room: usize) -> (String, Cut) {
    let of = text.lines().count();
    // The note is the longest when every line is counted in it.
    let room = room.saturating_sub(note(Cut { lines: of, of }).chars().count() + 1);
    let end = text.char_indices().nth(room).map_or(text.len(), |(at, _)| at);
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

    #[test]
    fn what_fits_is_kept_whole() {
        assert_eq!(fit(&["a\nb", ""], 10), [("a\nb".into(), None), (String::new(), None)]);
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
        let last = format!("line {}\n[Only the first {} of 5000 lines.]", cut.lines, cut.lines);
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
        assert!(fitted.iter().all(|(text, cut)| cut.is_some() && text.starts_with('\u{5e9}')));
    }
}
