// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A question or an approval whose answer did not go. Shared by the screenshots and the
//! screen stories.

use conversation_host::{HostError, ScriptedKit, ScriptedReply, ScriptedTool};
use ui::ElementId;
use ui::test::{TestQueryExt as _, TestWindowExt as _};

use crate::scene::Scene;

/// A question answered in the person's own words, which did not go.
pub(crate) fn refused(scene: &mut Scene) {
    let ask = ScriptedTool::question("Which month?", &[("may", "May"), ("june", "June")]);
    scene.host().script(ScriptedReply::text("").with_tool(ask));
    let away = HostError::new("missing_user_action", "Try again from this window.");
    scene.host().refuse_next_answer(away);
    scene.send("Plan the launch");
    scene.host().finish();
    scene.settle();
    click_field(scene, "Or write your own…");
    scene.type_in("Late September, once the hall is free");
    scene.press("enter");
    scene.settle();
}

/// An allow that did not go: the request still waits, undecided.
pub(crate) fn approval_refused(scene: &mut Scene) {
    // Without a diff or a choice of how long: the kit's own have faults
    // (`docs/requests.md` O46).
    let path = r#"{"path":"Launch/brief.md"}"#;
    let edit = ScriptedTool::new(
        "edit_file",
        serde_json::from_str(path).expect("json"),
        "Edited Launch/brief.md.",
    )
    .asking("Edit Launch/brief.md")
    .kit(ScriptedKit {
        scope: "Launch".into(),
        preview: vec![("Path".into(), "Launch/brief.md".into())],
        reversible: true,
        remember: None,
    });
    scene.host().script(ScriptedReply::text("").with_tool(edit));
    let away = HostError::new("missing_user_action", "Try again from this window.");
    scene.host().refuse_next_answer(away);
    scene.send("Move the launch to June");
    scene.host().finish();
    scene.settle();
    scene
        .cx
        .update_window(scene.handle, |_, window, cx| {
            window.render_frame(cx);
            let elements = window.elements();
            let allow = elements
                .iter()
                .find(|e| e.label().is_some_and(|said| said.starts_with("Allow")));
            let id = allow.and_then(|e| e.path().last().cloned());
            window.click(id.expect("the allow button"), cx);
        })
        .expect("the window is open");
    scene.settle();
}

/// Put the keyboard in the field that shows `placeholder`.
fn click_field(scene: &mut Scene, placeholder: &str) {
    let field = scene
        .cx
        .update_window(scene.handle, |_, window, cx| {
            window.render_frame(cx);
            let elements = window.elements();
            let field = elements
                .iter()
                .find(|e| e.placeholder() == Some(placeholder));
            let path = field.expect("the field").path().to_vec();
            let named =
                |id: &&ElementId| matches!(id, ElementId::NamedInteger(name, _) if name == "input");
            path.iter().rev().find(named).cloned()
        })
        .expect("the window is open");
    scene
        .cx
        .update_window(scene.handle, |_, window, cx| {
            window.click(field.expect("its id"), cx);
        })
        .expect("the window is open");
    scene.settle();
}
