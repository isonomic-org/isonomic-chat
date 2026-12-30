// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The files kit's read tools: listing a folder, reading a file and
//! searching names or text. Each row names the path it touched, from the
//! host's meta when the host resolved it, else from the input.

use conversation_model::ToolUse;
use std::rc::Rc;
use ui::SharedString;

use super::{SurfaceContext, ToolBinding, ToolRow, ToolSurface};
use crate::ConversationCopy;

pub(super) fn bindings() -> Vec<Rc<dyn ToolBinding>> {
    vec![
        Rc::new(ListDir),
        Rc::new(ReadFile {
            name: "read_file",
            label: None,
        }),
        Rc::new(SearchFiles),
        Rc::new(Change::WRITE),
        Rc::new(Change::EDIT),
        Rc::new(Change::MOVE),
        Rc::new(Change::TRASH),
    ]
}

/// The path a call touched: the host's, else the model's; `None` for the
/// top of the linked folders.
fn path(call: &ToolUse) -> Option<String> {
    // An empty path asks for the top of the linked folders, whatever
    // folder the host names in its meta.
    if call
        .input_text_field("path")
        .is_some_and(|p| p.trim().is_empty())
    {
        return None;
    }
    call.meta_text("path")
        .or_else(|| call.input_text_field("path"))
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
}

fn row(label: &SharedString, target: Option<String>) -> ToolRow {
    ToolRow {
        label: label.clone(),
        target: target.map(SharedString::from),
        // A refusal says what to do next: show it.
        open_on_error: true,
    }
}

struct ListDir;

impl ToolBinding for ListDir {
    fn name(&self) -> &'static str {
        "list_dir"
    }

    fn row(&self, call: &ToolUse, copy: &ConversationCopy) -> ToolRow {
        let target = path(call).unwrap_or_else(|| copy.files_linked.to_string());
        row(&copy.files_list, Some(target))
    }
}

/// Reads a file: of the linked folders, or of those an app keeps, which
/// have a name and no path.
pub(super) struct ReadFile {
    pub name: &'static str,
    /// The row's words, when not the linked folders'.
    pub label: Option<SharedString>,
}

impl ReadFile {
    fn target(&self, call: &ToolUse) -> Option<String> {
        if self.label.is_none() {
            return path(call);
        }
        let name = call.input_text_field("name").map(str::trim);
        name.filter(|name| !name.is_empty()).map(str::to_owned)
    }
}

impl ToolBinding for ReadFile {
    fn name(&self) -> &'static str {
        self.name
    }

    fn row(&self, call: &ToolUse, copy: &ConversationCopy) -> ToolRow {
        let from = call
            .input
            .get("from_line")
            .and_then(|line| serde_json::to_value(line).ok())
            .and_then(|line| line.as_u64())
            .filter(|line| *line > 1);
        let target = self.target(call).map(|path| match from {
            Some(line) => copy.from_line(&path, line),
            None => path,
        });
        row(self.label.as_ref().unwrap_or(&copy.files_read), target)
    }

    /// The text it read, to open beside the conversation.
    fn offers(&self, surface: ToolSurface, call: &ToolUse) -> bool {
        surface == ToolSurface::Detail
            && call.outcome == Some(conversation_model::schema::ToolOutcome::Ok)
            && !call.output.trim().is_empty()
    }

    fn surface(
        &self,
        surface: ToolSurface,
        call: &ToolUse,
        cx: &SurfaceContext,
        _: &ui::App,
    ) -> Option<ui::AnyElement> {
        use ui::IntoElement as _;
        if !self.offers(surface, call) {
            return None;
        }
        let mut block = ui::extra::code_block::CodeBlock::new(cx.id.clone(), call.output.clone())
            .line_numbers(true)
            .copyable(true);
        if let Some(path) = self.target(call) {
            block = block.filename(path);
        }
        Some(block.into_any_element())
    }
}

struct SearchFiles;

impl ToolBinding for SearchFiles {
    fn name(&self) -> &'static str {
        "search_files"
    }

    fn row(&self, call: &ToolUse, copy: &ConversationCopy) -> ToolRow {
        let query = call.input_text_field("query").unwrap_or_default().trim();
        let place = path(call).unwrap_or_else(|| copy.files_linked.to_string());
        let target = (!query.is_empty()).then(|| copy.search_in(query, &place));
        row(&copy.files_search, target.or(Some(place)))
    }
}

/// A tool that changes a linked folder: its row names the path it changed,
/// or where a move went.
struct Change {
    name: &'static str,
}

impl Change {
    const WRITE: Change = Change { name: "write_file" };
    const EDIT: Change = Change { name: "edit_file" };
    const MOVE: Change = Change { name: "move_path" };
    const TRASH: Change = Change { name: "trash_path" };
}

impl ToolBinding for Change {
    fn name(&self) -> &'static str {
        self.name
    }

    fn row(&self, call: &ToolUse, copy: &ConversationCopy) -> ToolRow {
        let (label, target) = match self.name {
            "write_file" => (&copy.files_write, path(call)),
            "edit_file" => (&copy.files_edit, path(call)),
            "trash_path" => (&copy.files_trash, path(call)),
            _ => {
                let from = call.input_text_field("from").unwrap_or_default();
                let to = call.input_text_field("to").unwrap_or_default();
                (&copy.files_move, Some(copy.moved(from, to)))
            }
        };
        row(label, target)
    }

    fn offers(&self, surface: ToolSurface, call: &ToolUse) -> bool {
        surface == ToolSurface::Result
            && matches!(self.name, "write_file" | "edit_file")
            && super::results::diff(call).is_some()
    }

    fn surface(
        &self,
        surface: ToolSurface,
        call: &ToolUse,
        cx: &SurfaceContext,
        _: &ui::App,
    ) -> Option<ui::AnyElement> {
        use ui::IntoElement as _;
        if !self.offers(surface, call) {
            return None;
        }
        let text = super::results::diff(call)?.collect::<Vec<_>>().join("\n");
        Some(
            ui::extra::code_block::CodeBlock::new(cx.id.clone(), text)
                .language("diff")
                .fold_after(16)
                .copyable(true)
                .into_any_element(),
        )
    }
}
