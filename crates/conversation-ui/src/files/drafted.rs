// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The files of a message that was being written when the app went away:
//! kept with the draft, and read again from the kept bytes.

use super::keep::failed;
use super::{Attachments, Item, Read, Source, State};
use conversation_host::FileStore;
use conversation_host::files::{FileText, read_file};
use conversation_model::schema::Attachment;
use std::rc::Rc;
use ui::AsyncApp;
use ui::prelude::*;

impl Attachments {
    /// Leave the files where they are when this goes: a draft names them.
    pub(crate) fn set_drafted(&mut self, drafted: bool) {
        self.drafted = drafted;
    }

    /// The files whose bytes are kept, for a draft: without their texts.
    pub(crate) fn kept(&self) -> Vec<Attachment> {
        let kept = self.items.iter().filter_map(|item| match &item.state {
            State::Ready(read, blob) => Some(Attachment {
                blob: blob.clone(),
                name: item.name.clone(),
                media_type: read.media_type.clone(),
                bytes: read.size,
                text: None,
            }),
            State::Refused(_) => None,
            _ => match &item.from {
                Source::Kept(file) => Some(file.clone()),
                Source::Path(_) => None,
            },
        });
        kept.collect()
    }

    /// Put the files of a draft back, before any added since, and read them.
    pub(crate) fn restore(&mut self, files: Vec<Attachment>, cx: &mut Context<Self>) {
        let since: Vec<Item> = std::mem::take(&mut self.items);
        for file in files {
            self.push(file.name.clone(), Source::Kept(file));
        }
        self.items.extend(since);
        self.pump(cx);
        self.changed(cx);
    }
}

/// Read a kept file again off the main thread.
pub(super) async fn read(store: &Rc<dyn FileStore>, file: &Attachment, cx: &mut AsyncApp) -> State {
    let bytes = match store.get(&file.blob).await {
        Ok(bytes) => bytes,
        Err(error) => return failed("get", error.code),
    };
    let (name, size) = (file.name.clone(), file.bytes);
    let found = cx.background_executor().spawn(async move {
        read_file(&name, &bytes).map(|found| Read {
            text: FileText::new(&found.text),
            media_type: found.media_type,
            size,
        })
    });
    match found.await {
        Ok(read) => State::Ready(read, file.blob.clone()),
        Err(why) => State::Refused(why),
    }
}
