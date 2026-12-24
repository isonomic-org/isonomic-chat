// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A message given back in a read-only view: its composer is hidden, so the
//! notice shows the words, and they go to the composer once the view can
//! be typed in again.

use super::*;

#[ui::test]
fn a_message_given_back_in_a_read_only_view_shows_in_the_notice(cx: &mut TestAppContext) {
    let (late, _) = two_versions(cx);
    let root = late.host.sessions()[0].clone();
    let fresh = view(cx, &late, None);
    late.hold_create.set(true);
    act(cx, &fresh, |view, cx| view.send("Hello?".into(), cx));
    act(cx, &fresh, |view, cx| {
        view.set_read_only(true, cx);
        view.load_now(root.clone(), cx)
    });
    late.release();
    cx.run_until_parked();
    let copy = ConversationCopy::default();
    let shown = "Your message wasn't sent because another conversation opened: \
        \u{201c}Hello?\u{201d}";
    cx.update(|cx| {
        let fresh = fresh.read(cx);
        assert_eq!(fresh.notice().map(|n| n.as_ref()), Some(shown));
        assert_eq!(fresh.status_message().as_deref(), Some(shown));
    });
    // Drawn, the hidden composer stays empty.
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(fresh.read(cx).composer_text(cx).as_ref(), ""));
    // Once the view can be typed in, the words go back where you type.
    act(cx, &fresh, |view, cx| view.set_read_only(false, cx));
    cx.update(|cx| {
        let fresh = fresh.read(cx);
        assert_eq!(fresh.notice(), Some(&copy.send_returned));
        assert_eq!(fresh.composer_text(cx).as_ref(), "Hello?");
    });
}

#[ui::test]
fn the_files_of_a_message_given_back_go_back_with_it(cx: &mut TestAppContext) {
    let (late, _) = two_versions(cx);
    let root = late.host.sessions()[0].clone();
    let fresh = view(cx, &late, None);
    let store = Rc::new(conversation_host::MemoryFiles::new());
    act(cx, &fresh, |view, cx| view.set_files(store.clone(), cx));
    late.hold_create.set(true);
    let mut prompt = conversation_model::Prompt::from("Hello?");
    prompt.files.push(conversation_model::schema::Attachment {
        blob: conversation_model::schema::BlobId::new("kept"),
        name: "long.log".into(),
        media_type: "text/plain".into(),
        bytes: 9_000,
        text: Some("one\n[Only the first 1 of 900 lines.]".into()),
    });
    let sent = prompt.clone();
    act(cx, &fresh, |view, cx| view.send_prompt(sent, cx));
    act(cx, &fresh, |view, cx| view.load_now(root.clone(), cx));
    late.release();
    cx.run_until_parked();
    let files = cx
        .update(|cx| fresh.read(cx).files().cloned())
        .expect("files");
    let cut = conversation_host::files::Cut::Lines { kept: 1, of: 900 };
    cx.update(|cx| {
        assert_eq!(fresh.read(cx).composer_text(cx).as_ref(), "Hello?");
        // Still said to be cut, and as it was sent.
        let back = files.read(cx).files();
        assert_eq!(back[0].1, "long.log");
        assert_eq!(back[0].2, conversation_ui::FileState::Ready(Some(cut)));
    });
    let again = cx.update(|cx| files.update(cx, |files, cx| files.take("Hello?".into(), cx)));
    assert_eq!(again, prompt);
}
