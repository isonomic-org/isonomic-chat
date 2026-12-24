// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A conversation as one Markdown text, to keep or to send to someone.

use conversation_model::{Turn, TurnState};
use markdown::mdast::Node;
use markdown::{ParseOptions, to_mdast};

/// The words it needs beside what was said.
#[derive(Clone, Copy, Debug)]
pub struct WrittenCopy<'a> {
    /// The person.
    pub person: &'a str,
    /// Who replies.
    pub other: &'a str,
    /// Under a reply that did not load whole.
    pub incomplete: &'a str,
}

/// Write `turns` out under `title`: what the person sent with the names of
/// its files, what they were asked and answered, and the reply as it
/// stands, or why there is none. What was thought and which tools ran stay out.
pub fn written(title: &str, turns: &[Turn], copy: WrittenCopy) -> String {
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
        side(&mut parts, copy.person, [closed(&turn.prompt), files]);
        let asked = turn.asks.iter().filter_map(|ask| {
            let answer = line(&ask.answer_text()?);
            let asked = [line(&ask.prompt), answer].into_iter();
            let asked: Vec<String> = asked.filter(|part| !part.is_empty()).collect();
            (!asked.is_empty()).then(|| format!("> {}", asked.join("\n>\n> ")))
        });
        let asked = asked.collect::<Vec<_>>().join("\n\n");
        let incomplete = match turn.incomplete {
            true => format!("*{}*", copy.incomplete),
            false => String::new(),
        };
        let refused = match (&turn.refusal, &turn.state) {
            (None, TurnState::Refused(why)) => closed(why),
            _ => String::new(),
        };
        side(
            &mut parts,
            copy.other,
            [asked, closed(&turn.reply()), incomplete, refused],
        );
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
/// One in a list ends with the list.
fn closed(text: &str) -> String {
    let mut text = text.trim_end().trim_start_matches(['\r', '\n']).to_owned();
    if !text.contains("```") && !text.contains("~~~") {
        return text;
    }
    let followed = format!("{text}\n\n## .");
    let Ok(Node::Root(read)) = to_mdast(&followed, &ParseOptions::gfm()) else {
        return text;
    };
    if let Some(Node::Code(code)) = read.children.last()
        && let Some(at) = &code.position
        && let Some(opened) = followed.get(at.start.offset..)
        && let Some(mark @ ('`' | '~')) = opened.chars().next()
    {
        let count = opened.chars().take_while(|c| *c == mark).count();
        text.push('\n');
        text.extend(std::iter::repeat_n(mark, count));
    }
    text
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
            "- ```rs\n  let a;\n  ```\n\nafter",
            "1. step:\n   ```rs\n   let a;",
            "> ```\n> a",
        ] {
            assert_eq!(closed(whole), whole);
        }
        assert_eq!(
            closed("\n````md\n```\nlet a;\n"),
            "````md\n```\nlet a;\n````"
        );
        assert_eq!(closed("~~~\n~~~ no"), "~~~\n~~~ no\n~~~");
        assert_eq!(closed("- a\n\n  ```\n"), "- a\n\n  ```");
    }
}
