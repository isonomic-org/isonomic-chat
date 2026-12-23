// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The component catalog stays in step with what the kit draws: every
//! registered widget, tool row and ask is listed with its kind, and every
//! listed display, ask and tool row has a binding.

use conversation_model::{
    CATALOG, COMPONENTS_LIMIT, ComponentKind, Offer, components, instructions,
};
use conversation_ui::{ASKS_DRAWN, ToolRegistry, WidgetRegistry};

fn listed(kind: ComponentKind) -> Vec<&'static str> {
    CATALOG
        .iter()
        .filter(|e| e.kind == kind)
        .map(|e| e.id)
        .collect()
}

fn registered(kind: ComponentKind) -> Vec<&'static str> {
    match kind {
        ComponentKind::Display => WidgetRegistry::standard().names(),
        ComponentKind::ToolRow => ToolRegistry::standard().names(),
        ComponentKind::Ask => ASKS_DRAWN.to_vec(),
        _ => Vec::new(),
    }
}

#[test]
fn every_registered_component_is_listed_with_its_kind() {
    for kind in [
        ComponentKind::Display,
        ComponentKind::Ask,
        ComponentKind::ToolRow,
    ] {
        let listed = listed(kind);
        for name in registered(kind) {
            assert!(
                listed.contains(&name),
                "{name} is not in the catalog as {kind:?}"
            );
        }
    }
}

#[test]
fn every_listed_display_ask_and_tool_row_has_a_binding() {
    for kind in [
        ComponentKind::Display,
        ComponentKind::Ask,
        ComponentKind::ToolRow,
    ] {
        let registered = registered(kind);
        for name in listed(kind) {
            assert!(
                registered.contains(&name),
                "{name} ({kind:?}) has no binding"
            );
        }
    }
}

#[test]
fn every_entry_says_when_to_use_it_and_what_shows_instead() {
    let mut ids: Vec<_> = CATALOG.iter().map(|e| e.id).collect();
    for e in CATALOG {
        assert!(!e.use_when.trim().is_empty(), "{}: no use_when", e.id);
        assert!(!e.fallback.trim().is_empty(), "{}: no fallback", e.id);
    }
    ids.sort_unstable();
    let count = ids.len();
    ids.dedup();
    assert_eq!(ids.len(), count, "an id is listed twice");
}

#[test]
fn the_instructions_list_every_entry() {
    let text = instructions();
    assert!(text.starts_with("## Components you can use"));
    for e in CATALOG {
        assert!(text.contains(&format!("- {}:", e.id)), "{} missing", e.id);
    }
}

#[test]
fn what_a_session_is_told_lists_every_drawn_show_and_ask_and_fits() {
    let mut offered = WidgetRegistry::standard().names();
    offered.extend(ASKS_DRAWN);
    offered.extend(ToolRegistry::standard().names());
    let text = components(&offered, Offer::by_spec).expect("shows and asks");
    for name in WidgetRegistry::standard()
        .names()
        .into_iter()
        .chain(ASKS_DRAWN.iter().copied())
    {
        assert!(text.contains(&format!("- {name}:")), "{name} missing");
    }
    // The model does not choose tool rows: they are not sent.
    for name in ToolRegistry::standard().names() {
        assert!(!text.contains(&format!("- {name}:")), "{name} sent");
    }
    // It goes into every turn's instructions: keep it within the limit.
    assert!(text.len() <= COMPONENTS_LIMIT, "{} bytes", text.len());
}

#[test]
fn every_ask_tool_the_kit_draws_is_an_ask_it_lists() {
    for tool in conversation_ui::ASK_TOOLS_DRAWN {
        assert!(ASKS_DRAWN.contains(&tool), "{tool}");
    }
    let specs = conversation_ui::ask_tool_specs();
    let names: Vec<&str> = specs.iter().map(|spec| spec.name.as_str()).collect();
    assert_eq!(names, conversation_ui::ASK_TOOLS_DRAWN);
    let mut drawn = conversation_ui::ASK_TOOLS_DRAWN.to_vec();
    drawn.sort_unstable();
    assert_eq!(conversation_ui::AskRegistry::standard().names(), drawn);
}
