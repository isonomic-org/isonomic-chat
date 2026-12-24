// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The files of a sent message: chips over its bubble, and the text of the
//! one the person opened.

use super::FilesCopy;
use conversation_host::files::Cut;
use conversation_model::Turn;
use conversation_model::schema::{self, BlobId};
use std::rc::Rc;
use ui::component::attachment::{
    Attachment, AttachmentContent, AttachmentDescription, AttachmentMedia, AttachmentTitle,
};
use ui::component::{h_flex, v_flex};
use ui::extra::code_block::CodeBlock;
use ui::prelude::*;
use ui::{AnyElement, App, SharedString, TestSupportExt as _, Window, div};

/// Opens or closes the text of a file.
pub(crate) type FileHandler = Rc<dyn Fn(BlobId, &mut Window, &mut App)>;

fn card(file: &schema::Attachment, copy: &FilesCopy) -> Attachment {
    let description = match file.text.as_deref().and_then(Cut::of_text) {
        Some(cut) => AttachmentDescription::new(copy.cut(cut)),
        None => AttachmentDescription::file(&file.name, file.bytes),
    };
    Attachment::new()
        .label(file.name.clone())
        .media(AttachmentMedia::file(&file.name))
        .content(
            AttachmentContent::new()
                .title(AttachmentTitle::new(file.name.clone()))
                .description(description),
        )
}

/// The files that went with the prompt of the turn at `index`, if any.
pub(crate) fn sent(
    index: usize,
    turn: &Turn,
    copy: &FilesCopy,
    on_file: Option<FileHandler>,
) -> Option<AnyElement> {
    let cards = turn.files.iter().enumerate().map(|(at, file)| {
        let mut card = card(file, copy).id("file");
        if let Some(open) = on_file.clone() {
            let blob = file.blob.clone();
            card = card.on_click(move |_, window, cx| open(blob.clone(), window, cx));
        }
        div()
            .id(SharedString::from(format!("sent-file-{index}-{at}")))
            .child(card)
            .test_support()
    });
    (!turn.files.is_empty()).then(|| {
        h_flex()
            .id(SharedString::from(format!("sent-files-{index}")))
            .w_full()
            .flex_wrap()
            .justify_end()
            .gap_2()
            .children(cards)
            .test_support()
            .into_any_element()
    })
}

/// The text of a file, as the model reads it. From the session's log, so it
/// shows whether or not the file is still kept.
pub(crate) fn text(file: &schema::Attachment, copy: &FilesCopy) -> AnyElement {
    let id = SharedString::from(format!("file-text-{}", file.blob.as_str()));
    let code = SharedString::from(format!("{id}-code"));
    v_flex()
        .id(id)
        .w_full()
        .min_w_0()
        .gap_4()
        .child(card(file, copy))
        .child(
            CodeBlock::new(code, file.text.clone().unwrap_or_default())
                // Every line shown is laid out each time it is drawn.
                .fold_after(crate::metrics::FILE_LINES),
        )
        .test_support()
        .into_any_element()
}
