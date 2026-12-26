// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Many chats in one sitting. An engine lets an app hold only so many
//! streams of updates, so chats out of sight let go of theirs, and of their
//! memory, and read their log again when opened.

extern crate ui as gpui;

#[path = "support/run.rs"]
#[allow(dead_code)]
mod run;

use conversation_host::ScriptedReply;
use run::{Run, setup};
use ui::{SharedString, TestAppContext};

const CHATS: usize = 20;

#[ui::test]
fn many_chats_hold_few_streams_and_each_reads_the_same_again(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    for n in 0..CHATS {
        if n > 0 {
            chat.click(cx, "chat-new");
        }
        host.script(ScriptedReply::text(format!("Reply {n}.")));
        chat.ask(cx, &format!("Ask {n}"));
        chat.answered(cx);
    }
    assert_eq!(chat.rows(cx).len(), CHATS);
    let open = |cx: &mut TestAppContext| {
        let rows = chat.rows(cx);
        cx.update(|cx| {
            let shell = chat.shell.read(cx);
            let id = |row: &ui::ElementId| {
                let id = row.to_string();
                SharedString::from(id.trim_start_matches("chat-row-").to_owned())
            };
            rows.iter()
                .filter(|row| shell.thread(&id(row)).is_some())
                .count()
        })
    };
    assert!(open(cx) <= 9, "{} chats kept open", open(cx));
    // The chats shown last are the ones kept, named by the host or not.
    let rows = chat.rows(cx);
    cx.update(|cx| {
        let shell = chat.shell.read(cx);
        for row in &rows[..4] {
            let id = row.to_string();
            let id = SharedString::from(id.trim_start_matches("chat-row-").to_owned());
            assert!(
                shell.thread(&id).is_some(),
                "{id} was shown lately and rested"
            );
        }
    });
    // Two streams for each open chat: its view's and the tools'.
    assert!(host.following() <= 18, "{} streams open", host.following());

    // Every chat, opened again, reads as it was written.
    // Opened from the shell: twenty rows run past the sidebar's foot.
    for row in chat.rows(cx) {
        let id = SharedString::from(row.to_string().trim_start_matches("chat-row-").to_owned());
        chat.act(cx, |window, cx| {
            chat.shell
                .update(cx, |shell, cx| shell.open_session(id, window, cx))
        });
        let read = chat.reads(cx);
        assert_eq!(read.len(), 1, "{read:?}");
        let n = read[0].0.trim_start_matches("Ask ");
        assert_eq!(read[0].1.trim(), format!("Reply {n}."));
    }
    assert!(open(cx) <= 9 && host.following() <= 18);
}
