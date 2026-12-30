// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A tool kit's approval: Isonomic UI's permission prompt, with what the
//! call touches, what it will do shown whole, and only the choices the
//! request offers. No key allows by default; an answer that is not a clear
//! allow is a denial, and "once" is remembered for nothing.

use conversation_model::schema::{Decision, Effect, Remember};
use conversation_model::{Approval, ToolUse};
use ui::component::IconName;
use ui::extra::inline_diff_review::InlineDiffReview;
use ui::extra::permission_prompt::{
    PermissionDecision, PermissionItem, PermissionPreview, PermissionPrompt, PermissionRisk,
    PermissionScope,
};
use ui::prelude::*;
use ui::{ElementId, SharedString, div};

use crate::ConversationCopy;
use crate::tools::DecideHandler;

/// Whether an approval came from a tool kit: it names what it touches, shows
/// a preview or offers to remember.
pub(crate) fn is_kit(approval: &Approval) -> bool {
    approval.scope.is_some() || !approval.preview.is_empty() || approval.remember.is_some()
}

/// The choices a request offers, longest last. Without `remember`, once.
pub(crate) fn scopes(remember: Option<&Remember>) -> Vec<PermissionScope> {
    match remember {
        Some(Remember::Always) => vec![
            PermissionScope::Once,
            PermissionScope::Chat,
            PermissionScope::Always,
        ],
        Some(Remember::Session) => vec![PermissionScope::Once, PermissionScope::Chat],
        _ => vec![PermissionScope::Once],
    }
}

/// What the person's answer sends: allow or deny, and how long to remember
/// an allow, never longer than the request offered.
pub(crate) fn answer(
    decision: Option<&PermissionDecision>,
    offered: Option<&Remember>,
) -> (Decision, Option<Remember>) {
    let Some(decision) = decision.filter(|d| d.allow) else {
        return (Decision::Deny, None);
    };
    let asked = match decision.scope {
        PermissionScope::Chat => Some(Remember::Session),
        PermissionScope::Always => Some(Remember::Always),
        // A timed right has no engine equivalent: once.
        PermissionScope::Once | PermissionScope::Timed => None,
    };
    let allowed = scopes(offered);
    let within = match &asked {
        Some(Remember::Session) => allowed.contains(&PermissionScope::Chat),
        Some(Remember::Always) => allowed.contains(&PermissionScope::Always),
        _ => true,
    };
    (Decision::Allow, if within { asked } else { None })
}

fn risk(approval: &Approval) -> PermissionRisk {
    if approval.reversible == Some(false) {
        PermissionRisk::Destructive
    } else if approval.effects.contains(&Effect::ExecutesCode)
        || approval.effects.contains(&Effect::ActsOutward)
    {
        PermissionRisk::Risky
    } else {
        PermissionRisk::Safe
    }
}

/// The element id of a kit approval's prompt.
pub fn permission_prompt_id(approval: &conversation_model::schema::ApprovalId) -> ElementId {
    ElementId::Name(format!("permission-{}", approval.as_str()).into())
}

/// Only the built-in move uses these two path arguments. A connected
/// operation can have the same name with a different meaning.
pub(crate) fn move_paths(tool: &ToolUse) -> Option<(&str, &str)> {
    if tool.tool != "move_path"
        || tool.kind != conversation_model::schema::ToolKind::Engine
        || !matches!(&tool.input, conversation_model::schema::Value::Object(fields) if fields.len() == 2)
    {
        return None;
    }
    let from = tool.input_text_field("from")?;
    let to = tool.input_text_field("to")?;
    (!from.trim().is_empty() && !to.trim().is_empty() && from != to).then_some((from, to))
}

/// Keep the host's preview authoritative. Never fill in a missing or
/// redacted path from the call, even if the other endpoint is visible.
fn path_label<'a>(paths: Option<(&str, &str)>, label: &'a str, value: &str) -> &'a str {
    match (paths, label) {
        (Some((from, _)), "Path") if value == from => "From",
        (Some((_, to)), "Path") if value == to => "To",
        _ => label,
    }
}

/// The prompt for a tool kit's approval.
pub(crate) fn prompt(
    tool: Option<&ToolUse>,
    approval: &Approval,
    copy: &ConversationCopy,
    on_decide: Option<&DecideHandler>,
) -> impl IntoElement {
    let mut prompt = PermissionPrompt::new(
        permission_prompt_id(&approval.id),
        copy.permission_who.clone(),
        approval.summary.clone(),
    )
    .risk(risk(approval))
    // A view only read shows what was asked, without buttons.
    .read_only(on_decide.is_none())
    .scopes(scopes(approval.remember.as_ref()))
    .default_scope(PermissionScope::Once)
    // Held at undecided, or the prompt would say it was allowed as soon as
    // it is pressed, and still say so after the answer was refused.
    .decision(None)
    // No key allows by default, whatever the risk.
    .deliberate_allow(true);
    let paths = tool.and_then(move_paths);
    if paths.is_some() {
        prompt = prompt.target_icon(IconName::Folder);
    }
    if let Some(scope) = &approval.scope {
        prompt = prompt.target(scope.label.clone());
    }
    // An edit shows what it changes; other long values are shown whole.
    let edit = tool.and_then(|tool| {
        let find = tool.input_text_field("find")?;
        let replace = tool.input_text_field("replace")?;
        Some((find.to_owned(), replace.to_owned()))
    });
    // Even a short command can overflow a narrow row. Give the command
    // the wrapped preview before considering other long fields.
    let command = tool
        .filter(|tool| tool.tool == "run_command")
        .and_then(|tool| tool.input_text_field("command"));
    let preview = approval
        .preview
        .iter()
        .position(|item| command == Some(item.value.as_str()))
        .or_else(|| {
            approval
                .preview
                .iter()
                .position(|item| item.value.contains('\n') || item.value.chars().count() > 48)
        });
    for (index, item) in approval.preview.iter().enumerate() {
        let label = path_label(paths, &item.label, &item.value).to_owned();
        if preview == Some(index) {
            prompt = prompt.preview(PermissionPreview::new(item.value.clone()).title(label));
        } else {
            prompt = prompt.item(PermissionItem::new(label).meta(item.value.clone()));
        }
    }
    if let (Some((find, replace)), None) = (edit, preview) {
        let diff = InlineDiffReview::new(
            ElementId::Name(format!("permission-diff-{}", approval.id.as_str()).into()),
            find,
            replace,
        );
        prompt = prompt.preview(PermissionPreview::new(SharedString::default()).diff(diff));
    }
    if let Some(on_decide) = on_decide.cloned() {
        let (id, offered) = (approval.id.clone(), approval.remember.clone());
        prompt = prompt.on_decision_change(move |decision, window, cx| {
            let (decision, remember) = answer(decision, offered.as_ref());
            on_decide(id.clone(), decision, remember, window, cx);
        });
    }
    div().w_full().child(prompt)
}

/// How a decided kit approval reads on its call's row.
pub(crate) fn decided(approval: &Approval, copy: &ConversationCopy) -> Option<SharedString> {
    if !is_kit(approval) || !approval.allowed() {
        return None;
    }
    Some(match approval.remembered {
        Some(Remember::Session) => copy.allowed_chat.clone(),
        Some(Remember::Always) => copy.allowed_always.clone(),
        _ => copy.allowed_once.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn move_preview_only_names_exact_disclosed_endpoints() {
        let paths = Some(("Notes/a", "Notes/b"));
        assert_eq!(path_label(paths, "Path", "Notes/a"), "From");
        assert_eq!(path_label(paths, "Path", "Notes/b"), "To");
        assert_eq!(path_label(paths, "Path", "Notes/…"), "Path");
        assert_eq!(path_label(paths, "Overwrite", "Notes/b"), "Overwrite");
        assert_eq!(path_label(None, "Path", "Notes/a"), "Path");
    }

    fn said(allow: bool, scope: PermissionScope) -> PermissionDecision {
        PermissionDecision {
            allow,
            scope,
            at: Instant::now(),
            until: None,
        }
    }

    #[test]
    fn the_choices_offered_equal_the_requests_remember() {
        assert_eq!(scopes(None), [PermissionScope::Once]);
        assert_eq!(scopes(Some(&Remember::Once)), [PermissionScope::Once]);
        assert_eq!(
            scopes(Some(&Remember::Always)),
            [
                PermissionScope::Once,
                PermissionScope::Chat,
                PermissionScope::Always
            ]
        );
        assert_eq!(
            scopes(Some(&Remember::Session)),
            [PermissionScope::Once, PermissionScope::Chat]
        );
    }

    #[test]
    fn only_a_clear_allow_allows_and_never_longer_than_offered() {
        let session = Some(Remember::Session);
        assert_eq!(answer(None, session.as_ref()), (Decision::Deny, None));
        assert_eq!(
            answer(Some(&said(false, PermissionScope::Chat)), session.as_ref()),
            (Decision::Deny, None)
        );
        assert_eq!(
            answer(Some(&said(true, PermissionScope::Chat)), session.as_ref()),
            (Decision::Allow, Some(Remember::Session))
        );
        assert_eq!(
            answer(Some(&said(true, PermissionScope::Always)), session.as_ref()),
            (Decision::Allow, None)
        );
        assert_eq!(
            answer(Some(&said(true, PermissionScope::Timed)), session.as_ref()),
            (Decision::Allow, None)
        );
        assert_eq!(
            answer(Some(&said(true, PermissionScope::Chat)), None),
            (Decision::Allow, None)
        );
    }
}
