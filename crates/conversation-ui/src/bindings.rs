// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tool bindings: a built-in tool's own row in the thread. The
//! [`ToolRegistry`] maps a tool's name to a [`ToolBinding`], which says what
//! the row calls the call and what it touched; a tool it does not know
//! keeps the generic row.

mod files;
mod skills;

use conversation_model::ToolUse;
use std::collections::HashMap;
use std::rc::Rc;
use ui::SharedString;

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

/// One built-in tool's row.
pub trait ToolBinding {
    /// The tool's name, such as `read_file`.
    fn name(&self) -> &'static str;
    /// The row for one call of it.
    fn row(&self, call: &ToolUse, copy: &ConversationCopy) -> ToolRow;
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

    /// The built-in tool kits: the files kit's tools and skills.
    pub fn standard() -> Self {
        files::bindings()
            .into_iter()
            .chain(skills::bindings())
            .fold(Self::empty(), |registry, binding| registry.with_rc(binding))
    }

    /// Add a binding, or replace the one with its name.
    pub fn with(self, binding: impl ToolBinding + 'static) -> Self {
        self.with_rc(Rc::new(binding))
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

    /// The row for a call, or `None` for a tool it does not know.
    pub fn row(&self, call: &ToolUse, copy: &ConversationCopy) -> Option<ToolRow> {
        self.bindings
            .get(call.tool.as_str())
            .map(|binding| binding.row(call, copy))
    }
}
