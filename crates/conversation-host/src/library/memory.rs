// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The files of every place in memory, for tests and dev windows.

use super::{LibraryFile, LibraryStore};
use crate::{HostError, HostFuture};
use conversation_model::schema::BlobId;
use futures::FutureExt as _;
use futures::future::ready;
use std::cell::RefCell;

/// Files kept in memory: the place, the file and its text.
#[derive(Default)]
pub struct MemoryLibrary {
    kept: RefCell<Vec<(String, LibraryFile, String)>>,
    failing: RefCell<Option<HostError>>,
}

impl MemoryLibrary {
    /// Answer every request with `error`, or answer again.
    pub fn fail(&self, error: Option<HostError>) {
        *self.failing.borrow_mut() = error;
    }

    /// Forget the files of a place, as an app does that deletes it.
    pub fn forget(&self, place: &str) {
        self.kept.borrow_mut().retain(|(of, ..)| of != place);
    }

    fn answer<T: 'static>(&self, answer: impl FnOnce() -> T) -> HostFuture<T> {
        let failing = self.failing.borrow().clone();
        ready(failing.map_or_else(|| Ok(answer()), Err)).boxed_local()
    }
}

impl LibraryStore for MemoryLibrary {
    fn files(&self, place: &str) -> HostFuture<Vec<LibraryFile>> {
        self.answer(|| {
            let kept = self.kept.borrow();
            let here = kept.iter().filter(|(of, ..)| of == place);
            here.map(|(_, file, _)| file.clone()).collect()
        })
    }

    fn text(&self, place: &str, file: &BlobId) -> HostFuture<Option<String>> {
        self.answer(|| {
            let kept = self.kept.borrow();
            let mut here = kept.iter().filter(|(of, ..)| of == place);
            let found = here.find(|(_, kept, _)| kept.file == *file);
            found.map(|(.., text)| text.clone())
        })
    }

    fn add(&self, place: &str, file: &LibraryFile, text: &str) -> HostFuture<()> {
        self.answer(|| {
            let row = (place.to_owned(), file.clone(), text.to_owned());
            self.kept.borrow_mut().push(row);
        })
    }

    fn remove(&self, place: &str, file: &BlobId) -> HostFuture<()> {
        self.answer(|| {
            let goes = |of: &str, kept: &LibraryFile| of == place && kept.file == *file;
            (self.kept.borrow_mut()).retain(|(of, kept, _)| !goes(of, kept));
        })
    }
}
