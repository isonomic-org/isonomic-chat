// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a story plays: a conversation view over the scripted host, or over
//! a written log, in a test window; and how a story names what it draws.

use super::log::full;
use conversation_host::{
    ConversationHost, FixtureHost, ScriptedHost, ScriptedKit, ScriptedReply, ScriptedTool,
};
use conversation_model::schema::{
    Confirm, DisplayOutcome, Remember, SessionEvent, SessionId, Value,
};
use conversation_model::{Ask, Turn};
use conversation_ui::{
    AskContext, ConversationCopy, ConversationView, StatusButton, approval_card_id, ask_tool_specs,
    detail_button_id, gate_frame_id, permission_prompt_id, tool_row_id, widget_id,
};
use serde_json::Value as Json;
use std::rc::Rc;
use ui::base::Root;
use ui::test::{ClickOptions, ElementSnapshot, TestQueryExt as _, TestWindowExt as _};
use ui::{
    App, AppContext as _, Bounds, Context, ElementId, Entity, TestAppContext, Window, WindowBounds,
    WindowHandle, WindowOptions, px, size,
};

/// A value of the kit's from the same value as a story has it.
pub fn value(json: &Json) -> Value {
    serde_json::from_value(full(json)).expect("a value")
}

/// A value of the kit's as a story has it.
pub fn json<T: serde::Serialize>(value: &T) -> Json {
    serde_json::to_value(value).expect("json")
}

pub struct Stage {
    pub host: Rc<dyn ConversationHost>,
    /// The scripted host, unless the story plays a written log.
    pub scripted: ScriptedHost,
    pub view: Entity<ConversationView>,
    window: WindowHandle<Root>,
    /// The turn a story looks at; the last unless it says.
    pub turn: Option<usize>,
}

fn window(
    cx: &mut TestAppContext,
    host: Rc<dyn ConversationHost>,
    session: Option<SessionId>,
    width: f32,
) -> (WindowHandle<Root>, Entity<ConversationView>) {
    let (window, view) = cx
        .update(|cx| {
            let bounds = Bounds {
                origin: Default::default(),
                size: size(px(width), px(1400.)),
            };
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            };
            ui::open_window(options, cx, move |window, cx| {
                let copy = ConversationCopy::default();
                cx.new(|cx| {
                    let mut view = match session {
                        Some(session) => ConversationView::open(host, session, copy, window, cx),
                        None => ConversationView::new(host, "test", copy, window, cx),
                    };
                    view.set_ask_tools(ask_tool_specs(), cx);
                    view
                })
            })
        })
        .expect("a test window");
    (window.downcast::<Root>().expect("a root view"), view)
}

impl Stage {
    pub fn new(cx: &mut TestAppContext) -> Self {
        cx.update(ui::init);
        let scripted = ScriptedHost::new();
        let host: Rc<dyn ConversationHost> = Rc::new(scripted.clone());
        let (window, view) = window(cx, host.clone(), None, 900.);
        Self {
            host,
            scripted,
            view,
            window,
            turn: None,
        }
    }

    /// Another conversation with the same host, in its own window.
    pub fn beside(&self, cx: &mut TestAppContext) -> Self {
        let (window, view) = window(cx, self.host.clone(), None, 900.);
        Self {
            host: self.host.clone(),
            scripted: self.scripted.clone(),
            view,
            window,
            turn: None,
        }
    }

    /// What each watched element is, and where it is drawn.
    pub fn places(&self, cx: &mut TestAppContext) -> String {
        self.frame(cx, |window, _| {
            let all = window.elements().into_iter();
            all.map(|e| format!("{:?} {:?} {:?}", e.role(), e.label(), e.bounds()))
                .collect::<Vec<_>>()
                .join("\n")
        })
    }

    /// Play a written log in place of the scripted host.
    pub fn open_log(&mut self, cx: &mut TestAppContext, events: &[SessionEvent]) {
        self.host = Rc::new(FixtureHost::new(events));
        self.reopen(cx, 900.);
    }

    /// Open the session again in a new window, as after a restart.
    pub fn reopen(&mut self, cx: &mut TestAppContext, width: f32) {
        let session = cx
            .update(|cx| self.view.read(cx).session())
            .unwrap_or_else(|| SessionId::new(super::log::SESSION));
        self.window
            .update(cx, |_, window, _| window.remove_window())
            .expect("the window is open");
        (self.window, self.view) = window(cx, self.host.clone(), Some(session), width);
        self.settle(cx);
    }

    /// Close the window, so the next story starts with none.
    pub fn close(self, cx: &mut TestAppContext) {
        self.window
            .update(cx, |_, window, _| window.remove_window())
            .expect("the window is open");
        cx.run_until_parked();
    }

    /// Let every request land and every reply write to where it waits.
    pub fn settle(&self, cx: &mut TestAppContext) {
        cx.run_until_parked();
        self.scripted.finish();
        cx.run_until_parked();
        self.frame(cx, |_, _| ());
        cx.run_until_parked();
    }

    pub fn frame<R>(
        &self,
        cx: &mut TestAppContext,
        f: impl FnOnce(&mut Window, &mut App) -> R,
    ) -> R {
        cx.update_window(self.window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            f(window, cx)
        })
        .expect("the window is open")
    }

    pub fn update(
        &self,
        cx: &mut TestAppContext,
        f: impl FnOnce(&mut ConversationView, &mut Context<ConversationView>),
    ) {
        cx.update(|cx| self.view.update(cx, f));
    }

    pub fn turn(&self, cx: &mut TestAppContext) -> Result<Turn, String> {
        cx.update(|cx| {
            let view = self.view.read(cx);
            let thread = view.thread();
            let turns = thread.turns();
            let at = self.turn.unwrap_or(turns.len().saturating_sub(1));
            turns.get(at).cloned()
        })
        .ok_or_else(|| "there is no such turn".into())
    }

    pub fn find(&self, cx: &mut TestAppContext, id: ElementId) -> Option<ElementSnapshot> {
        cx.run_until_parked();
        // A card that is not watched itself is where its first part is.
        self.frame(cx, move |window, _| {
            let inside = |e: &ElementSnapshot| e.visible() && e.path().contains(&id);
            window
                .try_find(id.clone())
                .or_else(|| window.elements().into_iter().find(inside))
        })
    }

    /// Click an element, if it is drawn; the middle of it, or a corner.
    pub fn click(&self, cx: &mut TestAppContext, target: &str, corner: bool) -> Result<(), String> {
        let id = self.id(cx, target)?;
        if self.find(cx, id.clone()).is_none() {
            return Err(format!("{target} is not drawn, so it takes no click"));
        }
        let options = match corner {
            true => ClickOptions::new().with_offset(ui::point(px(6.), px(6.))),
            false => ClickOptions::new(),
        };
        self.frame(cx, move |window, cx| {
            window.click_with_options(id, options, cx)
        });
        Ok(())
    }

    /// The control with this label, the last drawn first.
    pub fn labelled(&self, cx: &mut TestAppContext, label: &str) -> Option<ElementSnapshot> {
        use ui::Role::{Label, Note, Splitter};
        let words = |role| matches!(role, Some(Label | Note | Splitter));
        self.frame(cx, |window, _| {
            let all = window.elements().into_iter().rev();
            all.into_iter()
                .find(|e| e.label() == Some(label) && e.visible() && !words(e.role()))
        })
    }

    /// Click the control with this label, `times` times before what the
    /// first click sent can land.
    pub fn push(&self, cx: &mut TestAppContext, label: &str, times: usize) -> Result<(), String> {
        let button = self
            .labelled(cx, label)
            .ok_or_else(|| format!("there is no {label:?} to press"))?;
        let at = button.bounds().center();
        self.frame(cx, |window, cx| {
            for _ in 0..times {
                window.drag(at, at, cx);
            }
        });
        Ok(())
    }

    /// The buttons in an element that have no name.
    pub fn nameless(&self, cx: &mut TestAppContext, id: ElementId) -> Vec<String> {
        self.frame(cx, |window, _| {
            let all = window.elements().into_iter();
            all.filter(|e| e.path().contains(&id) && e.role() == Some(ui::Role::Button))
                .filter(|e| e.label().is_none_or(|label| label.trim().is_empty()))
                .map(|e| format!("{:?}", e.path().last()))
                .collect()
        })
    }

    /// The words drawn in an element, or in the whole window for `window`.
    pub fn words(&self, cx: &mut TestAppContext, target: &str) -> Result<String, String> {
        let id = match target {
            "window" => None,
            _ => Some(self.id(cx, target)?),
        };
        Ok(self.frame(cx, move |window, _| {
            let texts = ui::base::test_support::texts(window).into_iter();
            let names = window.elements().into_iter();
            let inside = |path: &[ElementId]| id.as_ref().is_none_or(|id| path.contains(id));
            texts
                .filter(|text| inside(text.path()))
                .map(|text| text.text().to_owned())
                .chain(
                    names
                        .filter(|e| inside(e.path()))
                        .flat_map(|e| [e.label(), e.description(), e.placeholder()].map(own))
                        .flatten(),
                )
                .collect::<Vec<_>>()
                .join("\n")
        }))
    }

    /// The element a story names: `widget:0`, `row:0`, `detail:0`,
    /// `gate:0`, `permission:0`, `frame:0` (each by its place in the turn),
    /// `ask`, `status:Stop`, or any other id as it is; `/part` after it
    /// names a part.
    pub fn id(&self, cx: &mut TestAppContext, target: &str) -> Result<ElementId, String> {
        let (whole, part) = match target.split_once('/') {
            Some((whole, part)) => (whole, Some(part)),
            None => (target, None),
        };
        let (name, nth) = match whole.split_once(':') {
            Some((name, nth)) => (name, nth),
            None => (whole, ""),
        };
        let nth_of = || {
            nth.parse::<usize>()
                .map_err(|_| format!("{target}: which?"))
        };
        let turn = self.turn(cx);
        let call = || {
            let tools = turn.clone()?.tools;
            let tool = tools.get(nth_of()?).ok_or("no such call")?;
            Ok::<_, String>(tool.call.clone())
        };
        let gate = || {
            let approvals = turn.clone()?.approvals;
            let approval = approvals.get(nth_of()?).ok_or("no such approval")?;
            Ok::<_, String>(approval.id.clone())
        };
        let id = match name {
            "widget" => widget_id(&call()?),
            "writing" => {
                let turn = turn?;
                let writing = turn.writing().next().ok_or("nothing is being written")?;
                widget_id(&writing.call)
            }
            "row" => tool_row_id(&call()?),
            "detail" => detail_button_id(&call()?),
            "gate" => approval_card_id(&gate()?),
            "permission" => permission_prompt_id(&gate()?),
            "frame" => gate_frame_id(&gate()?),
            "ask" => {
                let part = part.ok_or("an ask is named by a part")?;
                return Ok(AskContext::part_id(&self.ask(cx)?, part));
            }
            "status" => {
                let which = button(nth)?;
                return cx
                    .update(|cx| self.view.read(cx).status_button(which))
                    .ok_or_else(|| format!("the status bar has no {nth}"));
            }
            other => ElementId::Name(other.to_owned().into()),
        };
        Ok(match part {
            Some(part) => ElementId::NamedChild(id.into(), part.to_owned().into()),
            None => id,
        })
    }

    /// The turn's open ask, or else its last.
    pub fn ask(&self, cx: &mut TestAppContext) -> Result<Ask, String> {
        let turn = self.turn(cx)?;
        let ask = turn.open_ask().or(turn.asks.last());
        ask.cloned().ok_or_else(|| "nothing was asked".into())
    }
}

fn own(text: Option<&str>) -> Option<String> {
    text.map(str::to_owned)
}

pub fn button(name: &str) -> Result<StatusButton, String> {
    Ok(match name {
        "Dismiss" => StatusButton::Dismiss,
        "Retry" => StatusButton::Retry,
        "TryAgain" => StatusButton::TryAgain,
        "Continue" => StatusButton::Continue,
        "Show" => StatusButton::Show,
        "Stop" => StatusButton::Stop,
        "Reload" => StatusButton::Reload,
        other => return Err(format!("the status bar has no {other}")),
    })
}

/// A scripted reply from a story: its words, the calls it makes first, and
/// how it goes.
pub fn reply(words: &Json, calls: &Json, how: &Json) -> Result<ScriptedReply, String> {
    let text = words.as_str().unwrap_or("Done.");
    let mut reply = match how.get("refuses") {
        Some(_) => ScriptedReply::refusal(text),
        None => ScriptedReply::text(text),
    };
    if let Some(reasoning) = how.get("thinks").and_then(Json::as_str) {
        reply = reply.with_reasoning(reasoning);
    }
    if let Some(words) = how.get("cut").and_then(Json::as_u64) {
        reply = reply.cut_after(words as usize);
    }
    if let Some(words) = how.get("fails").and_then(Json::as_u64) {
        reply = reply.fail_after(words as usize, "The model stopped.");
    }
    if let Some(words) = how.get("retries").and_then(Json::as_u64) {
        reply = reply.retry_after(words as usize, "The model is busy.");
    }
    for call in calls.as_array().into_iter().flatten() {
        reply = reply.with_tool(tool(call)?);
    }
    Ok(reply)
}

/// `[kind, name, input, how]`: a `show`, an `ask`, a `run`, or
/// `["question", prompt, [[id, label], ..], how]`.
fn tool(call: &Json) -> Result<ScriptedTool, String> {
    let name = call[1].as_str().ok_or("a call has a name")?;
    let how = &call[3];
    let mut tool = match call[0].as_str() {
        Some("show") => ScriptedTool::display(name, value(&call[2])),
        Some("ask") => ScriptedTool::ask_tool(name, value(&call[2])),
        Some("run") => ScriptedTool::new(name, value(&call[2]), "Done."),
        Some("question") => {
            let choices: Vec<_> = call[2]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| (c[0].as_str().unwrap_or(""), c[1].as_str().unwrap_or("")))
                .collect();
            let mut tool = ScriptedTool::question(name, &choices);
            if let Some(question) = &mut tool.question {
                question.multiple = how.get("multiple") == Some(&Json::Bool(true));
                question.free_text = how.get("free_text") != Some(&Json::Bool(false));
            }
            tool
        }
        _ => return Err(format!("no such call: {call}")),
    };
    if let Some(summary) = how.get("asks").and_then(Json::as_str) {
        tool = tool.asking(summary);
    }
    if let Some(kit) = how.get("kit") {
        tool = tool.kit(ScriptedKit {
            scope: kit["scope"].as_str().unwrap_or("Notes").into(),
            preview: match kit.get("preview") {
                Some(items) => serde_json::from_value(full(items))
                    .map_err(|e| format!("invalid kit preview: {e}"))?,
                None => Vec::new(),
            },
            reversible: kit["reversible"] != Json::Bool(false),
            remember: match kit["remember"].as_str() {
                Some("session") => Some(Remember::Session),
                Some("always") => Some(Remember::Always),
                _ => None,
            },
        });
    }
    if let Some(confirm) = how.get("confirm") {
        let confirm: Confirm =
            serde_json::from_value(confirm.clone()).map_err(|e| e.to_string())?;
        tool = tool.confirming(confirm);
    }
    if let Some(others) = how.get("batch").and_then(Json::as_array) {
        let others = others.iter().map(self::tool).collect::<Result<_, _>>()?;
        tool = tool.batched(others);
    }
    if let Some(output) = how.get("output") {
        tool.output = full(output).as_str().unwrap_or_default().into();
    }
    if how.get("fails").is_some() {
        tool = tool.failing();
    }
    if let Some(outcome) = how.get("display") {
        tool.display = serde_json::from_value::<DisplayOutcome>(outcome.clone()).ok();
    }
    if let Some(size) = how.get("stream").and_then(Json::as_u64) {
        tool = tool.streamed(size as usize);
    }
    if let Some(pieces) = how.get("pieces").and_then(Json::as_array) {
        let pieces: Vec<_> = pieces.iter().filter_map(Json::as_str).collect();
        tool = tool.streamed_as(&pieces);
    }
    Ok(tool)
}

#[test]
fn a_preview_expands_short_forms_and_rejects_bad_pairs() {
    let call = |kit: Json| tool(&serde_json::json!(["run", "write_file", {}, {"kit": kit}]));
    let kit = serde_json::json!({"preview": [["Text", {"$x": [3000, "word\n"]}]]});
    let preview = call(kit).unwrap().kit.unwrap().preview;
    assert_eq!(preview, vec![("Text".to_owned(), "word\n".repeat(3000))]);
    assert!(
        call(serde_json::json!({}))
            .unwrap()
            .kit
            .unwrap()
            .preview
            .is_empty()
    );
    assert!(call(serde_json::json!({"preview": [["Text", 7]]})).is_err());
}
