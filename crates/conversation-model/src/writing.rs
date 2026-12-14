// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Calls the model is still writing: a show or ask call's input as it
//! streams in, from the live `tool_input` deltas that name the call and
//! its tool. Nothing here is the truth: the recorded call replaces it as
//! soon as it lands, and nothing acts on a call still being written. A
//! view uses it only to draw the component at its final size, filling in.

use crate::schema::{CallId, Value};

/// The most input text read for one call. Past it the call keeps the
/// input it had and waits for the recorded call.
pub const WRITING_MAX: usize = 64 * 1024;

/// A call whose input is still arriving.
#[derive(Clone, Debug, PartialEq)]
pub struct Writing {
    /// The call, by the id it will be recorded with.
    pub call: CallId,
    /// Its tool's name, such as `show_cards`.
    pub tool: String,
    /// The call's place in its step.
    pub block: u32,
    /// The input text so far, as the model wrote it.
    pub raw: String,
    /// The input as far as it reads: the text so far, closed off where it
    /// stops. `Null` until any of it reads.
    pub input: Value,
}

impl Writing {
    /// A call that has only just started.
    pub fn new(call: CallId, tool: String, block: u32) -> Self {
        Self {
            call,
            tool,
            block,
            raw: String::new(),
            input: Value::Null,
        }
    }

    /// Add a fragment of input text. Returns whether what reads changed.
    pub fn push(&mut self, text: &str) -> bool {
        if self.raw.len() + text.len() > WRITING_MAX {
            return false;
        }
        self.raw.push_str(text);
        match partial_input(&self.raw) {
            Some(input) if input != self.input => {
                self.input = input;
                true
            }
            _ => false,
        }
    }
}

/// What the start of a JSON text reads as: the text closed off where it
/// stops. A string being written ends where the text does; a key, a
/// number or a word cut short is left out, with the comma before it.
/// `None` when nothing reads yet, or the text is not JSON.
pub fn partial_input(raw: &str) -> Option<Value> {
    let mut scan = Scan::default();
    for (at, ch) in raw.char_indices() {
        scan.step(at, ch);
        if scan.broken {
            return None;
        }
    }
    let mut candidates = Vec::new();
    // The whole text, a value string closed where it stops.
    let mut whole = raw.to_owned();
    if scan.in_string {
        if scan.string_is_key || scan.escape {
            whole.clear();
        } else {
            whole.push('"');
        }
    }
    if !whole.is_empty() {
        candidates.push(close(&whole, &scan.stack));
    }
    // Else, the text up to the last whole value or open bracket.
    if let Some((at, stack)) = &scan.good {
        candidates.push(close(&raw[..*at], stack));
    }
    candidates
        .iter()
        .find_map(|text| serde_json::from_str::<Value>(text).ok())
}

/// The text with its open brackets closed, innermost first.
fn close(text: &str, stack: &[char]) -> String {
    let mut out = text.trim_end().to_owned();
    if out.ends_with(',') || out.ends_with(':') {
        out.pop();
    }
    for open in stack.iter().rev() {
        out.push(if *open == '{' { '}' } else { ']' });
    }
    out
}

/// Where a scan of JSON text stands.
#[derive(Default)]
struct Scan {
    /// The brackets open, outermost first.
    stack: Vec<char>,
    in_string: bool,
    escape: bool,
    /// Whether the string being read is an object's key.
    string_is_key: bool,
    /// Whether the next string in the innermost object is a key.
    expect_key: bool,
    /// The end of the last whole value or open bracket, and the brackets
    /// open there.
    good: Option<(usize, Vec<char>)>,
    /// Whether a bare word or number is being read.
    in_word: bool,
    /// The text cannot be JSON.
    broken: bool,
}

impl Scan {
    fn step(&mut self, at: usize, ch: char) {
        if self.in_string {
            match (self.escape, ch) {
                (true, _) => self.escape = false,
                (false, '\\') => self.escape = true,
                (false, '"') => {
                    self.in_string = false;
                    if !self.string_is_key {
                        self.mark(at + 1);
                    }
                }
                _ => {}
            }
            return;
        }
        if self.in_word && !(ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '+')) {
            self.in_word = false;
            self.mark(at);
        }
        match ch {
            '{' | '[' => {
                self.stack.push(ch);
                self.expect_key = ch == '{';
                self.mark(at + 1);
            }
            '}' | ']' => {
                let open = if ch == '}' { '{' } else { '[' };
                if self.stack.pop() != Some(open) {
                    self.broken = true;
                    return;
                }
                self.expect_key = false;
                self.mark(at + 1);
            }
            '"' => {
                self.in_string = true;
                self.string_is_key = self.expect_key && self.stack.last() == Some(&'{');
                self.expect_key = false;
            }
            ',' => self.expect_key = self.stack.last() == Some(&'{'),
            ':' => self.expect_key = false,
            c if c.is_whitespace() => {}
            c if c.is_ascii_alphanumeric() || c == '-' => self.in_word = true,
            _ => self.broken = true,
        }
    }

    /// A whole value, or an open bracket, ends at `at`.
    fn mark(&mut self, at: usize) {
        self.good = Some((at, self.stack.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reads(raw: &str) -> Option<String> {
        partial_input(raw).map(|v| serde_json::to_string(&v).unwrap())
    }

    #[test]
    fn a_value_string_reads_as_far_as_it_is_written() {
        assert_eq!(
            reads(r#"{"title": "Three la"#).as_deref(),
            Some(r#"{"title":"Three la"}"#)
        );
    }

    #[test]
    fn a_key_cut_short_is_left_out() {
        assert_eq!(
            reads(r#"{"title": "A", "fallb"#).as_deref(),
            Some(r#"{"title":"A"}"#)
        );
        assert_eq!(
            reads(r#"{"title": "A", "cards": "#).as_deref(),
            Some(r#"{"title":"A"}"#)
        );
    }

    #[test]
    fn arrays_and_objects_close_innermost_first() {
        assert_eq!(
            reads(r#"{"cards": [{"title": "Kite"}, {"title": "Ar"#).as_deref(),
            Some(r#"{"cards":[{"title":"Kite"},{"title":"Ar"}]}"#)
        );
    }

    #[test]
    fn a_number_or_word_cut_short_waits() {
        assert_eq!(reads(r#"{"a": 1, "b": tr"#).as_deref(), Some(r#"{"a":1}"#));
        assert_eq!(reads(r#"{"a": 12"#).as_deref(), Some(r#"{"a":12}"#));
    }

    #[test]
    fn nothing_reads_from_nothing_or_from_what_is_not_json() {
        assert_eq!(reads(""), None);
        assert_eq!(reads("   "), None);
        assert_eq!(reads("{]"), None);
        assert_eq!(reads("<html>"), None);
    }

    #[test]
    fn an_escape_cut_short_waits_for_its_character() {
        assert_eq!(
            reads(r#"{"a": "x", "b": "line\"#).as_deref(),
            Some(r#"{"a":"x"}"#)
        );
    }

    #[test]
    fn input_past_the_limit_is_not_read() {
        let mut writing = Writing::new(CallId::new("c1"), "show_cards".into(), 0);
        assert!(writing.push(r#"{"title": "A"#));
        let long = "x".repeat(WRITING_MAX);
        assert!(!writing.push(&long));
        assert_eq!(writing.raw, r#"{"title": "A"#);
    }
}
