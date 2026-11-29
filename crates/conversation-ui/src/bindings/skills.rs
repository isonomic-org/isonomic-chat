// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Skills: a row for a skill the model loaded, naming the skill and where
//! it came from (bundled, the app's own or the person's), for a search of
//! the skills, and for a skill the model proposed to save. A refused save
//! opens its row so its reason shows.

use conversation_model::ToolUse;
use std::rc::Rc;
use ui::SharedString;

use super::{ToolBinding, ToolRow};
use crate::ConversationCopy;

pub(super) fn bindings() -> Vec<Rc<dyn ToolBinding>> {
    vec![Rc::new(View), Rc::new(Search), Rc::new(Save)]
}

/// The skill's name: the host's, else the model's.
fn skill(call: &ToolUse) -> Option<String> {
    call.meta_text("skill")
        .or_else(|| call.meta_text("name"))
        .or_else(|| call.input_text_field("name"))
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
}

/// Where the skill came from, in the app's words.
fn root(call: &ToolUse, copy: &ConversationCopy) -> Option<SharedString> {
    match call.meta_text("root")? {
        "bundled" => Some(copy.skill_bundled.clone()),
        "app" => Some(copy.skill_app.clone()),
        "personal" => Some(copy.skill_personal.clone()),
        _ => None,
    }
}

fn row(label: &SharedString, target: Option<String>) -> ToolRow {
    ToolRow {
        label: label.clone(),
        target: target.map(SharedString::from),
        open_on_error: true,
    }
}

struct View;

impl ToolBinding for View {
    fn name(&self) -> &'static str {
        "skill_view"
    }

    fn row(&self, call: &ToolUse, copy: &ConversationCopy) -> ToolRow {
        let target = skill(call).map(|name| match root(call, copy) {
            Some(root) => format!("{name} · {root}"),
            None => name,
        });
        row(&copy.skill_view, target)
    }
}

struct Search;

impl ToolBinding for Search {
    fn name(&self) -> &'static str {
        "skill_search"
    }

    fn row(&self, call: &ToolUse, copy: &ConversationCopy) -> ToolRow {
        let query = call
            .input_text_field("query")
            .map(str::trim)
            .filter(|q| !q.is_empty())
            .map(|q| format!("\u{201c}{q}\u{201d}"));
        row(&copy.skill_search, query)
    }
}

struct Save;

impl ToolBinding for Save {
    fn name(&self) -> &'static str {
        "skill_save"
    }

    fn row(&self, call: &ToolUse, copy: &ConversationCopy) -> ToolRow {
        row(&copy.skill_save, skill(call))
    }
}
