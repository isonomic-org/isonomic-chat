// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Show only what the host reported. A write with no recorded diff
//! cannot tell us the previous file contents.

use super::{SurfaceContext, ToolBinding, ToolRow, ToolSurface};
use crate::ConversationCopy;
use conversation_model::ToolUse;
use conversation_model::schema::{ToolOutcome, Value};
use ui::extra::code_block::CodeBlock;
use ui::{AnyElement, IntoElement as _};

pub(super) fn diff(call: &ToolUse) -> Option<impl Iterator<Item = &str>> {
    if call.outcome != Some(ToolOutcome::Ok) {
        return None;
    }
    let Value::Array(hunks) = call.meta.as_ref()?.get("diff")? else {
        return None;
    };
    let texts = hunks.iter().map(|hunk| hunk.get("text")?.as_str());
    if hunks.is_empty() || texts.clone().any(|text| text.is_none_or(str::is_empty)) {
        return None;
    }
    Some(texts.flatten())
}

pub(super) struct Command;

impl ToolBinding for Command {
    fn name(&self) -> &'static str {
        "run_command"
    }

    fn row(&self, call: &ToolUse, _: &ConversationCopy) -> ToolRow {
        ToolRow {
            label: crate::plain::label(self.name()).into(),
            target: call
                .input_text_field("command")
                .map(|command| command.to_owned().into()),
            open_on_error: true,
        }
    }

    fn offers(&self, surface: ToolSurface, call: &ToolUse) -> bool {
        surface == ToolSurface::Result
            && call.outcome == Some(ToolOutcome::Ok)
            && !call.output.is_empty()
    }

    fn surface(
        &self,
        surface: ToolSurface,
        call: &ToolUse,
        cx: &SurfaceContext,
        _: &ui::App,
    ) -> Option<AnyElement> {
        self.offers(surface, call).then(|| {
            CodeBlock::new(cx.id.clone(), call.output.clone())
                .wrap(true)
                .fold_after(16)
                .copyable(true)
                .into_any_element()
        })
    }
}
