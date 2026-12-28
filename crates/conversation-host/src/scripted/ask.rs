// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A scripted reply that asks the person something, as the engine's
//! `ask_user` does: `tool.call`, then `question`, waiting for
//! [`answer`](crate::ConversationHost::answer) or stop, then `answer` and the
//! call's result.

use super::tools::{ScriptedTool, Waiting, result};
use super::{Inner, ScriptedReply};
use crate::{ClientOutcome, HostError};
use conversation_model::Reply;
use conversation_model::schema::{
    Answer, Block, CallId, Choice, Decider, DeciderScope, Event, Question, QuestionId, SessionId,
    ToolOutcome, Value,
};

/// A question a scripted reply puts to the person.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScriptedQuestion {
    /// What is asked.
    pub prompt: String,
    /// The choices, as (id, label).
    pub choices: Vec<(String, String)>,
    /// More than one choice may be picked.
    pub multiple: bool,
    /// An answer in the person's own words is welcome.
    pub free_text: bool,
}

impl ScriptedTool {
    /// A call to one of the app's ask tools (`ask_form`, ...) with this
    /// input, which waits for [`answer_call`](crate::ConversationHost::answer_call).
    pub fn ask_tool(tool: impl Into<String>, input: Value) -> Self {
        Self {
            tool: tool.into(),
            input,
            client: true,
            ..Self::default()
        }
    }

    /// A call to `ask_user` that puts `prompt` to the person, with these
    /// choices as (id, label), and returns their answer.
    pub fn question(prompt: impl Into<String>, choices: &[(&str, &str)]) -> Self {
        let prompt = prompt.into();
        Self {
            tool: "ask_user".into(),
            input: Value::object([("prompt", Value::String(prompt.clone()))]),
            question: Some(ScriptedQuestion {
                prompt,
                choices: choices
                    .iter()
                    .map(|(id, label)| ((*id).to_owned(), (*label).to_owned()))
                    .collect(),
                multiple: false,
                free_text: true,
            }),
            ..Self::default()
        }
    }
}

impl Inner {
    /// Wait for the app to return an ask tool's answer.
    pub(super) fn wait_for_app(&mut self, id: &SessionId, call: CallId, tool: ScriptedTool) {
        if let Some(open) = self.sessions.get_mut(id).and_then(|s| s.open.as_mut()) {
            open.waiting = Some(Waiting {
                approval: None,
                question: None,
                call,
                tool,
            });
        }
    }

    /// The app returned the person's answer to an ask tool's call.
    pub(super) fn answer_call(
        &mut self,
        id: &SessionId,
        call: &CallId,
        answer: Value,
    ) -> Result<(), HostError> {
        if let Some(error) = self.refuse_answer.take() {
            return Err(error);
        }
        let content = vec![Block::Json {
            value: answer.clone(),
        }];
        self.tool_result(id, call, Ok(content))?;
        let key = QuestionId::new(call.as_str());
        self.answers.push((id.clone(), key, Reply::Given(answer)));
        Ok(())
    }

    /// The app answered a call of one of its own tools.
    pub(super) fn tool_result(
        &mut self,
        id: &SessionId,
        call: &CallId,
        outcome: ClientOutcome,
    ) -> Result<(), HostError> {
        let open = self.session(id)?.open.as_mut();
        let Some(open) = open.filter(|o| {
            o.waiting
                .as_ref()
                .is_some_and(|w| &w.call == call && w.tool.client)
        }) else {
            return Err(HostError::new("not_found", "No such call waits."));
        };
        let Some(waiting) = open.waiting.take() else {
            return Ok(());
        };
        let (turn, step) = (open.turn.clone(), open.step.clone());
        let mut result = result(&waiting.call, &waiting.tool, None);
        if let Event::ToolResult(result) = &mut result {
            match outcome {
                Ok(content) => result.content = content,
                Err(error) => {
                    result.outcome = ToolOutcome::Error;
                    result.content = vec![Block::text(error.message.clone())];
                    result.error = Some(error);
                }
            }
        }
        self.emit(id, Some(&turn), Some(&step), result);
        Ok(())
    }

    /// Put a call's question to the person, and wait.
    pub(super) fn ask(&mut self, id: &SessionId, call: CallId, tool: ScriptedTool) {
        let Some(asked) = tool.question.clone() else {
            return;
        };
        let Some(open) = self.sessions.get(id).and_then(|s| s.open.as_ref()) else {
            return;
        };
        let (turn, step) = (open.turn.clone(), open.step.clone());
        self.next_call += 1;
        let question = QuestionId::new(format!("qst_{:04}", self.next_call));
        let event = Event::Question(Question {
            question: question.clone(),
            call: Some(call.clone()),
            prompt: asked.prompt,
            options: asked
                .choices
                .into_iter()
                .map(|(id, label)| Choice { id, label })
                .collect(),
            multiple: asked.multiple,
            free_text: asked.free_text,
        });
        self.emit(id, Some(&turn), Some(&step), event);
        if let Some(open) = self.sessions.get_mut(id).and_then(|s| s.open.as_mut()) {
            open.waiting = Some(Waiting {
                approval: None,
                question: Some(question),
                call,
                tool,
            });
        }
    }

    /// The person's reply to an open question: recorded, then the call's
    /// result carries it to the model.
    pub(super) fn answer(
        &mut self,
        id: &SessionId,
        question: &QuestionId,
        reply: Reply,
    ) -> Result<(), HostError> {
        if let Some(error) = self.refuse_answer.take() {
            return Err(error);
        }
        self.answers
            .push((id.clone(), question.clone(), reply.clone()));
        let open = self.session(id)?.open.as_mut();
        let Some(open) = open.filter(|o| {
            o.waiting
                .as_ref()
                .is_some_and(|w| w.question.as_ref() == Some(question))
        }) else {
            return Err(HostError::new("not_found", "No such question waits."));
        };
        let Some(mut waiting) = open.waiting.take() else {
            return Ok(());
        };
        let (turn, step) = (open.turn.clone(), open.step.clone());
        let (selected, text, skipped) = match reply {
            Reply::Answered { selected, text } => (selected, text, false),
            // A question takes no ask tool's values: no answer.
            Reply::Skipped | Reply::MovedOn | Reply::Given(_) => (Vec::new(), None, true),
        };
        waiting.tool.output = if skipped {
            "The person did not answer.".to_owned()
        } else {
            let mut said = selected.clone();
            said.extend(text.clone());
            said.join(", ")
        };
        let answered = Event::Answer(Answer {
            question: question.clone(),
            selected,
            text,
            skipped,
            by: Decider {
                scope: DeciderScope::App,
                app: None,
            },
            reason: None,
        });
        self.emit(id, Some(&turn), Some(&step), answered);
        let result = result(&waiting.call, &waiting.tool, None);
        self.emit(id, Some(&turn), Some(&step), result);
        Ok(())
    }
}

impl super::ScriptedHost {
    /// Play a reply to its end as soon as the person answers its question,
    /// with no one to pump it: for a demo's recorded sessions. Only the
    /// answered session plays on; every other open reply waits for its
    /// own pump.
    pub fn play_through(&self, on: bool) {
        self.inner.borrow_mut().play_through = on;
    }

    /// Answer every prompt with `reply` once the script runs out, instead
    /// of refusing: for a demo the person can keep writing in.
    pub fn standing_reply(&self, reply: ScriptedReply) {
        self.inner.borrow_mut().standing = Some(reply);
    }

    /// Play a reply to its end as soon as it is sent, with no one to pump
    /// it: for a demo the person writes in. Only the sent session plays
    /// on, and only once the host took the prompt.
    pub fn play_sends_through(&self, on: bool) {
        self.inner.borrow_mut().play_sends = on;
    }

    /// The person answered in `session`: with play-through on, its reply
    /// is written to its end, or until it waits for the person again.
    pub(super) fn played_through(&self, session: &SessionId) {
        if self.inner.borrow().play_through {
            self.play_on(session);
        }
    }

    /// The person wrote in `session` and the host took it: with sends
    /// played through, its reply is written to its end, or until it waits
    /// for the person.
    pub(super) fn sent_through(&self, session: &SessionId) {
        if self.inner.borrow().play_sends {
            self.play_on(session);
        }
    }

    fn play_on(&self, session: &SessionId) {
        loop {
            let mut inner = self.inner.borrow_mut();
            if !inner.write_word(session) || inner.waits(session) {
                break;
            }
        }
    }

    /// How long each approval answer asked to be remembered, oldest first.
    pub fn remembered(&self) -> Vec<Option<conversation_model::schema::Remember>> {
        self.inner.borrow().remembered.clone()
    }

    /// Every reply the person sent to a question, oldest first.
    pub fn answers(&self) -> Vec<(SessionId, QuestionId, Reply)> {
        self.inner.borrow().answers.clone()
    }
}
