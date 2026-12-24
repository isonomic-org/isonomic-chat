// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the model wrote, drawn so that drawing it reaches nothing: no
//! image is loaded, and only a web or mail link can be clicked.

use std::sync::Arc;
use ui::component::text::TextView;
use ui::{App, ImageCacheError, ImageSource, Window};

/// The kinds of address a link may open. Another kind (a file, an app's own
/// scheme) could open something on the person's computer, so its words are
/// drawn as plain text.
const OPENS: [&str; 3] = ["https://", "http://", "mailto:"];

pub(crate) trait Contained {
    /// Draw this text as words the model wrote.
    fn contained(self) -> Self;
}

impl Contained for TextView {
    fn contained(self) -> Self {
        self.image_source(|_| no_image())
            .link(|link, _| opens(&link.url).then(|| link.clone()))
    }
}

fn opens(url: &str) -> bool {
    OPENS.iter().any(|kind| {
        url.get(..kind.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(kind))
    })
}

/// Nothing in the place of an image: loading one would tell its address,
/// with whatever the model wrote in it, to someone else.
fn no_image() -> ImageSource {
    let none = |_: &mut Window, _: &mut App| Some(Err(ImageCacheError::Asset("not loaded".into())));
    ImageSource::Custom(Arc::new(none))
}

#[cfg(test)]
mod tests {
    use super::opens;

    #[test]
    fn only_web_and_mail_links_open() {
        for url in [
            "https://a.example",
            "HTTP://a.example",
            "mailto:a@b.example",
        ] {
            assert!(opens(url), "{url}");
        }
        for url in [
            "file:///etc/hosts",
            "javascript:alert(1)",
            "smb://10.0.0.1/share",
            "app://open",
            " https://a.example",
            "/etc/hosts",
            "é",
            "",
        ] {
            assert!(!opens(url), "{url}");
        }
    }
}
