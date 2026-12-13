// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The catalog of agentic components the conversation kit can show: what
//! each is for, when to avoid it, and what shows when it cannot. The model
//! reads it through [`instructions`]; the kit's tests keep it in step with
//! the registries.

/// How a component reaches the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ComponentKind {
    /// The model calls a display tool to show data.
    Display,
    /// The model asks the person, who answers through the component.
    Ask,
    /// A built-in tool's row in the thread.
    ToolRow,
    /// A call that waits for the person to allow it.
    Approval,
    /// Something the session did, drawn from its events.
    EventBinding,
    /// Content inside a reply.
    RichBlock,
}

impl ComponentKind {
    /// The heading this kind is listed under.
    pub fn heading(self) -> &'static str {
        match self {
            ComponentKind::Display => "Show data (call the tool)",
            ComponentKind::Ask => "Ask the person (call the tool)",
            ComponentKind::ToolRow => "Built-in tools (each call shows a row)",
            ComponentKind::Approval => "Approvals (the host asks; never ask for one yourself)",
            ComponentKind::EventBinding => "Shown from what the session does",
            ComponentKind::RichBlock => "In your reply",
        }
    }

    /// Every kind, in the order they are listed.
    pub const ALL: [ComponentKind; 6] = [
        ComponentKind::Display,
        ComponentKind::Ask,
        ComponentKind::ToolRow,
        ComponentKind::Approval,
        ComponentKind::EventBinding,
        ComponentKind::RichBlock,
    ];
}

/// One component the kit can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatalogEntry {
    /// The tool's name, or the component's id for one no tool calls.
    pub id: &'static str,
    /// How it reaches the screen.
    pub kind: ComponentKind,
    /// When it is the right choice.
    pub use_when: &'static str,
    /// When to choose something else.
    pub avoid_when: &'static str,
    /// What the person sees when it cannot show.
    pub fallback: &'static str,
}

const fn entry(
    id: &'static str,
    kind: ComponentKind,
    use_when: &'static str,
    avoid_when: &'static str,
    fallback: &'static str,
) -> CatalogEntry {
    CatalogEntry {
        id,
        kind,
        use_when,
        avoid_when,
        fallback,
    }
}

use ComponentKind::{Approval, Ask, Display, EventBinding, RichBlock, ToolRow};

/// Every agentic component the kit draws, by kind.
pub const CATALOG: &[CatalogEntry] = &[
    entry(
        "show_table",
        Display,
        "comparing 3 or more items across a few columns",
        "one or two items; prose reads better",
        "fallback_text as Markdown",
    ),
    entry(
        "show_steps",
        Display,
        "a plan, procedure or progress with up to 12 steps",
        "a simple list without states",
        "fallback_text as Markdown",
    ),
    entry(
        "show_metrics",
        Display,
        "1 to 6 headline figures, each with an optional change",
        "figures that need a story around them",
        "fallback_text as Markdown",
    ),
    entry(
        "show_chart",
        Display,
        "one series where the shape of the numbers matters",
        "a few values; say them in words",
        "fallback_text as Markdown",
    ),
    entry(
        "ask_user",
        Ask,
        "you need a choice or a fact from the person to go on",
        "you can go on with a sensible default; never to ask for an approval",
        "the question in words",
    ),
    entry(
        "ask_form",
        Ask,
        "two to six facts at once, as a short form",
        "one fact; ask in words",
        "the plain question card",
    ),
    entry(
        "ask_decisions",
        Ask,
        "one to five quick either-or decisions",
        "an open question",
        "the plain question card",
    ),
    entry(
        "ask_time_slot",
        Ask,
        "a start time on one day",
        "several days; ask for a period",
        "the plain question card",
    ),
    entry(
        "ask_period",
        Ask,
        "a date or a range of dates",
        "a time of day",
        "the plain question card",
    ),
    entry(
        "list_dir",
        ToolRow,
        "seeing what is in a linked folder",
        "you already know the path",
        "a generic tool row",
    ),
    entry(
        "read_file",
        ToolRow,
        "reading a text file in a linked folder, a page at a time",
        "the file is not text",
        "a generic tool row",
    ),
    entry(
        "search_files",
        ToolRow,
        "finding files by name or text",
        "you know the exact path",
        "a generic tool row",
    ),
    entry(
        "write_file",
        ToolRow,
        "creating a file or adding to one",
        "a small change to existing text; edit it",
        "a generic tool row",
    ),
    entry(
        "edit_file",
        ToolRow,
        "replacing exact text in a file",
        "rewriting most of a file",
        "a generic tool row",
    ),
    entry(
        "move_path",
        ToolRow,
        "moving or renaming a file or folder",
        "copying is what was asked",
        "a generic tool row",
    ),
    entry(
        "trash_path",
        ToolRow,
        "removing a file or folder; it can be restored",
        "the person did not ask to remove it",
        "a generic tool row",
    ),
    entry(
        "skill_view",
        ToolRow,
        "loading a skill before a task it fits",
        "no listed skill fits",
        "a generic tool row",
    ),
    entry(
        "skill_search",
        ToolRow,
        "finding a skill the list had no room for",
        "a listed skill fits",
        "a generic tool row",
    ),
    entry(
        "skill_save",
        ToolRow,
        "proposing to keep a way of working the person asked for",
        "the person did not ask to keep it",
        "a generic tool row",
    ),
    entry(
        "approval_card",
        Approval,
        "an action outside the device waits for the person",
        "never requested by you; the host decides",
        "the call is denied",
    ),
    entry(
        "permission_prompt",
        Approval,
        "a tool kit call waits, with its scope and preview",
        "never requested by you; the host decides",
        "the call is denied",
    ),
    entry(
        "tool_call",
        EventBinding,
        "any tool call: a row with its status",
        "nothing; every call has one",
        "the tool's name and outcome",
    ),
    entry(
        "thought",
        EventBinding,
        "your reasoning, folded under how long it took",
        "nothing; it follows from reasoning",
        "hidden",
    ),
    entry(
        "run_status",
        EventBinding,
        "the turn runs, waits, stops or fails",
        "nothing; the host sets it",
        "a plain note",
    ),
    entry(
        "refusal",
        EventBinding,
        "you decline to answer",
        "you can help in part; do that",
        "a plain note",
    ),
    entry(
        "compaction",
        EventBinding,
        "older messages were summarized",
        "nothing; the host does it",
        "a quiet divider",
    ),
    entry(
        "unknown_content",
        EventBinding,
        "content this version cannot show",
        "nothing; it is the last resort",
        "\"Content this version can't show\"",
    ),
    entry(
        "markdown",
        RichBlock,
        "every reply: paragraphs, lists, headings, links, code",
        "data a display tool shows better",
        "plain text",
    ),
];

/// The catalog as a short Markdown section for the model's instructions:
/// one line per component, grouped by kind.
pub fn instructions() -> String {
    let mut out = String::from("## Components you can use\n");
    for kind in ComponentKind::ALL {
        let entries: Vec<_> = CATALOG.iter().filter(|e| e.kind == kind).collect();
        if entries.is_empty() {
            continue;
        }
        out.push_str(&format!("\n{}:\n", kind.heading()));
        for e in entries {
            out.push_str(&format!(
                "- {}: use for {}; avoid when {}; else {}.\n",
                e.id, e.use_when, e.avoid_when, e.fallback
            ));
        }
    }
    out
}
