// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where this view's components go: the zones the app's layout has, the
//! gates' cards, a call's detail the person opened, and what the model is
//! told of the components the view draws.

use super::ConversationView;
use conversation_model::schema::{BlobId, CallId};
use conversation_model::{Zone, Zones, resolve};
use std::rc::Rc;
use ui::prelude::*;
use ui::{AnyElement, App, TestSupportExt as _, WeakEntity, Window};

use crate::{ConversationEvent, ToolSurface};

/// What the person opened beside the conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Opened {
    /// A call's detail.
    Call(CallId),
    /// The text of a file that went with a message.
    File(BlobId),
}

impl ConversationView {
    /// Say which zones the app's layout has around this view: a panel
    /// beside it, a sheet over it. The view draws the inline zone, the
    /// shelf, the dock and the status stack itself.
    pub fn set_zones(&mut self, zones: Zones, cx: &mut Context<Self>) {
        if self.zones == zones {
            return;
        }
        self.zones = zones;
        self.keep_ask_card();
        self.rows_changed_from(0, cx);
        if self.opened.is_some() {
            cx.emit(ConversationEvent::DetailChanged);
        }
    }

    /// The zones the app's layout has.
    pub fn zones(&self) -> Zones {
        self.zones
    }

    /// Draw gates with these bindings instead of the kit's. A shape with
    /// no binding still gets the approval card.
    pub fn set_gates(&mut self, gates: crate::GateRegistry, cx: &mut Context<Self>) {
        self.gates = Rc::new(gates);
        self.rows_changed_from(0, cx);
    }

    pub(super) fn gates(&self) -> Rc<crate::GateRegistry> {
        self.gates.clone()
    }

    /// Where a call's detail goes in this layout: the panel or the sheet,
    /// or the turn when the layout has neither.
    pub fn detail_zone(&self) -> Option<Zone> {
        resolve(&ToolSurface::Detail.placement(), self.zones).map(|at| at.zone)
    }

    /// Whether a detail opens out of the turn, so the person opens it.
    fn detail_opens(&self) -> bool {
        matches!(self.detail_zone(), Some(Zone::Panel | Zone::Sheet))
    }

    /// Open a call's detail, or close it if it is the one open. Only the
    /// person does this: nothing the model or the host sends opens one.
    pub fn toggle_detail(&mut self, call: CallId, cx: &mut Context<Self>) {
        self.toggle(Opened::Call(call), cx);
    }

    /// Open the text of a file that went with a message, as the model reads
    /// it, or close it if it is the one open.
    pub fn toggle_file(&mut self, file: BlobId, cx: &mut Context<Self>) {
        self.toggle(Opened::File(file), cx);
    }

    fn toggle(&mut self, opened: Opened, cx: &mut Context<Self>) {
        self.opened = match &self.opened {
            Some(open) if *open == opened => None,
            _ => Some(opened),
        };
        self.rows_changed_from(0, cx);
        cx.emit(ConversationEvent::DetailChanged);
    }

    /// Close the detail the person opened.
    pub fn close_detail(&mut self, cx: &mut Context<Self>) {
        if self.opened.take().is_some() {
            self.rows_changed_from(0, cx);
            cx.emit(ConversationEvent::DetailChanged);
        }
    }

    /// The call whose detail is open.
    pub fn opened_detail(&self) -> Option<&CallId> {
        match &self.opened {
            Some(Opened::Call(call)) => Some(call),
            _ => None,
        }
    }

    /// The file whose text is open.
    pub fn opened_file(&self) -> Option<&BlobId> {
        match &self.opened {
            Some(Opened::File(file)) => Some(file),
            _ => None,
        }
    }

    /// Whether the open detail brings its own header, as an artifact's panel
    /// does, so the app's pane or sheet around it draws none.
    pub fn detail_headed(&self) -> bool {
        let Some(Opened::Call(call)) = self.opened.as_ref() else {
            return false;
        };
        self.with_opened_tool(call, |tool| {
            self.tool_rows.headed(ToolSurface::Detail, tool)
        })
        .unwrap_or(false)
    }

    /// Look at the call whose detail is open, as the thread has it now.
    fn with_opened_tool<R>(
        &self,
        call: &CallId,
        look: impl FnOnce(&conversation_model::ToolUse) -> R,
    ) -> Option<R> {
        let thread = self.thread.borrow();
        let mut tools = thread.turns().iter().flat_map(|turn| turn.tools.iter());
        tools.find(|tool| &tool.call == call).map(look)
    }

    /// The detail the person opened, for the app's panel or sheet, with the
    /// zone it goes in. `None` when none is open, or the call or its
    /// binding is gone.
    pub fn detail(&self, cx: &App) -> Option<(Zone, AnyElement)> {
        let zone = self.detail_zone().filter(|_| self.detail_opens())?;
        let thread = self.thread.borrow();
        let call = match self.opened.as_ref()? {
            Opened::Call(call) => call,
            Opened::File(blob) => {
                let mut files = thread.turns().iter().flat_map(|turn| &turn.files);
                let file = files.find(|file| &file.blob == blob)?;
                return Some((zone, crate::files::text(file, &self.copy.files)));
            }
        };
        drop(thread);
        let element = self.with_opened_tool(call, |tool| {
            self.tool_rows
                .surface(ToolSurface::Detail, tool, &self.copy, cx)
        })??;
        let frame = ui::div()
            .id(crate::surface_id(call, ToolSurface::Detail))
            .w_full()
            .min_w_0()
            .child(element)
            .test_support();
        Some((zone, frame.into_any_element()))
    }

    /// The handler the rows call to open a detail, when details open out
    /// of the turn here.
    pub(super) fn on_detail(&self, view: &WeakEntity<Self>) -> Option<crate::tools::DetailHandler> {
        let view = view.clone();
        self.detail_opens().then(|| {
            Rc::new(move |call, _: &mut Window, cx: &mut App| {
                let _ = view.update(cx, |view, cx| view.toggle_detail(call, cx));
            }) as crate::tools::DetailHandler
        })
    }

    /// The handler the files in a message call to open their text.
    pub(super) fn on_file(&self, view: &WeakEntity<Self>) -> Option<crate::files::FileHandler> {
        let view = view.clone();
        self.detail_opens().then(|| {
            Rc::new(move |file, _: &mut Window, cx: &mut App| {
                let _ = view.update(cx, |view, cx| view.toggle_file(file, cx));
            }) as crate::files::FileHandler
        })
    }

    /// What the model is told of the components this view draws, for a new
    /// session: the rules, then the shows and asks it has bindings for and
    /// the model can call. `None` when the host cannot send it.
    pub fn components_text(&self) -> Option<String> {
        if !self.host.takes_components() {
            return None;
        }
        let mut drawn = self.widgets.names();
        // The question card is always there; the ask tools only when the
        // app offers them to the session.
        drawn.push("ask_user");
        drawn.extend(
            self.asks
                .names()
                .into_iter()
                .filter(|name| self.desk.asks(name)),
        );
        conversation_model::components(&drawn, |name| self.host.offer(name))
    }
}
