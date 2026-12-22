// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gate bindings: the card for an approval the host raised. Only the host
//! raises one; the model can never word or answer it. The
//! [`GateRegistry`] maps a gate's shape to a [`GateBinding`]. A shape the
//! registry has no binding for gets the approval card, which an app cannot
//! take away: whatever happens, a gate is drawn, and no binding allows by
//! default. A gate the host asks to be typed, or that covers several
//! calls, always gets a card that says so, even from an app's registry
//! that has no binding for it.

mod confirm;

pub use confirm::{BatchGate, TypedGate};
pub(crate) use confirm::{TypedText, arguments};

use conversation_model::{Approval, Placement, ToolUse};
use std::collections::HashMap;
use std::rc::Rc;
use ui::extra::typed_confirm_dialog::TypedConfirmDialog;
use ui::prelude::*;
use ui::{AnyElement, App, Entity};

use crate::ConversationCopy;
use crate::tools::DecideHandler;

/// What kind of consent a gate asks for, read from what the host wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum GateShape {
    /// A tool kit's call: one scoped right, with what it touches and a
    /// preview, and how long an allow may stand.
    Permission,
    /// Any other call that acts outward or runs code, or a request about
    /// the whole session.
    Approval,
    /// A call that cannot be undone: the person types the confirmation.
    Typed,
    /// One decision over several calls to the same tool.
    Batch,
}

impl GateShape {
    /// The shape of an approval: typed when the host asks for it (the
    /// stricter way wins, whatever else it is); a batch when it covers
    /// several calls; a permission when the host named a scope, gave a
    /// preview or offered to remember; else an approval.
    pub fn of(approval: &Approval) -> GateShape {
        if approval.typed() {
            GateShape::Typed
        } else if approval.is_batch() {
            GateShape::Batch
        } else if crate::permission::is_kit(approval) {
            GateShape::Permission
        } else {
            GateShape::Approval
        }
    }
}

/// What a binding is given to draw a gate.
pub struct GateContext<'a> {
    /// The app's words.
    pub copy: &'a ConversationCopy,
    /// Where the person's decision goes; `None` read-only, when the card
    /// shows without its buttons.
    pub on_decide: Option<&'a DecideHandler>,
    /// Whether the decision is on its way.
    pub busy: bool,
    /// The typed confirm dialog the view made for this gate, while it
    /// waits and the person can answer.
    pub typed: Option<&'a Entity<TypedConfirmDialog>>,
    /// The calls a batch covers that the turn recorded, in order.
    pub batch: Vec<&'a ToolUse>,
}

/// One shape of gate's card.
pub trait GateBinding {
    /// The shape it draws.
    fn shape(&self) -> GateShape;
    /// Where its card goes: at its call, with a pointer in the dock.
    fn placement(&self) -> Placement {
        Placement::GATE
    }
    /// The card, for the call it gates if any. Only a clear allow may
    /// allow; anything else the card reports is a denial.
    fn render(
        &self,
        call: Option<&ToolUse>,
        approval: &Approval,
        cx: &GateContext,
        app: &App,
    ) -> AnyElement;
}

/// The gates a view draws, by shape.
#[derive(Clone, Default)]
pub struct GateRegistry {
    bindings: HashMap<GateShape, Rc<dyn GateBinding>>,
}

impl GateRegistry {
    /// No bindings of its own: every gate gets the approval card.
    pub fn empty() -> Self {
        Self::default()
    }

    /// The permission prompt for tool kits' calls, the typed confirm
    /// dialog for calls that cannot be undone, one card for a batch, and
    /// the approval card for the rest.
    pub fn standard() -> Self {
        Self::empty()
            .with(PermissionGate)
            .with(ApprovalGate)
            .with(TypedGate)
            .with(BatchGate)
    }

    /// Add a binding, or replace the one for its shape.
    pub fn with(mut self, binding: impl GateBinding + 'static) -> Self {
        self.bindings.insert(binding.shape(), Rc::new(binding));
        self
    }

    /// The shapes it has bindings for.
    pub fn shapes(&self) -> Vec<GateShape> {
        let mut shapes: Vec<_> = self.bindings.keys().copied().collect();
        shapes.sort_by_key(|shape| *shape as u8);
        shapes
    }

    /// Where a gate's card goes.
    pub fn placement(&self, approval: &Approval) -> Placement {
        self.bindings
            .get(&GateShape::of(approval))
            .map_or(Placement::GATE, |binding| binding.placement())
    }

    /// The card for a gate: its shape's binding, else the kit's own for
    /// a typed gate or a batch, else the approval card.
    pub fn render(
        &self,
        call: Option<&ToolUse>,
        approval: &Approval,
        cx: &GateContext,
        app: &App,
    ) -> AnyElement {
        let shape = GateShape::of(approval);
        match (self.bindings.get(&shape), shape) {
            (Some(binding), _) => binding.render(call, approval, cx, app),
            (None, GateShape::Typed) => TypedGate.render(call, approval, cx, app),
            (None, GateShape::Batch) => BatchGate.render(call, approval, cx, app),
            (None, _) => ApprovalGate.render(call, approval, cx, app),
        }
    }
}

/// Isonomic UI's permission prompt, for a tool kit's call.
pub struct PermissionGate;

impl GateBinding for PermissionGate {
    fn shape(&self) -> GateShape {
        GateShape::Permission
    }

    fn render(
        &self,
        call: Option<&ToolUse>,
        approval: &Approval,
        cx: &GateContext,
        _: &App,
    ) -> AnyElement {
        crate::permission::prompt(call, approval, cx.copy, cx.on_decide).into_any_element()
    }
}

/// Isonomic UI's approval card: the connection, the operation and its
/// arguments, or for a request about no call, the host's words alone.
pub struct ApprovalGate;

impl GateBinding for ApprovalGate {
    fn shape(&self) -> GateShape {
        GateShape::Approval
    }

    fn render(
        &self,
        call: Option<&ToolUse>,
        approval: &Approval,
        cx: &GateContext,
        _: &App,
    ) -> AnyElement {
        match call {
            Some(call) => crate::tools::card(call, approval, cx.copy, cx.on_decide, cx.busy)
                .into_any_element(),
            None => {
                crate::tools::lone_card(approval, cx.copy, cx.on_decide, cx.busy).into_any_element()
            }
        }
    }
}
