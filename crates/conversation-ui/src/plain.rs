// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Names made for code, such as a tool's `create_task` or a field's
//! `dueDate`, in the words a person reads: "Create task", "Due date".

/// A name as a label: its words apart, the first with a capital.
pub(crate) fn label(name: &str) -> String {
    let phrase = phrase(name);
    let mut letters = phrase.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => name.to_owned(),
    }
}

/// A name inside a sentence: its words apart, in small letters, save a
/// word written all in capitals (an initialism such as `URL`).
pub(crate) fn phrase(name: &str) -> String {
    let words = words(name);
    if words.is_empty() {
        return name.to_owned();
    }
    words
        .iter()
        .map(|word| match is_initialism(word) {
            true => word.clone(),
            false => word.to_lowercase(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_initialism(word: &str) -> bool {
    word.chars().count() > 1 && word.chars().all(|c| c.is_uppercase() || c.is_ascii_digit())
}

/// The words of a name: split at anything not a letter or digit, and
/// at case boundaries (`listFiles`, `HTTPServer`).
fn words(name: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut last: Option<char> = None;
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        if !c.is_alphanumeric() {
            words.extend((!word.is_empty()).then(|| std::mem::take(&mut word)));
            last = None;
            continue;
        }
        // Keep the last capital with the word it starts, as in URL + Path.
        let starts_word = chars.peek().is_some_and(|next| next.is_lowercase());
        let turns = c.is_uppercase()
            && last.is_some_and(|l| l.is_lowercase() || l.is_numeric() || starts_word);
        if turns && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        word.push(c);
        last = Some(c);
    }
    words.extend((!word.is_empty()).then_some(word));
    words
}

#[cfg(test)]
mod tests {
    use super::{label, phrase};

    #[test]
    fn code_names_read_as_words() {
        assert_eq!(label("create_task"), "Create task");
        assert_eq!(label("list_files"), "List files");
        assert_eq!(label("dueDate"), "Due date");
        assert_eq!(label("title"), "Title");
        assert_eq!(label("files.read"), "Files read");
        assert_eq!(label("Make"), "Make");
        assert_eq!(label("open_URL"), "Open URL");
        assert_eq!(phrase("create_task"), "create task");
        assert_eq!(phrase("fetchURL"), "fetch URL");
        assert_eq!(phrase("HTTPServer"), "HTTP server");
        assert_eq!(label("fetchURLPath"), "Fetch URL path");
        assert_eq!(label("API_key"), "API key");
        assert_eq!(phrase("listS3Buckets"), "list S3 buckets");
    }

    #[test]
    fn a_name_with_no_words_stays_as_it_is() {
        assert_eq!(label("__"), "__");
        assert_eq!(label(""), "");
        assert_eq!(phrase("__"), "__");
    }
}
