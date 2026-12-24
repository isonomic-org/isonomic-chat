// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether the block editor holds all of a Markdown text. It writes back
//! only what it knows: a footnote or a link by name would be gone after one
//! word is typed. Such a text is changed as text.

use markdown::mdast::Node;
use markdown::{Constructs, ParseOptions, to_mdast};

/// A longer text is changed as text: the block editor has a limit of its
/// own, and is slow with one that long.
pub(super) const LONGEST: usize = 64 * 1024;

/// Whether `back`, which the block editor made of `text`, says the same,
/// however it is written. When in doubt it does not.
pub(super) fn holds(text: &str, back: &str) -> bool {
    // A formula, which reads as brackets once the backslash is gone.
    if text.contains("\\(") || text.contains("\\[") {
        return false;
    }
    let said = said(text);
    said.is_some() && said == self::said(back)
}

/// What a text says, as one line for each part of it; none when it has a
/// part the block editor does not know.
fn said(text: &str) -> Option<String> {
    let options = ParseOptions {
        constructs: Constructs {
            // Not front matter: the parser fails on a first rule without it.
            math_flow: true,
            math_text: true,
            ..Constructs::gfm()
        },
        ..ParseOptions::gfm()
    };
    let mut said = String::new();
    say(&to_mdast(text, &options).ok()?, &mut said)?;
    Some(said)
}

fn say(node: &Node, said: &mut String) -> Option<()> {
    let part = match node {
        Node::Root(_) => "root".to_owned(),
        Node::Paragraph(_) => "paragraph".to_owned(),
        Node::Blockquote(_) => "quote".to_owned(),
        Node::ThematicBreak(_) => "rule".to_owned(),
        Node::Break(_) => "break".to_owned(),
        Node::Emphasis(_) => "emphasis".to_owned(),
        Node::Strong(_) => "strong".to_owned(),
        Node::Delete(_) => "delete".to_owned(),
        Node::TableRow(_) => "row".to_owned(),
        Node::TableCell(_) => "cell".to_owned(),
        Node::Heading(heading) => format!("heading {}", heading.depth),
        Node::List(list) => format!("list {:?}", list.start),
        Node::ListItem(item) => format!("item {:?}", item.checked),
        Node::Table(table) => format!("table {:?}", table.align),
        Node::Link(link) => format!("link {:?} {:?}", link.url, link.title),
        Node::Image(image) => format!("image {:?} {:?} {:?}", image.url, image.alt, image.title),
        Node::InlineCode(code) => format!("code {:?}", code.value),
        Node::Code(code) => format!("block {:?} {:?} {:?}", code.lang, code.meta, code.value),
        // The end of a line is a space.
        Node::Text(text) => {
            let words: Vec<&str> = text.value.split_ascii_whitespace().collect();
            let edge = |at: Option<char>| at.is_some_and(|c| c.is_ascii_whitespace());
            let (start, end) = (text.value.chars().next(), text.value.chars().last());
            format!("text {} {:?} {}", edge(start), words.join(" "), edge(end))
        }
        _ => return None,
    };
    said.push_str(&part);
    said.push('\n');
    if let Some(children) = node.children() {
        children.iter().try_for_each(|child| say(child, said))?;
        said.push_str("end\n");
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::holds;
    use isonomic_editor::{Editor, Options};

    fn held(text: &str, cx: &mut ui::TestAppContext) -> bool {
        cx.update(|cx| {
            let back = Editor::from_markdown(text, Options::new(1), cx).markdown(cx);
            holds(text, &back)
        })
    }

    #[ui::test]
    fn what_the_block_editor_would_lose_is_changed_as_text(cx: &mut ui::TestAppContext) {
        cx.update(ui::init);
        for text in [
            "# Title\n\nSome *em*, __bold__ and `Vec<T>`.\nThe same line.\n\n- one\n  - two\n\n1. a\n1. b\n\n> quote\n",
            "- [ ] milk\n- [x] eggs\n\n### Three\n\n5 * 3 and a_b, see [x] and #1.\n",
            "```html\n<p>\n\n  $$ [^1]\n```\n\n|A|B|\n|-|:-:|\n|1|x_y|\n\n---\n\n[a](https://b.c/d_e) \u{5e9}\u{5dc}\u{5d5}\u{5dd}\n",
            "* star\n* two\n\nLine one  \nline two\\\nthree\n\n![alt](https://x.y/z.png)\n",
        ] {
            assert!(held(text, cx), "{text}");
        }
        for text in [
            "[site][1]\n\n[1]: https://a.b\n",
            "[site]\n\n[site]: https://a.b\n",
            "Text[^1].\n\n[^1]: Note\n",
            "<!-- note -->\n",
            "See <https://c.d>\n",
            "See https://a.b/c_d?x=1 now.\n",
            "[1] see [docs](https://a.b)\n",
            "[![ci](https://a.b/i.png)](https://a.b)\n",
            "a <br> b\n",
            "$$\na\nb\n$$\n",
            "so $x_1$ is\n",
            "so \\(x^2\\) is\n",
            "#### Four\n",
            "5. five\n6. six\n",
            "* a\n   1. i\n10. j\n",
            "- a\n\n  more of a\n\n- b\n",
            "1. A\n   - x\n2. B\n",
            "* [ ] milk\n* [x] eggs\n",
            "~a~\n",
            "One\n\n    code\n",
            "Head\n====\n",
            "Head\n---\n",
            "---\na: b\n---\n",
            "1) x\n2) y\n",
            "---\n- a\n\n  more of a\n",
            "~~~\ncode\n~~~\n",
        ] {
            assert!(!held(text, cx), "{text}");
        }
        for text in [
            "---\n\nIntro\n\n- one\n- two",
            "---\n\n> quote",
            "***\n\n- a",
        ] {
            assert!(held(text, cx), "{text}");
        }
    }
}
