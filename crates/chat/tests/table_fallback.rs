// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A malformed table reaches mounted Chat through the SDK's in-memory
//! engine. The engine asks for a retry, but the next reply gives no table.

extern crate ui as gpui;

mod support;

use conversation_model::TurnState;
use conversation_model::schema::{DisplayOutcome, ToolOutcome};
use isonomic_app::testing::{TestHost, wait_until};
use isonomic_chat::{Chat, Route};
use ui::test::TestWindowExt as _;
use ui::{AppContext as _, ElementId, TestAppContext};

#[ui::test]
fn a_refused_table_without_rows_keeps_its_text_in_chat(cx: &mut TestAppContext) {
    cx.update(ui::init);
    let host = TestHost::new();
    support::name_engine_models(&host);
    host.engine().agents().with(|memory| {
        memory.model.calls(&[(
            "show_table",
            r#"{"columns":[{"title":"Rain"}],"fallback_text":"254 mm"}"#,
        )]);
        memory.model.text("Another city had 1,254 mm.");
        memory.model.text("Rainfall");
    });
    let open = host.open::<Chat>(cx);
    let shell = open
        .root::<Chat>(cx)
        .read_with(cx, |chat, _| chat.shell().clone());
    wait_until(cx, &shell, |shell| {
        shell.is_loaded() && shell.catalog().is_some()
    });
    cx.update_window(open.window.into(), |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.set_draft("Show the rainfall", window, cx)
        });
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .expect("Chat mounted");
    let view = shell.read_with(cx, |shell, _| {
        let Route::Session(id) = shell.route() else {
            panic!("the conversation opened");
        };
        shell.thread(id).cloned().expect("the conversation")
    });
    wait_until(cx, &view, |view| {
        view.thread()
            .turns()
            .last()
            .is_some_and(|turn| turn.state == TurnState::Done)
    });
    let fallback = view.read_with(cx, |view, _| {
        let thread = view.thread();
        let turn = &thread.turns()[0];
        assert_eq!(turn.reply(), "Another city had 1,254 mm.");
        let [call] = turn.tools.as_slice() else {
            panic!("expected a single display call");
        };
        assert_eq!(call.tool, "show_table");
        assert_eq!(call.outcome, Some(ToolOutcome::Error));
        assert_eq!(call.error_code.as_deref(), Some("display.invalid"));
        assert_eq!(call.display, Some(DisplayOutcome::Retry));
        assert!(
            call.output.contains("show_table: rows is required"),
            "{:?}",
            call.output
        );
        ElementId::Name(format!("fallback-{}", call.call.as_str()).into())
    });
    cx.run_until_parked();
    cx.update_window(open.window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.find(fallback.clone()).visible());
        let rendered = ui::base::test_support::texts(window);
        let visible: Vec<_> = rendered
            .iter()
            .filter(|part| part.visible() && part.path().contains(&fallback))
            .collect();
        let first = visible.first().expect("the fallback text was painted");
        assert_eq!(first.text(), "254 mm");
        for span in &visible {
            assert_eq!(span.text(), first.text());
            assert_eq!(span.bounds(), first.bounds(), "{visible:?}");
        }
    })
    .expect("Chat is still mounted");
}
