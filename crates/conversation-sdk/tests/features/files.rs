// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Files that go with a message, kept in the app's own blobs.

use crate::backend::{APP, Rig};
use crate::steps::*;
use conversation_host::files::{FileText, LOCAL_BUDGET, fit, read_file};
use conversation_host::{ConversationHost as _, FileStore as _};
use conversation_model::schema::Attachment;
use conversation_model::{Prompt, TurnState};
use conversation_sdk::SdkFiles;
use futures::FutureExt as _;

async fn attached(rig: &Rig, name: &str, bytes: &[u8]) -> Attachment {
    let read = read_file(name, bytes).expect("it is read");
    let files = SdkFiles::new(rig.app.blobs());
    let blob = within(60, files.put(&read.media_type, bytes.to_vec())).await;
    let (text, _) = fit(&[&FileText::new(&read.text)], LOCAL_BUDGET).remove(0);
    Attachment {
        blob: blob.expect("it is kept"),
        name: name.into(),
        media_type: read.media_type,
        bytes: bytes.len() as u64,
        text: Some(text),
    }
}

/// files.send
#[test]
fn a_table_of_200_lines_is_answered_from_and_is_still_there_afterwards() {
    let rig = Rig::new();
    rig.run(async {
        let (session, mut thread, mut updates) = rig.open().await;
        let mut table = String::from("item,shelf\n");
        for n in 1..200 {
            let item = if n == 120 {
                "lantern".into()
            } else {
                format!("item{n}")
            };
            table += &format!("{item},{}\n", n + 1000);
        }
        let mut file = attached(&rig, "stock.csv", table.as_bytes()).await;
        rig.script(|memory| {
            // Its agents look for blobs in a store of their own.
            use harness_host::BlobStore as _;
            let (kind, bytes) = (&file.media_type, table.clone().into_bytes());
            let put = memory.blobs.put(&APP.into(), &session, kind, bytes);
            file.blob = put.now_or_never().expect("at once").expect("it is kept");
            memory.model.text("1120");
        });
        let prompt = Prompt {
            text: "What is the shelf of the lantern in stock.csv? Reply in plain words, without \
                   any tool."
                .into(),
            files: vec![file.clone()],
        };
        let sent = rig.sdk.send(&session, prompt.blocks());
        within(30, sent).await.expect("the engine takes the file");
        rig.until(&mut thread, &mut updates, |t| over(t, 0)).await;
        let stood = where_it_stands(&thread);
        assert_eq!(thread.turns()[0].state, TurnState::Done, "{stood}");
        assert!(thread.turns()[0].reply().contains("1120"), "{stood}");

        // Read back from the log, as after a restart.
        let (mut again, mut log) = rig.follow(&session, 0).await;
        rig.until(&mut again, &mut log, |t| over(t, 0)).await;
        assert_eq!(again.turns()[0].files, [file]);
    });
}

/// files.let-go
#[test]
fn a_large_file_is_kept_whole_until_it_is_let_go() {
    let rig = Rig::new();
    rig.run(async {
        let log = "an ordinary line of a log\n".repeat(200_000);
        let file = attached(&rig, "server.log", log.as_bytes()).await;
        let blobs = rig.app.blobs();
        let kept = within(30, blobs.info(file.blob.as_str())).await;
        assert_eq!(kept.expect("it is kept").size, log.len() as u64);
        let gone = SdkFiles::new(rig.app.blobs()).delete(&file.blob);
        within(30, gone).await.expect("it is let go");
        let left = within(30, blobs.info(file.blob.as_str())).await;
        assert!(left.is_err(), "it is still there");
    });
}
