// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A conversation as one Markdown text, to keep or to send to someone.

use crate::Turn;

/// What the two sides are called in it.
#[derive(Clone, Copy, Debug)]
pub struct Sides<'a> {
    /// The person.
    pub person: &'a str,
    /// Who replies.
    pub other: &'a str,
}

/// Write `turns` out under `title`: what the person sent with the names of
/// its files, what they were asked and answered, and the reply as it
/// stands. What was thought and which tools ran stay out.
pub fn written(title: &str, turns: &[Turn], sides: Sides) -> String {
    let title: Vec<&str> = title.split_whitespace().collect();
    let mut parts = Vec::new();
    if !title.is_empty() {
        parts.push(format!("# {}", title.join(" ")));
    }
    for turn in turns {
        let files = turn
            .files
            .iter()
            .map(|file| format!("- {}", line(&file.name)));
        let files = files.collect::<Vec<_>>().join("\n");
        side(&mut parts, sides.person, [closed(&turn.prompt), files]);
        let asked = turn.asks.iter().filter_map(|ask| {
            let answer = line(&ask.answer_text()?);
            let asked = [line(&ask.prompt), answer].into_iter();
            let asked: Vec<String> = asked.filter(|part| !part.is_empty()).collect();
            (!asked.is_empty()).then(|| format!("> {}", asked.join("\n>\n> ")))
        });
        let asked = asked.collect::<Vec<_>>().join("\n\n");
        side(&mut parts, sides.other, [asked, closed(&turn.reply())]);
    }
    let mut text = parts.join("\n\n");
    text.push('\n');
    text
}

/// Add what a side said, under its name; nothing if it said nothing.
fn side<const N: usize>(parts: &mut Vec<String>, name: &str, said: [String; N]) {
    let mut said = said.into_iter().filter(|part| !part.is_empty()).peekable();
    if said.peek().is_some() {
        parts.push(format!("## {name}"));
        parts.extend(said);
    }
}

/// On one line.
fn line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The text without empty lines around it. A block of code it leaves open,
/// as a stopped reply can, is closed, or it would take in all that follows.
fn closed(text: &str) -> String {
    let mut open: Option<(char, usize)> = None;
    for line in text.lines() {
        let (mark, count, rest) = fence(line);
        open = match open {
            None if count >= 3 && (mark == '~' || !rest.contains('`')) => Some((mark, count)),
            Some((of, least)) if mark == of && count >= least && rest.trim().is_empty() => None,
            open => open,
        };
    }
    let mut text = text.trim_end().trim_start_matches(['\r', '\n']).to_owned();
    if let Some((mark, count)) = open {
        text.push('\n');
        text.extend(std::iter::repeat_n(mark, count));
    }
    text
}

/// The run of fence marks a line begins with, and what is after it.
fn fence(line: &str) -> (char, usize, &str) {
    let marks = line.trim_start_matches(' ');
    let mark = marks.chars().next().unwrap_or(' ');
    if line.len() - marks.len() > 3 || !matches!(mark, '`' | '~') {
        return (' ', 0, line);
    }
    let rest = marks.trim_start_matches(mark);
    (mark, marks.len() - rest.len(), rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_of_code_left_open_is_closed() {
        for whole in [
            "",
            "a `b`",
            "```rs\nlet a;\n```",
            "~~~\n```\n~~~",
            "    ```\nx",
        ] {
            assert_eq!(closed(whole), whole);
        }
        assert_eq!(
            closed("\n````md\n```\nlet a;\n"),
            "````md\n```\nlet a;\n````"
        );
        assert_eq!(closed("~~~\n~~~ no"), "~~~\n~~~ no\n~~~");
    }
}
