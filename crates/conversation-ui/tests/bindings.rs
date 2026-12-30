// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Built-in tools' rows: the files kit's read tools against the recorded
//! `kits-files-read` fixture, and a tool the registry does not know.

extern crate ui as gpui;

use conversation_host::{ConversationHost, FixtureHost};
use conversation_model::schema::{CallId, ToolOutcome};
use conversation_model::{Thread, ToolUse};
use conversation_ui::{ConversationCopy, ConversationView, ToolRegistry, tool_row_id};
use harness_testkit::fixtures;
use std::rc::Rc;
use ui::test::{TestQueryExt as _, TestWindowExt as _};
use ui::{
    AppContext as _, Bounds, ElementId, TestAppContext, WindowBounds, WindowOptions, px, size,
};

fn calls() -> Vec<ToolUse> {
    let thread = Thread::from_events(&fixtures::kits_files_read().events);
    thread
        .turns()
        .iter()
        .flat_map(|t| t.tools.clone())
        .collect()
}

fn rows() -> Vec<(String, String, Option<String>, bool)> {
    let (registry, copy) = (ToolRegistry::standard(), ConversationCopy::default());
    calls()
        .iter()
        .map(|call| {
            let row = registry.row(call, &copy).expect("a files-kit row");
            (
                call.call.as_str().to_owned(),
                row.label.to_string(),
                row.target.map(|t| t.to_string()),
                call.failed(),
            )
        })
        .collect()
}

#[test]
fn each_read_names_what_it_touched_and_how_it_ended() {
    let s = |text: &str| Some(text.to_owned());
    assert_eq!(
        rows(),
        [
            (
                "cal_0001".into(),
                "List folder".into(),
                s("Linked folders"),
                false
            ),
            ("cal_0002".into(), "List folder".into(), s("Design"), false),
            (
                "cal_0003".into(),
                "Read file".into(),
                s("Design/brief.md"),
                false
            ),
            (
                "cal_0004".into(),
                "Read file".into(),
                s("Design/brief.md, from line 4"),
                false
            ),
            (
                "cal_0005".into(),
                "Search files".into(),
                s("\u{201c}hom\u{201d} in Design"),
                false
            ),
            (
                "cal_0006".into(),
                "Search files".into(),
                s("\u{201c}home\u{201d} in Design"),
                false
            ),
            ("cal_0007".into(), "Read file".into(), s("/etc/hosts"), true),
            (
                "cal_0008".into(),
                "Read file".into(),
                s("Design/../../etc/hosts"),
                true
            ),
            (
                "cal_0009".into(),
                "Read file".into(),
                s("Design/icons/logo.bin"),
                true
            ),
            (
                "cal_0010".into(),
                "Read file".into(),
                s("Design/roadmap.md"),
                true
            ),
        ]
    );
}

#[test]
fn a_refusal_carries_its_message_and_opens_its_row() {
    let (registry, copy) = (ToolRegistry::standard(), ConversationCopy::default());
    let refused: Vec<_> = calls().into_iter().filter(ToolUse::failed).collect();
    assert_eq!(refused.len(), 4);
    for call in &refused {
        assert_eq!(call.outcome, Some(ToolOutcome::Error));
        assert!(
            !call.output.is_empty(),
            "{}: no message",
            call.call.as_str()
        );
        assert!(registry.row(call, &copy).expect("a row").open_on_error);
    }
    assert!(refused[0].output.contains("not a linked folder"));
}

#[test]
fn a_tool_it_does_not_know_keeps_the_generic_row() {
    let registry = ToolRegistry::standard();
    assert!(
        ["list_dir", "read_file", "search_files"]
            .iter()
            .all(|name| registry.names().contains(name))
    );
    let mut call = calls().remove(0);
    call.tool = "lookup".into();
    assert!(registry.row(&call, &ConversationCopy::default()).is_none());
    assert!(
        ToolRegistry::empty()
            .row(&calls()[0], &ConversationCopy::default())
            .is_none()
    );
}

#[ui::test]
fn every_call_shows_a_row_a_keyboard_reaches(cx: &mut TestAppContext) {
    let window = open_rows(cx, FixtureHost::new(&fixtures::kits_files_read().events));
    for n in 1..=10 {
        let call = CallId::new(format!("cal_{n:04}"));
        let head = ElementId::NamedChild(tool_row_id(&call).into(), "head".into());
        let found = cx
            .update_window(window, |_, window, _| window.try_find(head).is_some())
            .expect("the window is open");
        assert!(found, "no row for {}", call.as_str());
    }
}

#[ui::test]
fn a_denied_save_announces_the_skill_and_outcome(cx: &mut TestAppContext) {
    let window = open_rows(cx, FixtureHost::new(&fixtures::skills_basic().events));
    let head = ElementId::NamedChild(tool_row_id(&CallId::new("cal_0008")).into(), "head".into());
    cx.update_window(window, |_, window, cx| {
        // Give the window a focused control so the root receives Tab.
        window.focus_next(cx);
        window.render_frame(cx);
        for _ in 0..window.elements().len() {
            window.press("tab", cx);
            window.render_frame(cx);
            if window.find(head.clone()).focused() == Some(true) {
                break;
            }
        }
        let row = window.find(head);
        assert_eq!(row.focused(), Some(true));
        let label = row.label().expect("a spoken label");
        assert!(label.contains("Save skill"), "{label}");
        assert!(label.contains("plan-release"), "{label}");
        assert!(label.contains("Denied"), "{label}");
    })
    .expect("the window is open");
}

fn open_rows(cx: &mut TestAppContext, host: FixtureHost) -> ui::AnyWindowHandle {
    let session = host.sessions()[0].clone();
    let shared: Rc<dyn ConversationHost> = Rc::new(host.clone());
    cx.update(ui::init);
    let window = cx.update(|cx| {
        let (window, _) = ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Default::default(),
                    size: size(px(900.), px(6000.)),
                })),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| {
                    ConversationView::open(shared, session, ConversationCopy::default(), window, cx)
                })
            },
        )
        .expect("open the test window");
        window
    });
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    window
}

#[ui::test]
fn recorded_changes_and_commands_draw_their_results(cx: &mut TestAppContext) {
    use conversation_ui::ToolSurface;
    let registry = ToolRegistry::standard();
    let copy = ConversationCopy::default();
    cx.update(ui::init);
    for (fixture, name) in [
        (fixtures::kits_files_write(), "edit_file"),
        (fixtures::kits_shell(), "run_command"),
    ] {
        let thread = Thread::from_events(&fixture.events);
        let mut call = thread
            .turns()
            .iter()
            .flat_map(|turn| &turn.tools)
            .find(|tool| tool.tool == name && tool.outcome == Some(ToolOutcome::Ok))
            .expect("a completed call")
            .clone();
        assert!(
            cx.update(|cx| registry
                .surface(ToolSurface::Result, &call, &copy, cx)
                .is_some()),
            "{name}"
        );
        call.outcome = Some(ToolOutcome::Denied);
        assert!(!registry.offers(ToolSurface::Result, &call));
    }
}
