// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The words about files that go with a message.

use conversation_host::files::{Cut, Refusal};
use ui::SharedString;

/// Every string a message's files show. The app may replace any of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilesCopy {
    /// A PDF, which nothing reads yet.
    pub pdf: SharedString,
    /// A picture, which no model sees yet.
    pub picture: SharedString,
    /// A file over the limit.
    pub too_large: SharedString,
    /// A folder.
    pub folder: SharedString,
    /// A file with no text in it.
    pub empty: SharedString,
    /// A file that is no text.
    pub unreadable: SharedString,
    /// A file that could not be read or kept; it can be tried again.
    pub failed: SharedString,
    /// What a pasted picture is called.
    pub pasted: SharedString,
    /// The add menu's way to choose files, as a card names it when it
    /// failed.
    pub choose: SharedString,
    /// Files can't be chosen: the computer offers no window to choose them
    /// in.
    pub no_chooser: SharedString,
    /// One file more than a message takes.
    pub too_many: SharedString,
    /// How much of a file goes; `{n}` lines of `{of}`.
    pub cut: SharedString,
    /// The same of a file cut inside a long line; `{n}` characters of
    /// `{of}`.
    pub cut_inside: SharedString,
}

impl Default for FilesCopy {
    fn default() -> Self {
        Self {
            pdf: "PDFs can't be read yet".into(),
            picture: "Pictures can't be read yet".into(),
            too_large: "Too large, over 32 MB".into(),
            folder: "Folders can't be attached".into(),
            empty: "No text in this file".into(),
            unreadable: "This type can't be read".into(),
            failed: "Couldn't read this file".into(),
            pasted: "Pasted picture".into(),
            choose: "Add files".into(),
            no_chooser: "Files can't be chosen here. Drop them on the chat instead".into(),
            too_many: "Too many files, over 50".into(),
            cut: "First {n} of {of} lines".into(),
            cut_inside: "First {n} of {of} characters".into(),
        }
    }
}

impl FilesCopy {
    pub(super) fn refused(&self, why: Refusal) -> SharedString {
        let words = match why {
            Refusal::Pdf => &self.pdf,
            Refusal::Picture => &self.picture,
            Refusal::TooLarge => &self.too_large,
            Refusal::Folder => &self.folder,
            Refusal::Empty => &self.empty,
            Refusal::TooMany => &self.too_many,
            Refusal::Unreadable => &self.unreadable,
        };
        words.clone()
    }

    /// How much of a file goes with the message, when not all of it does.
    pub fn cut(&self, cut: Cut) -> SharedString {
        let (words, kept, of) = match cut {
            Cut::Lines { kept, of } => (&self.cut, kept, of),
            Cut::Characters { kept, of } => (&self.cut_inside, kept, of),
        };
        let words = words.replace("{n}", &kept.to_string());
        words.replace("{of}", &of.to_string()).into()
    }
}
