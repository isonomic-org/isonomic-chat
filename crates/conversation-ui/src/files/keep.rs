// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading one file off the main thread and keeping its bytes.

use super::{NAME_LIMIT, Read, State};
use conversation_host::files::{FILE_LIMIT, FileText, Refusal, read_file};
use conversation_host::{FileStore, HostError};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use ui::AsyncApp;

/// A file's name on one line, read in one direction: the model reads it
/// above the text.
pub(super) fn one_line(name: &str) -> String {
    let odd = |c: char| {
        c.is_control()
            || matches!(c, '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    let plain = name.chars().map(|c| if odd(c) { ' ' } else { c });
    plain.take(NAME_LIMIT).collect()
}

/// Read a file off the main thread, then keep its bytes.
pub(super) async fn keep(
    store: &Rc<dyn FileStore>,
    name: String,
    path: PathBuf,
    cx: &mut AsyncApp,
) -> State {
    let read = cx
        .background_executor()
        .spawn(async move { read_at(&name, &path) });
    let (read, bytes) = match read.await {
        Ok(read) => read,
        Err(Trouble::Refused(why)) => return State::Refused(why),
        Err(Trouble::Io(error)) => return failed("read", error.kind().to_string()),
    };
    match store.put(&read.media_type, bytes).await {
        Ok(blob) => State::Ready(read, blob),
        Err(HostError { code, .. }) => failed("keep", code),
    }
}

/// The file's name stays out of the log.
pub(super) fn failed(step: &str, code: String) -> State {
    log::warn!(target: "conversation_ui::files", step, code; "a file was not attached");
    State::Failed
}

enum Trouble {
    Refused(Refusal),
    Io(std::io::Error),
}

fn read_at(name: &str, path: &Path) -> Result<(Read, Vec<u8>), Trouble> {
    use std::io::Read as _;
    let file = std::fs::metadata(path).map_err(Trouble::Io)?;
    if file.is_dir() {
        return Err(Trouble::Refused(Refusal::Folder));
    }
    // A pipe or a device might never end.
    if !file.is_file() {
        return Err(Trouble::Refused(Refusal::Unreadable));
    }
    if file.len() > FILE_LIMIT {
        return Err(Trouble::Refused(Refusal::TooLarge));
    }
    // It may grow while it is read.
    let mut bytes = Vec::with_capacity(file.len() as usize);
    let open = std::fs::File::open(path).map_err(Trouble::Io)?;
    let mut open = open.take(FILE_LIMIT + 1);
    open.read_to_end(&mut bytes).map_err(Trouble::Io)?;
    let found = read_file(name, &bytes).map_err(Trouble::Refused)?;
    let read = Read {
        text: FileText::new(&found.text),
        media_type: found.media_type,
        size: bytes.len() as u64,
    };
    Ok((read, bytes))
}
