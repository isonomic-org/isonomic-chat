// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A question whose answer did not go. Shared by the screenshots and the
//! screen stories.

use conversation_host::{HostError, ScriptedReply, ScriptedTool};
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
