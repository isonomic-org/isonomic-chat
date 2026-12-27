// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What cannot go with a message, said above its field: each file that
//! was refused or failed, and files that could not be chosen.

use ui::component::attachment::{self as kit, AttachmentStatus};
use ui::component::h_flex;
use ui::prelude::*;
use ui::{AnyElement, SharedString, TestSupportExt as _, Window, div};

use super::{Attachments, Item, State};

impl Attachments {
    /// Files were asked for and could not be chosen: say so, until put
    /// away.
    fn unchosen(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let (name, words) = (self.copy.choose.clone(), self.copy.no_chooser.clone());
        let card = kit::Attachment::new()
            .id("file")
            .label(format!("{name}, {words}"))
            .status(AttachmentStatus::Failed)
            .media(kit::AttachmentMedia::file(&name))
            .content(
                kit::AttachmentContent::new()
                    .title(kit::AttachmentTitle::new(name))
                    .description(kit::AttachmentDescription::new(words)),
            )
            .on_remove(cx.listener(|this, _, _, cx| {
                this.unchosen = false;
                this.changed(cx);
            }));
        let frame = div().id("file-unchosen").max_w_full();
        self.unchosen
            .then(|| frame.child(card).test_support().into_any_element())
    }

    fn trouble(&self, item: &Item, cx: &Context<Self>) -> Option<AnyElement> {
        let (words, again) = match &item.state {
            State::Refused(why) => (self.copy.refused(*why), false),
            State::Failed => (self.copy.failed.clone(), true),
            _ => return None,
        };
        let id = item.id;
        let mut card = kit::Attachment::new()
            .id("file")
            .label(format!("{}, {words}", item.name))
            .status(AttachmentStatus::Failed)
            .media(kit::AttachmentMedia::file(&item.name))
            .content(
                kit::AttachmentContent::new()
                    .title(kit::AttachmentTitle::new(item.name.clone()))
                    .description(kit::AttachmentDescription::new(words)),
            )
            .on_remove(cx.listener(move |this, _, _, cx| this.remove(id, cx)));
        if again {
            card = card.on_retry(cx.listener(move |this, _, _, cx| this.retry(id, cx)));
        }
        // No wider than the column, so that a long line ends in an ellipsis.
        let frame = div()
            .id(SharedString::from(format!("file-trouble-{id}")))
            .max_w_full();
        Some(frame.child(card).test_support().into_any_element())
    }
}

impl Render for Attachments {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cards: Vec<_> = self
            .unchosen(cx)
            .into_iter()
            .chain(self.items.iter().filter_map(|i| self.trouble(i, cx)))
            .collect();
        h_flex()
            .id("file-troubles")
            .w_full()
            // Many at once scroll, and leave the field on screen.
            .max_h(crate::metrics::troubles_height())
            .overflow_y_scroll()
            .flex_wrap()
            .gap_2()
            .children(cards)
            .test_support()
    }
}
