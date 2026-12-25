// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Skill rows: a load names the skill and its root, a search its query,
//! and a refused save opens with its reason; and every skill call of the
//! engine's recorded `skills-basic` session gets its row.

use conversation_model::ToolUse;
use conversation_model::schema::{CallId, ToolKind, ToolOutcome, Value};
use conversation_ui::{ConversationCopy, ToolRegistry};

fn json(text: &str) -> Value {
    serde_json::from_str(text).expect("json")
}

fn call(
    tool: &str,
    input: &str,
    meta: Option<&str>,
    outcome: ToolOutcome,
    output: &str,
) -> ToolUse {
    ToolUse {
        call: CallId::new("call_1"),
        tool: tool.into(),
        kind: ToolKind::Engine,
        input: json(input),
        input_raw: None,
        effects: Vec::new(),
        outcome: Some(outcome),
        output: output.into(),
        started_at: 0,
        duration_ms: Some(3),
        display: None,
        meta: meta.map(json),
        error_code: None,
    }
}

fn row(call: &ToolUse) -> (String, Option<String>, bool) {
    let row = ToolRegistry::standard()
        .row(call, &ConversationCopy::default())
        .expect("a skills row");
    (
        row.label.to_string(),
        row.target.map(|t| t.to_string()),
        row.open_on_error,
    )
}

#[test]
fn a_load_names_the_skill_and_where_it_came_from() {
    let bundled = call(
        "skill_view",
        r#"{"name":"tidy-tables"}"#,
        Some(r#"{"skill":"tidy-tables","root":"bundled","version":"1.0.0","hash":"ab12"}"#),
        ToolOutcome::Ok,
        "# Tidy tables\n...",
    );
    assert_eq!(
        row(&bundled),
        (
            "Use skill".into(),
            Some("tidy-tables · built in".into()),
            true
        )
    );
    let personal = call(
        "skill_view",
        r#"{"name":"weekly-notes","file":"template.md"}"#,
        Some(r#"{"skill":"weekly-notes","root":"personal"}"#),
        ToolOutcome::Ok,
        "...",
    );
    assert_eq!(row(&personal).1.as_deref(), Some("weekly-notes · yours"));
    // A root this build does not know shows the name alone.
    let newer = call(
        "skill_view",
        r#"{"name":"x"}"#,
        Some(r#"{"skill":"x","root":"shared"}"#),
        ToolOutcome::Ok,
        "",
    );
    assert_eq!(row(&newer).1.as_deref(), Some("x"));
}

#[test]
fn a_search_shows_its_query() {
    let search = call(
        "skill_search",
        r#"{"query":"tables"}"#,
        None,
        ToolOutcome::Ok,
        "tidy-tables: Clean up a table of data.",
    );
    assert_eq!(
        row(&search),
        (
            "Search skills".into(),
            Some("\u{201c}tables\u{201d}".into()),
            true
        )
    );
}

#[test]
fn a_refused_save_shows_its_reason() {
    let save = call(
        "skill_save",
        r#"{"name":"my-steps","description":"d","text":"t"}"#,
        None,
        ToolOutcome::Denied,
        "The person denied this action.",
    );
    let (label, target, opens) = row(&save);
    assert_eq!(label, "Save skill");
    assert_eq!(target.as_deref(), Some("my-steps"));
    assert!(opens && save.failed() && !save.output.is_empty());
}

/// Every skill call the engine's recorded `skills-basic` session makes
/// gets its row, naming the skill or the query.
#[test]
fn every_skill_call_of_the_recorded_session_gets_its_row() {
    use conversation_model::Thread;
    let fixture = harness_testkit::fixtures::skills_basic();
    let first = fixture.events[0].session.clone();
    let events: Vec<_> = fixture
        .events
        .into_iter()
        .filter(|event| event.session == first)
        .collect();
    let thread = Thread::from_events(&events);
    let calls: Vec<ToolUse> = thread
        .turns()
        .iter()
        .flat_map(|turn| turn.tools.iter().cloned())
        .filter(|call| call.tool.starts_with("skill_"))
        .collect();
    for tool in ["skill_view", "skill_search", "skill_save"] {
        assert!(
            calls.iter().any(|call| call.tool == tool),
            "the session calls {tool}"
        );
    }
    let copy = ConversationCopy::default();
    for call in &calls {
        let shown = ToolRegistry::standard()
            .row(call, &copy)
            .unwrap_or_else(|| panic!("no row for {}", call.tool));
        let target = shown.target.map(|t| t.to_string()).unwrap_or_default();
        assert!(!target.is_empty(), "{}: names nothing", call.tool);
        // A load whose skill came from a root this build knows says where.
        if call.tool == "skill_view" && call.outcome == Some(ToolOutcome::Ok) {
            let roots = [&copy.skill_bundled, &copy.skill_app, &copy.skill_personal];
            assert!(
                roots.iter().any(|root| target.ends_with(root.as_ref())),
                "{target}"
            );
        }
    }
}
