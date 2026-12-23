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

/// Input up to this long is read again on every fragment. Past it, it is
/// read again once it has grown by an eighth since it was last read, or
/// once it closes, so a call streamed in small pieces up to
/// [`WRITING_MAX`] costs work in proportion to its length, not its square.
const READ_EVERY: usize = 8 * 1024;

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
    /// The scan of `raw`, kept so each fragment is scanned once.
    scan: Scan,
    /// How long `raw` was when `input` was last read from it.
    read_at: usize,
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
            scan: Scan::default(),
            read_at: 0,
        }
    }

    /// Add a fragment of input text. Returns whether what reads changed.
    pub fn push(&mut self, text: &str) -> bool {
        if self.raw.len() + text.len() > WRITING_MAX {
            // At the limit: what is held reads in full, once.
            return !self.scan.broken && self.read_at < self.raw.len() && self.read();
        }
        let start = self.raw.len();
        self.raw.push_str(text);
        for (at, ch) in text.char_indices() {
            if self.scan.broken {
                break;
            }
            self.scan.step(start + at, ch);
        }
        if self.scan.broken {
            return false;
        }
        let len = self.raw.len();
        let closed = self.scan.stack.is_empty() && !self.scan.in_string;
        if len > READ_EVERY && !closed && len - self.read_at < self.read_at / 8 {
            return false;
        }
        self.read()
    }

    /// Read `input` from all of `raw`. Returns whether it changed.
    fn read(&mut self) -> bool {
        self.read_at = self.raw.len();
        match read(&self.raw, &self.scan) {
            Some(input) if input != self.input => {
                self.input = input;
                true
            }
            _ => false,
        }
    }
}

/// What the start of a JSON text reads as: the text closed off where it
/// stops. A string being written ends where the text does, before an escape
/// cut short; a key, a number or a word cut short is left out, with the
/// comma before it.
/// `None` when nothing reads yet, or the text is not JSON.
pub fn partial_input(raw: &str) -> Option<Value> {
    let mut scan = Scan::default();
    for (at, ch) in raw.char_indices() {
        scan.step(at, ch);
        if scan.broken {
            return None;
        }
    }
    read(raw, &scan)
}

/// What `raw` reads as, given its scan.
fn read(raw: &str, scan: &Scan) -> Option<Value> {
    let mut candidates = Vec::new();
    if !scan.in_string {
        // More digits may follow, and 12 of 120 is not the amount.
        if !raw.ends_with(|c: char| c.is_ascii_digit()) {
            candidates.push(close(raw, &scan.stack));
        }
    } else if !scan.string_is_key {
        // A value string, closed where it stops; an escape cut short is
        // left out.
        let escape = raw.rfind('\\').unwrap_or(raw.len());
        for text in [raw, &raw[..escape]] {
            candidates.push(close(&format!("{text}\""), &scan.stack));
        }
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
#[derive(Clone, Debug, Default, PartialEq)]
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
            '.' | '+' if self.in_word => {}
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
    fn a_string_ends_before_an_escape_cut_short() {
        for raw in [r#"{"title": "A\"#, r#"{"title": "A\u00"#] {
            assert_eq!(reads(raw).as_deref(), Some(r#"{"title":"A"}"#), "{raw}");
        }
    }

    #[test]
    fn a_number_or_word_cut_short_waits() {
        assert_eq!(reads(r#"{"a": 1, "b": 12"#).as_deref(), Some(r#"{"a":1}"#));
        assert_eq!(
            reads(r#"{"a": -1.5, "b": "x"#).as_deref(),
            Some(r#"{"a":-1.5,"b":"x"}"#)
        );
        assert_eq!(reads(r#"{"a": 1, "b": tr"#).as_deref(), Some(r#"{"a":1}"#));
    }

    #[test]
    fn nothing_reads_from_nothing_or_from_what_is_not_json() {
        assert_eq!(reads(""), None);
        assert_eq!(reads("   "), None);
        assert_eq!(reads("{]"), None);
        assert_eq!(reads("<html>"), None);
    }

    #[test]
    fn input_past_the_limit_is_not_read() {
        let mut writing = Writing::new(CallId::new("c1"), "show_cards".into(), 0);
        assert!(writing.push(r#"{"title": "A"#));
        let long = "x".repeat(WRITING_MAX);
        assert!(!writing.push(&long));
        assert_eq!(writing.raw, r#"{"title": "A"#);
    }

    /// The input of a call streamed a few bytes at a time up to the limit.
    fn long_call() -> String {
        let mut raw = String::from(r#"{"cards": ["#);
        let mut n = 0;
        while raw.len() < WRITING_MAX - 64 {
            if n > 0 {
                raw.push_str(", ");
            }
            raw.push_str(&format!(r#"{{"title": "Card {n}", "body": "Some words"}}"#));
            n += 1;
        }
        raw.push_str("]}");
        raw
    }

    #[test]
    fn pieces_read_as_the_whole_text_does() {
        let raw = r#"{"title": "Th\"ree", "cards": [{"a": 1}, {"b": [true, null]}]}"#;
        for size in [1, 2, 3, 7] {
            let mut writing = Writing::new(CallId::new("c1"), "show_cards".into(), 0);
            let chars: Vec<char> = raw.chars().collect();
            for piece in chars.chunks(size) {
                writing.push(&piece.iter().collect::<String>());
                if let Some(whole) = partial_input(&writing.raw) {
                    assert_eq!(writing.input, whole);
                }
            }
            assert_eq!(writing.input, serde_json::from_str::<Value>(raw).unwrap());
        }
    }

    #[test]
    fn a_long_call_in_small_pieces_is_read_in_full_once_it_closes() {
        let raw = long_call();
        let mut writing = Writing::new(CallId::new("c1"), "show_cards".into(), 0);
        let mut reads = 0;
        for piece in raw.as_bytes().chunks(4) {
            let before = writing.read_at;
            writing.push(std::str::from_utf8(piece).unwrap());
            reads += usize::from(writing.read_at != before);
        }
        assert_eq!(writing.input, serde_json::from_str::<Value>(&raw).unwrap());
        // Every fragment up to `READ_EVERY`, then a few dozen more: the
        // reading past it is linear in the input, not quadratic.
        assert!(reads < READ_EVERY / 4 + 64, "{reads} reads");
    }

    #[test]
    fn input_stopped_at_the_limit_reads_in_full() {
        let raw = long_call();
        let cut = &raw[..raw.len() - 2];
        let mut writing = Writing::new(CallId::new("c1"), "show_cards".into(), 0);
        for piece in cut.as_bytes().chunks(4) {
            writing.push(std::str::from_utf8(piece).unwrap());
        }
        writing.push(&"x".repeat(WRITING_MAX));
        assert_eq!(writing.read_at, cut.len());
        assert_eq!(Some(writing.input.clone()), partial_input(cut));
    }
}
