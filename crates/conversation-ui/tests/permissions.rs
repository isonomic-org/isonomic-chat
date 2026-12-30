// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A tool kit's approval: the permission prompt in place of the plain
//! approval card, the choices the request offers, what the decision
//! remembers, the decided call's row, and requests that run side by side.

extern crate ui as gpui;

use conversation_host::{
    ConversationHost, HostError, ScriptedHost, ScriptedKit, ScriptedReply, ScriptedTool,
};
use conversation_model::schema::{Decision, Remember, Value};
use conversation_model::{Thread, Turn, TurnState};
use conversation_ui::{
    ConversationCopy, ConversationView, ToolRegistry, approval_card_id, approval_refused_id,
    permission_prompt_id,
};
use harness_testkit::fixtures;
use std::rc::Rc;
use ui::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use ui::{
    AppContext as _, Bounds, ElementId, Entity, TestAppContext, WindowBounds, WindowHandle,
    WindowOptions, base::Root, px, size,
};

struct Harness {
    window: WindowHandle<Root>,
    view: Entity<ConversationView>,
    host: ScriptedHost,
}

fn open(cx: &mut TestAppContext) -> Harness {
    cx.update(ui::init);
    let host = ScriptedHost::new();
    let (window, view) = cx.update(|cx| {
        let shared: Rc<dyn ConversationHost> = Rc::new(host.clone());
        let (window, view) = ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Default::default(),
                    size: size(px(900.), px(1200.)),
                })),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                cx.new(|cx| {
                    ConversationView::new(shared, "test", ConversationCopy::default(), window, cx)
                })
            },
        )
        .expect("open the test window");
        (window.downcast::<Root>().expect("a root view"), view)
    });
    Harness { window, view, host }
}

fn edit(remember: Option<Remember>, reversible: bool) -> ScriptedTool {
    let input: Value = serde_json::from_str(
        r#"{"path":"Design/brief.md","find":"Owner: Sam","replace":"Owner: Alex"}"#,
    )
    .expect("json");
    ScriptedTool::new(
        "edit_file",
        input,
        "Edited Design/brief.md. Lines 4 to 4 now read:\nOwner: Alex\n",
    )
    .asking("Edit Design/brief.md")
    .kit(ScriptedKit {
        scope: "Design".into(),
        preview: vec![
            ("Path".into(), "Design/brief.md".into()),
            ("Find".into(), "Owner: Sam".into()),
            ("Replace with".into(), "Owner: Alex".into()),
        ],
        reversible,
        remember,
    })
}

impl Harness {
    fn settle(&self, cx: &mut TestAppContext) {
        cx.run_until_parked();
        self.host.finish();
        cx.run_until_parked();
    }

    fn send(&self, cx: &mut TestAppContext, prompt: &str) {
        cx.update(|cx| {
            self.view
                .update(cx, |view, cx| view.send(prompt.into(), cx))
        });
        self.settle(cx);
    }

    fn last(&self, cx: &mut TestAppContext) -> Turn {
        cx.update(|cx| self.view.read(cx).thread().turns().last().cloned())
            .expect("a turn")
    }

    fn shows(&self, cx: &mut TestAppContext, id: ElementId) -> bool {
        self.settle(cx);
        cx.update_window(self.window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            window.try_find(id).is_some()
        })
        .expect("the window is open")
    }

    /// Press the button that starts with this label.
    fn press(&self, cx: &mut TestAppContext, label: &str) {
        self.settle(cx);
        cx.update_window(self.window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            let elements = window.elements();
            let button = elements
                .iter()
                .find(|e| e.label().is_some_and(|said| said.starts_with(label)));
            let id = button.and_then(|e| e.path().last().cloned());
            window.click(id.unwrap_or_else(|| panic!("no {label:?}")), cx);
        })
        .expect("the window is open");
        self.settle(cx);
    }

    fn decide(&self, cx: &mut TestAppContext, decision: Decision, remember: Option<Remember>) {
        let approval = self
            .last(cx)
            .pending_approval()
            .expect("an approval")
            .id
            .clone();
        cx.update(|cx| {
            self.view.update(cx, |view, cx| {
                view.decide_remembering(approval, decision, remember, cx)
            })
        });
        self.settle(cx);
    }
}

#[ui::test]
fn a_kit_approval_asks_with_the_permission_prompt(cx: &mut TestAppContext) {
    let h = open(cx);
    h.host.script(
        ScriptedReply::text("Alex owns the brief now.")
            .with_tool(edit(Some(Remember::Session), true)),
    );
    h.send(cx, "Make Alex the owner of the brief.");
    let approval = h.last(cx).pending_approval().expect("it asks").clone();
    assert_eq!(
        approval.scope.as_ref().map(|s| s.label.as_str()),
        Some("Design")
    );
    assert_eq!(approval.preview.len(), 3);
    assert_eq!(approval.remember, Some(Remember::Session));
    assert!(h.shows(cx, permission_prompt_id(&approval.id)));
    assert!(
        !h.shows(cx, approval_card_id(&approval.id)),
        "not the plain approval card"
    );
}

#[ui::test]
fn plain_enter_leaves_a_command_undecided(cx: &mut TestAppContext) {
    let h = open(cx);
    let command = ScriptedTool::new(
        "run_command",
        serde_json::from_str(r#"{"command":"make test","path":"Design"}"#).expect("command"),
        "Done.",
    )
    .asking("Run make test")
    .kit(ScriptedKit {
        scope: "Design".into(),
        preview: vec![("Command".into(), "make test".into())],
        reversible: false,
        remember: None,
    });
    h.host
        .script(ScriptedReply::text("Done.").with_tool(command));
    h.send(cx, "Check the project.");
    let id = h.last(cx).pending_approval().expect("it asks").id.clone();
    assert!(h.shows(cx, (permission_prompt_id(&id), "preview").into()));
    assert!(h.shows(cx, permission_prompt_id(&id)));
    cx.update_window(h.window.into(), |_, window, cx| {
        h.view.update(cx, |view, cx| view.show_gate(window, cx));
        window.render_frame(cx);
        window.press("tab", cx);
        window.press("enter", cx);
    })
    .expect("the window is open");
    h.settle(cx);
    assert!(h.host.remembered().is_empty());
    assert_eq!(h.last(cx).pending_approval().map(|a| &a.id), Some(&id));
    assert!(h.shows(cx, permission_prompt_id(&id)));
}

#[ui::test]
fn an_allow_for_this_chat_is_remembered_and_the_row_says_so(cx: &mut TestAppContext) {
    let h = open(cx);
    h.host.script(
        ScriptedReply::text("Alex owns the brief now.")
            .with_tool(edit(Some(Remember::Session), true)),
    );
    h.send(cx, "Make Alex the owner of the brief.");
    h.decide(cx, Decision::Allow, Some(Remember::Session));
    assert_eq!(h.host.remembered(), [Some(Remember::Session)]);
    let turn = h.last(cx);
    assert_eq!(turn.state, TurnState::Done);
    assert_eq!(turn.approvals[0].remembered, Some(Remember::Session));
}

/// The prompt keeps no answer of its own: one the host refused is not
/// shown as given, the choice of how long stays, and nothing goes until
/// the person allows again.
#[ui::test]
fn a_refused_allow_never_reads_as_allowed(cx: &mut TestAppContext) {
    let h = open(cx);
    h.host.script(
        ScriptedReply::text("Alex owns the brief now.")
            .with_tool(edit(Some(Remember::Session), true)),
    );
    h.send(cx, "Make Alex the owner of the brief.");
    let approval = h.last(cx).pending_approval().expect("it asks").id.clone();
    h.press(cx, "This chat");
    h.host.refuse_next_answer(HostError::new(
        "missing_user_action",
        "Try again from this window.",
    ));
    h.press(cx, "Allow for this chat");
    assert!(h.last(cx).pending_approval().is_some(), "undecided");
    assert!(h.shows(cx, approval_refused_id(&approval)), "it says why");
    h.press(cx, "Allow for this chat");
    assert_eq!(h.host.remembered().last(), Some(&Some(Remember::Session)));
    let turn = h.last(cx);
    assert_eq!(turn.state, TurnState::Done);
    assert_eq!(turn.approvals[0].remembered, Some(Remember::Session));
}

/// A key held down answers once: its repeats do not send a refused answer
/// again.
#[ui::test]
fn a_key_held_past_a_refusal_answers_nothing(cx: &mut TestAppContext) {
    for key in ["secondary-enter", "escape"] {
        let h = open(cx);
        h.host
            .script(ScriptedReply::text("Done.").with_tool(edit(None, true)));
        h.send(cx, "Make Alex the owner of the brief.");
        let approval = h.last(cx).pending_approval().expect("it asks").id.clone();
        h.host
            .refuse_next_answer(HostError::new("unavailable", "The engine is stopping."));
        // Show, then Tab: the keyboard is on the prompt itself.
        cx.update_window(h.window.into(), |_, window, cx| {
            window.render_frame(cx);
            h.view.update(cx, |view, cx| view.show_gate(window, cx));
            window.render_frame(cx);
            window.press("tab", cx);
        })
        .expect("the window is open");
        for held in [false, true, true] {
            cx.update_window(h.window.into(), |_, window, cx| {
                window.key_down(key, held, cx);
            })
            .expect("the window is open");
            h.settle(cx);
            assert!(
                h.shows(cx, approval_refused_id(&approval)),
                "{key}: refused"
            );
            assert!(h.last(cx).pending_approval().is_some(), "{key}: undecided");
        }
    }
}

#[ui::test]
fn a_stop_never_drops_a_send_and_answered_requests_leave(cx: &mut TestAppContext) {
    let h = open(cx);
    h.host
        .script(ScriptedReply::text("Done.").with_tool(edit(None, true)));
    h.send(cx, "Make Alex the owner of the brief.");
    h.decide(cx, Decision::Allow, None);
    cx.update(|cx| assert_eq!(h.view.read(cx).pending_requests(), 0));
    // A send and a stop asked for together: the send still goes out.
    h.host.script(ScriptedReply::text("Again."));
    cx.update(|cx| {
        h.view.update(cx, |view, cx| {
            view.send("Once more.".into(), cx);
            view.stop(cx);
        })
    });
    h.settle(cx);
    let turns = cx.update(|cx| h.view.read(cx).thread().turns().len());
    assert_eq!(turns, 2);
    assert_ne!(h.last(cx).state, TurnState::Sending);
    cx.update(|cx| assert_eq!(h.view.read(cx).pending_requests(), 0));
}

#[ui::test]
fn a_denial_remembers_nothing(cx: &mut TestAppContext) {
    let h = open(cx);
    h.host
        .script(ScriptedReply::text("I left it.").with_tool(edit(Some(Remember::Session), true)));
    h.send(cx, "Make Alex the owner of the brief.");
    h.decide(cx, Decision::Deny, Some(Remember::Session));
    assert_eq!(h.host.remembered(), [None]);
    assert!(!h.last(cx).approvals[0].allowed());
}

#[test]
fn the_write_fixture_names_each_change() {
    let thread = Thread::from_events(&fixtures::kits_files_write().events);
    let (registry, copy) = (ToolRegistry::standard(), ConversationCopy::default());
    let labels: Vec<String> = thread
        .turns()
        .iter()
        .flat_map(|turn| turn.tools.iter())
        .map(|call| {
            registry
                .row(call, &copy)
                .expect("a files-kit row")
                .label
                .to_string()
        })
        .collect();
    for label in ["Edit file", "Write file", "Move", "Move to Trash"] {
        assert!(
            labels.iter().any(|l| l == label),
            "no {label} row: {labels:?}"
        );
    }
    // Its approvals carry what the prompt needs.
    let asked: Vec<_> = thread
        .turns()
        .iter()
        .flat_map(|t| t.approvals.clone())
        .collect();
    assert!(!asked.is_empty());
    assert!(
        asked
            .iter()
            .all(|a| a.scope.is_some() && !a.preview.is_empty())
    );
    assert!(
        asked
            .iter()
            .any(|a| a.remembered == Some(Remember::Session))
    );
}

#[ui::test]
fn the_default_allow_does_not_grant_the_next_write(cx: &mut TestAppContext) {
    let h = open(cx);
    for _ in 0..2 {
        h.host
            .script(ScriptedReply::text("Saved.").with_tool(edit(Some(Remember::Session), true)));
        h.send(cx, "Update the brief.");
        assert!(h.last(cx).pending_approval().is_some());
        h.press(cx, "Allow this once");
        assert_eq!(h.last(cx).state, TurnState::Done);
    }
    assert_eq!(h.host.remembered(), [None, None]);
}
