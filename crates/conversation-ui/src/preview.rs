// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A view document drawn live in the thread, in a frame the view cannot
//! change.
//!
//! The view's outside world is [`PreviewHost`]: it refuses everything a view
//! may ask (data, queries, calls, links, images, slots, notices, questions
//! and dialogs) and gives only the time. Links in its text go to that host
//! too, pictures are asked of it by name and never loaded from an address,
//! and its popups are drawn inside the frame. What the person types stays in
//! the frame's memory and is dropped with it.
//!
//! A new version of the document replaces the source of the same pane, so
//! nodes that are still there keep their state.

use crate::ConversationCopy;
use crate::metrics;
use std::cell::RefCell;
use std::rc::Rc;
use ui::component::{ActiveTheme as _, h_flex, v_flex};
use ui::prelude::*;
use ui::views::{Diagnostic, Effect, Host, HostError, Limits, MemoryStore, Severity, Time};
use ui::views::{ViewEvent, ViewPane};
use ui::{App, Entity, SharedString, Subscription, TestSupportExt as _, Window, div};

/// The host of a preview: it refuses every request and remembers the kind
/// of the last one it refused, so the frame can say so. The names a view
/// asks for are its own words, so the frame never repeats them: it would
/// read as the app talking.
#[derive(Debug, Default)]
pub struct PreviewHost {
    refused: RefCell<Option<String>>,
}

impl PreviewHost {
    /// The kind of the last thing the view asked for and did not get,
    /// such as "functions".
    pub fn last_refused(&self) -> Option<String> {
        self.refused.borrow().clone()
    }

    /// Forget what was refused, for a new version.
    pub fn forget(&self) {
        self.refused.borrow_mut().take();
    }

    fn refuse<T>(&self, kind: &str, name: &str) -> Result<T, HostError> {
        *self.refused.borrow_mut() = Some(kind.to_owned());
        Err(HostError::Denied(format!("{kind}: {name}")))
    }
}

impl Host for PreviewHost {
    fn data(&self, name: &str) -> Result<ui::views::Value, HostError> {
        self.refuse("data", name)
    }

    fn query(&self, name: &str, _: &ui::views::Value) -> Result<ui::views::Value, HostError> {
        self.refuse("queries", name)
    }

    fn call(&self, name: &str, _: &ui::views::Value) -> Result<ui::views::Value, HostError> {
        self.refuse("functions", name)
    }

    fn open(&self, target: &str) -> Result<(), HostError> {
        self.refuse("opening links", target)
    }

    fn image(&self, asset: &str) -> Result<std::sync::Arc<[u8]>, HostError> {
        self.refuse("images", asset)
    }

    fn slot(&self, name: &str) -> Result<(), HostError> {
        self.refuse("slots", name)
    }

    fn notify(&self, _: &str) -> Result<(), HostError> {
        self.refuse("notifications", "")
    }

    fn confirm(&self, _: &str) -> Result<(), HostError> {
        self.refuse("questions to the reader", "")
    }

    fn dialog(&self, title: &str) -> Result<(), HostError> {
        self.refuse("dialogs", title)
    }

    /// Popups (popovers, menus, tooltips, lists, calendars) stay inside
    /// the frame; dialogs, questions and notices are refused above.
    fn contain_overlays(&self) -> bool {
        true
    }

    /// The clock, in UTC: timers run and `now()` answers.
    fn time(&self) -> Option<Time> {
        let since = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?;
        Some(Time {
            seconds: since.as_secs_f64(),
            offset_minutes: 0,
        })
    }
}

/// A view document in its frame: a header with the word Preview and the
/// document's title, the live view, and a line about what the view was
/// refused or got wrong.
pub struct PreviewFrame {
    title: SharedString,
    version: u32,
    host: Rc<PreviewHost>,
    pane: Entity<ViewPane>,
    copy: Rc<ConversationCopy>,
    _acted: Subscription,
}

impl PreviewFrame {
    /// A frame for `version` of a document.
    pub fn new(
        title: impl Into<SharedString>,
        version: u32,
        source: &str,
        copy: Rc<ConversationCopy>,
        cx: &mut Context<Self>,
    ) -> Self {
        let host = Rc::new(PreviewHost::default());
        let pane = {
            let host: Rc<dyn Host> = host.clone();
            cx.new(|_| ViewPane::with_host(source, host, MemoryStore::handle(), Limits::default()))
        };
        // A refused action changes the frame's line.
        let acted = cx.subscribe(&pane, |_, _, event: &ViewEvent, cx| {
            if let ViewEvent::Acted(effects) = event
                && effects
                    .iter()
                    .any(|e| matches!(e, Effect::Host { ok: false, .. }))
            {
                cx.notify();
            }
        });
        Self {
            title: title.into(),
            version,
            host,
            pane,
            copy,
            _acted: acted,
        }
    }

    /// The document's title.
    pub fn title(&self) -> &SharedString {
        &self.title
    }

    /// The version shown.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// The live view.
    pub fn pane(&self) -> &Entity<ViewPane> {
        &self.pane
    }

    /// The view's outside world.
    pub fn host(&self) -> &Rc<PreviewHost> {
        &self.host
    }

    /// Show `version` of the document, under `title`. Nodes still there
    /// keep their state.
    pub fn set_source(
        &mut self,
        title: impl Into<SharedString>,
        version: u32,
        source: &str,
        cx: &mut Context<Self>,
    ) {
        self.title = title.into();
        self.version = version;
        self.host.forget();
        self.pane.update(cx, |pane, cx| pane.set_source(source, cx));
        cx.notify();
    }

    /// Everything wrong with the document.
    pub fn diagnostics(&self, cx: &App) -> Vec<Diagnostic> {
        self.pane.read(cx).diagnostics()
    }

    /// The line under the view: what it was refused, and its problems.
    pub fn status(&self, cx: &App) -> Option<String> {
        let copy = &self.copy;
        let errors = self
            .diagnostics(cx)
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count();
        let mut parts = Vec::new();
        if let Some(last) = self.host.last_refused() {
            parts.push(copy.preview_refused.replace("{what}", &last));
        }
        match errors {
            0 => {}
            1 => parts.push(copy.preview_problem.to_string()),
            n => parts.push(copy.preview_problems.replace("{n}", &n.to_string())),
        }
        (!parts.is_empty()).then(|| parts.join(" "))
    }
}

impl Render for PreviewFrame {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        // The header is the kit's, outside the view: plain words, no links.
        let header = h_flex()
            .id("preview-header")
            .test_support()
            .gap_2()
            .px_4()
            .py_2()
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(self.copy.preview.clone()),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(ui::FontWeight::SEMIBOLD)
                    .child(self.title.clone()),
            );
        let status = self.status(cx).map(|line| {
            div()
                .id("preview-status")
                .test_support()
                .px_4()
                .py_2()
                .border_t_1()
                .border_color(theme.border)
                .text_sm()
                .text_color(muted)
                .child(line)
        });
        v_flex()
            .id("preview")
            .test_support()
            .w_full()
            .overflow_hidden()
            .border_1()
            .border_color(theme.border)
            .rounded(theme.radius)
            .bg(theme.background)
            .child(header)
            .child(
                div()
                    .id("preview-view")
                    .test_support()
                    .w_full()
                    .max_h(metrics::preview_max_height())
                    .overflow_y_scroll()
                    .child(self.pane.clone()),
            )
            .children(status)
    }
}
