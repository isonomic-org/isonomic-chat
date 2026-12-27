// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the window for choosing files gives back, each way it can end.

use super::{Attachments, FilesCopy};
use conversation_host::MemoryFiles;
use std::rc::Rc;
use ui::TestAppContext;

fn attachments(cx: &mut TestAppContext) -> ui::Entity<Attachments> {
    cx.update(|cx| Attachments::collecting(Rc::new(MemoryFiles::new()), FilesCopy::default(), cx))
}

/// QA #215: no window opened is said; one that opened later, whether
/// chosen from or put away, ends that word.
#[ui::test]
fn files_that_could_not_be_chosen_are_said_until_a_window_opens(cx: &mut TestAppContext) {
    let files = attachments(cx);
    let unchosen = |cx: &mut TestAppContext| files.read_with(cx, |files, _| files.unchosen);

    files.update(cx, |files, cx| {
        files.answered(Some(Err(std::io::Error::other("no portal").into())), cx)
    });
    assert!(unchosen(cx), "a window that could not open is said");
    files.update(cx, |files, cx| files.answered(Some(Ok(None)), cx));
    assert!(!unchosen(cx), "a window put away ends it");

    files.update(cx, |files, cx| files.answered(None, cx));
    assert!(unchosen(cx), "a window that went away unanswered is said");
    let path = std::env::temp_dir().join(format!("chosen-{}.txt", std::process::id()));
    std::fs::write(&path, "Bring the slides.").expect("written");
    files.update(cx, |files, cx| {
        files.answered(Some(Ok(Some(vec![path.clone()]))), cx)
    });
    cx.run_until_parked();
    assert!(!unchosen(cx), "a choice ends it");
    let names: Vec<String> = files.read_with(cx, |files, _| {
        files.files().into_iter().map(|(_, name, _)| name).collect()
    });
    assert!(
        names.iter().any(|name| name.starts_with("chosen-")),
        "{names:?}"
    );
    let _ = std::fs::remove_file(&path);
}
