// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The dock's pointer to a gate. Whatever holds the run outside the dock
//! has a one-line pointer in it ([`Resolved::pointer`]): the status bar,
//! which says what waits, with a Show button that brings the gate's card
//! into sight and moves the focus to it. With several gates waiting it
//! leads to the first.
//!
//! [`Resolved::pointer`]: conversation_model::Resolved

use super::ConversationView;
use conversation_model::resolve;
use conversation_model::schema::ApprovalId;
use std::cell::Cell;
use std::rc::Rc;
use ui::base::ElementExt as _;
use ui::prelude::*;
use ui::{
    AnyElement, ElementId, FocusHandle, ListOffset, Pixels, TestSupportExt as _, Window, div,
};

/// The element id of the frame around the gate the dock points to, which
/// takes the focus when the person asks to see it.
pub fn gate_frame_id(approval: &ApprovalId) -> ElementId {
    ElementId::Name(format!("gate-{}", approval.as_str()).into())
}

/// The gate the dock points to, and where it was last drawn.
#[derive(Clone)]
pub(crate) struct GateSpot {
    approval: ApprovalId,
    focus: FocusHandle,
    /// The top of its turn's row and of its card, as last laid out.
    row: Rc<Cell<Option<Pixels>>>,
    card: Rc<Cell<Option<Pixels>>>,
}

impl GateSpot {
    /// Note where the row that holds the gate starts.
    pub(crate) fn mark_row(&self, row: ui::Div) -> ui::Div {
        let top = self.row.clone();
        row.relative()
            .on_prepaint(move |bounds, _, _| top.set(Some(bounds.origin.y)))
    }

    /// The gate's card in its frame, if `approval` is the one pointed to;
    /// else the card as it is.
    pub(crate) fn frame(&self, approval: &ApprovalId, card: AnyElement) -> AnyElement {
        if *approval != self.approval {
            return card;
        }
        let top = self.card.clone();
        div()
            .relative()
            .w_full()
            .min_w_0()
            .child(card)
            .on_prepaint(move |bounds, _, _| top.set(Some(bounds.origin.y)))
            .id(gate_frame_id(approval))
            .test_support()
            .track_focus(&self.focus)
            .into_any_element()
    }

    /// How far into its row the card starts, once both were laid out.
    fn offset(&self) -> Option<Pixels> {
        Some(self.card.get()? - self.row.get()?)
    }
}

impl ConversationView {
    /// The gate the dock points to: the first one the last turn waits on
    /// whose card goes outside the dock.
    pub fn pointed_gate(&self) -> Option<ApprovalId> {
        let thread = self.thread.borrow();
        let turn = thread.turns().last().filter(|t| t.state.is_open())?;
        let approval = turn.pending_approval()?;
        let at = resolve(&self.gates.placement(approval), self.zones)?;
        at.pointer.then(|| approval.id.clone())
    }

    /// Keep the spot of the gate pointed to now, and let go of the last.
    pub(super) fn sync_spot(&mut self, cx: &mut Context<Self>) {
        let pointed = self.pointed_gate();
        if self.agentic.spot.as_ref().map(|spot| &spot.approval) == pointed.as_ref() {
            return;
        }
        self.agentic.spot = pointed.map(|approval| GateSpot {
            approval,
            focus: cx.focus_handle(),
            row: Rc::default(),
            card: Rc::default(),
        });
    }

    /// The gate the dock points to, for the row that draws it.
    pub(super) fn spot(&self) -> Option<GateSpot> {
        self.agentic.spot.clone()
    }

    /// Bring the gate the dock points to into sight and move the focus to
    /// it, so the next Tab reaches its buttons. Nothing is decided.
    pub fn show_gate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(spot) = self.spot() else {
            return;
        };
        let item_ix = self.thread.borrow().turns().len().saturating_sub(1);
        let into = spot.offset().unwrap_or_default() - crate::metrics::gate_margin();
        let offset = ListOffset {
            item_ix,
            offset_in_item: into.max(Pixels::ZERO),
        };
        self.scroller
            .update(cx, |scroller, cx| scroller.scroll_to_offset(offset, cx));
        window.focus(&spot.focus, cx);
        cx.notify();
    }
}
