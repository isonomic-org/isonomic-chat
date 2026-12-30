// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tool bindings: a built-in tool's own row in the thread. The
//! [`ToolRegistry`] maps a tool's name to a [`ToolBinding`], which says what
//! the row calls the call and what it touched; a tool it does not know
//! keeps the generic row.
//!
//! Besides its row a binding may offer up to three surfaces of its own
//! ([`ToolSurface`]): live output while the call runs, its result once it
//! ended, and a detail the person opens, beside the conversation where the
//! layout has room. Only the row has a default; the others are left out
//! unless a binding draws them.

mod files;
mod results;
mod skills;

use conversation_model::{Placement, ToolUse};
use std::collections::HashMap;
use std::rc::Rc;
use ui::{AnyElement, App, ElementId, SharedString};

use crate::ConversationCopy;

/// What a call's row shows besides its status and time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolRow {
    /// What the call does, in the app's words: "Read file".
    pub label: SharedString,
    /// What it touched: a path, a query, a site.
    pub target: Option<SharedString>,
    /// Whether a failure opens the row, so its reason shows at once.
    pub open_on_error: bool,
}

/// A surface a tool binding may draw besides the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolSurface {
    /// What the call writes while it runs, under its row.
    Output,
    /// What it returned, under its row once it ended.
    Result,
    /// A closer look the person opens: beside the conversation, else over
    /// it, else in the turn.
    Detail,
}

impl ToolSurface {
    /// Where the surface goes unless its binding says otherwise.
    pub fn placement(self) -> Placement {
        match self {
            ToolSurface::Output | ToolSurface::Result => Placement::INLINE,
            ToolSurface::Detail => Placement::PANEL,
        }
    }
}

/// What a binding is given to draw a surface.
pub struct SurfaceContext<'a> {
    /// A stable id for this call's surface, inside the one the kit gives
    /// its frame ([`surface_id`]).
    pub id: ElementId,
    /// The app's words.
    pub copy: &'a ConversationCopy,
}

/// The element id of a call's surface.
pub fn surface_id(call: &conversation_model::schema::CallId, surface: ToolSurface) -> ElementId {
    let part = match surface {
        ToolSurface::Output => "output",
        ToolSurface::Result => "result",
        ToolSurface::Detail => "detail",
    };
    ElementId::Name(format!("tool-{part}-{}", call.as_str()).into())
}

/// One built-in tool's row, and the surfaces it adds.
pub trait ToolBinding {
    /// The tool's name, such as `read_file`.
    fn name(&self) -> &'static str;
    /// The row for one call of it.
    fn row(&self, call: &ToolUse, copy: &ConversationCopy) -> ToolRow;
    /// Whether it draws `surface` for this call. None by default.
    fn offers(&self, surface: ToolSurface, call: &ToolUse) -> bool {
        let _ = (surface, call);
        false
    }
    /// Whether `surface` brings its own header, so the pane or sheet it
    /// opens in draws none. None does by default.
    fn headed(&self, surface: ToolSurface) -> bool {
        let _ = surface;
        false
    }
    /// Where `surface` goes.
    fn placement(&self, surface: ToolSurface) -> Placement {
        surface.placement()
    }
    /// Draw `surface` for a call it [offers](Self::offers) it for.
    fn surface(
        &self,
        surface: ToolSurface,
        call: &ToolUse,
        cx: &SurfaceContext,
        app: &App,
    ) -> Option<AnyElement> {
        let _ = (surface, call, cx, app);
        None
    }
}

/// The built-in tools a view draws rows for, by name.
#[derive(Clone, Default)]
pub struct ToolRegistry {
    bindings: HashMap<&'static str, Rc<dyn ToolBinding>>,
}

impl ToolRegistry {
    /// No bindings: every call keeps the generic row.
    pub fn empty() -> Self {
        Self::default()
    }

    /// The built-in tool kits: files, commands and skills.
    pub fn standard() -> Self {
        files::bindings()
            .into_iter()
            .chain(skills::bindings())
            .fold(Self::empty(), |registry, binding| registry.with_rc(binding))
            .with(results::Command)
    }

    /// Add a binding, or replace the one with its name.
    pub fn with(self, binding: impl ToolBinding + 'static) -> Self {
        self.with_rc(Rc::new(binding))
    }

    /// Add the row of a tool that reads files the app keeps, by its name for
    /// it: [`Library::reader`](conversation_host::library::Library::reader).
    pub fn with_reader(self, name: &'static str, label: impl Into<SharedString>) -> Self {
        let label = Some(label.into());
        self.with(files::ReadFile { name, label })
    }

    fn with_rc(mut self, binding: Rc<dyn ToolBinding>) -> Self {
        self.bindings.insert(binding.name(), binding);
        self
    }

    /// The names it knows, sorted.
    pub fn names(&self) -> Vec<&'static str> {
        let mut names: Vec<_> = self.bindings.keys().copied().collect();
        names.sort_unstable();
        names
    }

    /// The binding for a call's tool, if it knows it.
    pub fn binding(&self, call: &ToolUse) -> Option<Rc<dyn ToolBinding>> {
        self.bindings.get(call.tool.as_str()).cloned()
    }

    /// Whether a call's binding draws `surface` for it.
    pub fn offers(&self, surface: ToolSurface, call: &ToolUse) -> bool {
        self.binding(call)
            .is_some_and(|binding| binding.offers(surface, call))
    }

    /// Whether a call's `surface` brings its own header.
    pub fn headed(&self, surface: ToolSurface, call: &ToolUse) -> bool {
        self.binding(call)
            .is_some_and(|binding| binding.headed(surface))
    }

    /// Draw a call's `surface`, if its binding offers it.
    pub fn surface(
        &self,
        surface: ToolSurface,
        call: &ToolUse,
        copy: &ConversationCopy,
        app: &App,
    ) -> Option<AnyElement> {
        let binding = self.binding(call).filter(|b| b.offers(surface, call))?;
        let cx = SurfaceContext {
            id: ElementId::NamedChild(surface_id(&call.call, surface).into(), "body".into()),
            copy,
        };
        binding.surface(surface, call, &cx, app)
    }

    /// The row for a call, or `None` for a tool it does not know.
    pub fn row(&self, call: &ToolUse, copy: &ConversationCopy) -> Option<ToolRow> {
        self.bindings
            .get(call.tool.as_str())
            .map(|binding| binding.row(call, copy))
    }
}
