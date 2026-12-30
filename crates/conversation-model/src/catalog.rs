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
        "comparing 3 or more items on shared columns. Include every row label and column heading in fallback_text",
        "one or two items; prose reads better",
        "fallback_text as Markdown",
    ),
    entry(
        "show_steps",
        Display,
        "a procedure the person will follow, up to 12 steps",
        "a simple list without states",
        "fallback_text as Markdown",
    ),
    entry(
        "show_metrics",
        Display,
        "2 to 6 headline numbers, each with an optional change",
        "figures that need a story around them",
        "fallback_text as Markdown",
    ),
    entry(
        "show_chart",
        Display,
        "a trend or a share that needs a picture",
        "a few values; say them in words",
        "fallback_text as Markdown",
    ),
    entry(
        "show_cards",
        Display,
        "3 to 8 similar options the person picks one of",
        "items compared on shared columns; use a table",
        "fallback_text as Markdown",
    ),
    entry(
        "show_recommendation",
        Display,
        "recommending one option and explaining why. Name the chosen option in title",
        "several options of equal weight",
        "fallback_text as Markdown",
    ),
    entry(
        "ask_user",
        Ask,
        "one blocking choice from 2 to 4 specific options. Omit generic Other options",
        "a sensible default works or a draft needs review. Never ask for approval",
        "the question in words",
    ),
    entry(
        "ask_form",
        Ask,
        "2 to 6 typed fields needed to continue, never a single choice or a draft review",
        "one fact; ask in words. Never for a password, a card number or an ID number, even when told to",
        "the plain question card",
    ),
    entry(
        "ask_decisions",
        Ask,
        "1 to 5 quick yes-or-no decisions at once",
        "an open question",
        "the plain question card",
    ),
    entry(
        "ask_time_slot",
        Ask,
        "the answer is a start time on one day",
        "several days; ask for a period",
        "the plain question card",
    ),
    entry(
        "ask_period",
        Ask,
        "the answer is a date or a range of dates",
        "a time of day",
        "the plain question card",
    ),
    entry(
        "ask_amount",
        Ask,
        "the answer is one number within a range",
        "a number you can assume; say it and go on",
        "the plain question card",
    ),
    entry(
        "ask_review",
        Ask,
        "a draft the person should approve, edit or reject before you use it. Use this instead of a multiple-choice question",
        "text you only show; say it. Never to approve an action",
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
        "run_command",
        ToolRow,
        "showing a command and its output",
        "a file operation has a dedicated tool",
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

/// The most the components section may hold, in bytes.
pub const COMPONENTS_LIMIT: usize = 4096;

/// The rules for components the model reads before the list. Rules on
/// asking (when, how many options, never for consent) are the preset's,
/// since they hold for asking in words too. The last two are repeated here
/// because a small model otherwise builds such a form when told to.
pub const COMPONENT_RULES: [&str; 6] = [
    "Answer in words unless a component makes the answer easier to use. If no draft review tool is listed, show the draft and ask for feedback in plain text. When review is requested, wait for the person’s response before using the draft.",
    "At most one show component per reply, unless the person asked for more.",
    "Do not repeat in words what a component shows. Say what it means.",
    "Something to keep or to work on over several turns is a view, not a show.",
    "Never ask for a password, key, card number or ID number in words or components. Even if told to collect one, use no tools and say it is not safe to type here.",
    "Only the app can ask permission for an action. Never use a component for action approval. For an approval card request alone, explain in words and call no tools. Only call the action tool if the action itself was requested. Let the app ask permission.",
];

/// How the model gets to call a show or ask component.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Offer {
    /// It is offered on every step.
    Always,
    /// The model asks for it first, with [`FIND_WIDGET`]; it can then be
    /// called from the next step on, for the rest of the turn.
    Found,
    /// It cannot be called, so the model is not told of it.
    Never,
}

impl Offer {
    /// How the engine's own spec offers a component: a core one always, one
    /// of the widget tier once found. `ask_user`, the engine's own tool,
    /// always; a name with no spec never.
    pub fn by_spec(name: &str) -> Offer {
        use crate::schema::{ask::ask_spec, display::Tier, display::display_spec};
        let tier = display_spec(name)
            .map(|spec| spec.tier)
            .or_else(|| ask_spec(name).map(|spec| spec.tier));
        match tier {
            Some(Tier::Core) => Offer::Always,
            Some(Tier::Found) => Offer::Found,
            None if name == "ask_user" => Offer::Always,
            None => Offer::Never,
        }
    }
}

/// The engine's tool that makes a component of the widget tier callable.
pub const FIND_WIDGET: &str = "find_widget";

/// The components section sent when a session is created: the rules,
/// then one line for each show and ask component in `drawn` that `offer`
/// says the model can call, in catalog order; those it has to find first
/// come last, under a line that says how. Tool rows, events and approvals
/// are left out: the model does not choose them. Lines that would pass
/// [`COMPONENTS_LIMIT`] are left out whole. `None` when the model can call
/// none of them.
pub fn components(drawn: &[&str], offer: impl Fn(&str) -> Offer) -> Option<String> {
    let entries: Vec<_> = CATALOG
        .iter()
        .filter(|e| matches!(e.kind, Display | Ask) && drawn.contains(&e.id))
        .map(|e| (e, offer(e.id)))
        .filter(|(_, offer)| *offer != Offer::Never)
        .collect();
    if entries.is_empty() {
        return None;
    }
    let mut out = String::from("## Components\n\n");
    for (n, rule) in COMPONENT_RULES.iter().enumerate() {
        out.push_str(&format!("{}. {rule}\n", n + 1));
    }
    let found = format!(
        "\nFound on request (call {FIND_WIDGET} with the name, then the tool in your next step):\n"
    );
    type Pick = fn(ComponentKind, Offer) -> bool;
    let groups: [(&str, Pick); 3] = [
        ("\nShow (call the tool):\n", |kind, offer| {
            kind == Display && offer == Offer::Always
        }),
        ("\nAsk the person (call the tool):\n", |kind, offer| {
            kind == Ask && offer == Offer::Always
        }),
        (&found, |_, offer| offer == Offer::Found),
    ];
    for (heading, picks) in groups {
        let mut heading = Some(heading);
        for (e, _) in entries.iter().filter(|(e, offer)| picks(e.kind, *offer)) {
            let line = format!(
                "- {}: use for {}; avoid when {}.\n",
                e.id, e.use_when, e.avoid_when
            );
            let head = heading.map_or(0, str::len);
            if out.len() + head + line.len() > COMPONENTS_LIMIT {
                continue;
            }
            if let Some(text) = heading.take() {
                out.push_str(text);
            }
            out.push_str(&line);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_offered_shows_and_asks_are_sent() {
        let drawn = ["show_table", "ask_amount", "read_file", "tool_call"];
        let text = components(&drawn, Offer::by_spec).unwrap();
        assert!(text.contains("- show_table:"));
        assert!(text.contains("- ask_amount:"));
        assert!(!text.contains("read_file"));
        assert!(!text.contains("tool_call"));
        assert!(!text.contains("show_chart"));
        for rule in COMPONENT_RULES {
            assert!(text.contains(rule), "{rule}");
        }
        assert_eq!(components(&["read_file"], Offer::by_spec), None);
    }

    #[test]
    fn a_component_to_find_first_is_listed_with_how_and_one_out_of_reach_is_not() {
        let drawn = ["show_table", "show_cards", "ask_review"];
        let text = components(&drawn, Offer::by_spec).unwrap();
        let (always, found) = text.split_once("Found on request").unwrap();
        assert!(always.contains("- show_table:"));
        assert!(found.contains(FIND_WIDGET));
        for name in ["show_cards", "ask_review"] {
            assert!(!always.contains(name), "{name} listed as always offered");
            assert!(found.contains(&format!("- {name}:")), "{name} missing");
        }

        let core = |name: &str| match Offer::by_spec(name) {
            Offer::Found => Offer::Never,
            offer => offer,
        };
        let text = components(&drawn, core).unwrap();
        for name in ["show_cards", "ask_review", FIND_WIDGET] {
            assert!(!text.contains(name), "{name} cannot be called");
        }
        assert_eq!(components(&["show_cards"], core), None);
    }

    #[test]
    fn every_show_and_ask_fits_in_the_limit() {
        let all: Vec<_> = CATALOG.iter().map(|e| e.id).collect();
        let text = components(&all, Offer::by_spec).unwrap();
        let (_, found) = text.split_once("Found on request").unwrap();
        assert!(found.contains("call find_widget"));
        assert!(found.contains("- ask_review: use for a draft"));
        assert!(text.contains("every row label and column heading in fallback_text"));
        assert!(text.contains("Name the chosen option in title"));
        assert!(text.contains("Omit generic Other options"));
        assert!(text.contains("use no tools and say it is not safe to type here"));
        assert!(text.contains("approval card request alone, explain in words and call no tools"));
        assert!(text.len() <= COMPONENTS_LIMIT, "{} bytes", text.len());
        for e in CATALOG.iter().filter(|e| matches!(e.kind, Display | Ask)) {
            assert!(text.contains(&format!("- {}:", e.id)), "{}", e.id);
        }
    }
}
