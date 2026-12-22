// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The question the model asked the person: one card above the composer,
//! and the person's reply through the host. Nothing is sent without their
//! input; anything unclear is no answer.

use super::ConversationView;
use conversation_model::schema::{QuestionId, Value};
use conversation_model::{Ask, Reply};
use std::rc::Rc;
use ui::extra::question_card::{
    Question, QuestionAnswer, QuestionCard, QuestionCardEvent, QuestionOption,
};
use ui::prelude::*;
use ui::{AnyElement, Entity, Subscription, Window};

/// The card showing an open ask.
pub(super) struct AskCard {
    pub(super) id: QuestionId,
    pub(super) card: Card,
    _events: Option<Subscription>,
}

/// What shows an open ask.
pub(super) enum Card {
    /// A question, or an ask tool no binding can draw: the question card.
    Question(Entity<QuestionCard>),
    /// The card an ask binding made.
    Bound(crate::AskCard),
}

/// The person's reply for what the card reports; `None` when it is not a
/// clear answer, which is never sent.
pub(crate) fn reply_for(ask: &Ask, answer: &QuestionAnswer) -> Option<Reply> {
    if ask.tool.is_some() {
        // An ask tool this build cannot draw: the person's words, as text.
        return match answer {
            QuestionAnswer::Text(text) if !text.trim().is_empty() => Some(Reply::Given(
                Value::object([("text", Value::String(text.trim().to_owned()))]),
            )),
            _ => None,
        };
    }
    match answer {
        QuestionAnswer::Option(id) => ask
            .choices
            .iter()
            .any(|choice| choice.id == id.as_ref())
            .then(|| Reply::Answered {
                selected: vec![id.to_string()],
                text: None,
            }),
        QuestionAnswer::Text(text) if !text.trim().is_empty() => Some(Reply::Answered {
            selected: Vec::new(),
            text: Some(text.trim().to_owned()),
        }),
        // An ask never decides an approval, and empty words are no answer.
        _ => None,
    }
}

/// The asks the kit draws: the question card for `ask_user`, and its own
/// card for each of the app's ask tools in `ASK_TOOLS_DRAWN`.
pub const ASKS_DRAWN: &[&str] = &[
    "ask_user",
    "ask_form",
    "ask_decisions",
    "ask_time_slot",
    "ask_period",
    "ask_amount",
    "ask_review",
];

impl ConversationView {
    /// The question the last turn waits on, if any.
    pub fn open_ask(&self) -> Option<Ask> {
        let thread = self.thread.borrow();
        thread
            .turns()
            .last()
            .and_then(|turn| turn.open_ask())
            .cloned()
    }

    /// Reply to the open question, as the person chose. A reply to a
    /// question that is not open, or one already on its way, does nothing.
    pub fn answer(&mut self, reply: Reply, cx: &mut Context<Self>) {
        let (Some(session), Some(ask)) = (
            self.session().filter(|_| self.may_answer()),
            self.open_ask(),
        ) else {
            return;
        };
        if self.answering.contains(&ask.id) {
            return;
        }
        // An ask tool's answer is its call's result; a question's goes
        // through `questions.answer`.
        let request = match (&ask.tool, &ask.call, reply.envelope()) {
            (Some(_), Some(call), Some(answer)) => self.host.answer_call(&session, call, answer),
            (Some(_), _, _) => return,
            (None, _, _) => self.host.answer(&session, &ask.id, reply),
        };
        self.answering.push(ask.id.clone());
        self.rows_changed(cx);
        let id = ask.id.clone();
        let loads = self.loads;
        self.spawn_request(cx, async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |this, cx| {
                this.answering.retain(|a| a != &id);
                // The card comes back to be answered again, unless another
                // load put up other turns since.
                if let Err(error) = result
                    && this.loads == loads
                {
                    this.ask_card = None;
                    this.refused(error, cx);
                }
                this.flush_queued(cx);
                this.rows_changed(cx);
            });
        });
    }

    /// A message sent while a question is open: the question goes back as
    /// moved on, and the message is sent once the turn has ended.
    pub(super) fn move_on(&mut self, text: String, cx: &mut Context<Self>) {
        self.queued = Some(text);
        self.answer(Reply::MovedOn, cx);
    }

    /// Send a message held for the end of the turn, once it can go.
    pub(super) fn flush_queued(&mut self, cx: &mut Context<Self>) {
        if self.input_state().can_send()
            && let Some(text) = self.queued.take()
        {
            self.send(text, cx);
        }
    }

    /// The card for the open ask: made when it opens, gone when it is
    /// answered. Its binding's card where one can read the ask and its
    /// place is the dock; else the question card, which takes the person's
    /// words.
    pub(super) fn ask_card(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let ask = self
            .open_ask()
            .filter(|ask| self.may_answer() && !self.answering.contains(&ask.id));
        let Some(ask) = ask else {
            self.ask_card = None;
            return None;
        };
        if self.ask_card.as_ref().is_none_or(|card| card.id != ask.id) {
            self.ask_card = Some(match self.bound(&ask) {
                Some(binding) => {
                    let view = cx.weak_entity();
                    let context = crate::AskContext {
                        on_answer: Rc::new(move |reply, _: &mut Window, cx: &mut ui::App| {
                            let _ = view.update(cx, |view, cx| view.answer(reply, cx));
                        }),
                        copy: self.copy.clone(),
                    };
                    AskCard {
                        id: ask.id.clone(),
                        card: Card::Bound(binding.open(&ask, &context, window, cx)),
                        _events: None,
                    }
                }
                None => self.question_card(&ask, window, cx),
            });
        }
        Some(match &self.ask_card.as_ref()?.card {
            Card::Question(card) => card.clone().into_any_element(),
            Card::Bound(card) => card.draw(window, cx),
        })
    }

    /// The binding that draws an ask in the dock, if one can. A binding
    /// whose card would go where this view draws none leaves the ask to
    /// the question card: it is never left undrawn.
    fn bound(&self, ask: &Ask) -> Option<Rc<dyn crate::AskBinding>> {
        let binding = self.asks.binding(ask)?;
        let at = conversation_model::resolve(&binding.placement(), self.zones)?;
        (at.zone == conversation_model::Zone::Dock).then_some(binding)
    }

    fn question_card(&mut self, ask: &Ask, window: &mut Window, cx: &mut Context<Self>) -> AskCard {
        let mut question = Question::new(ask.id.as_str().to_owned(), ask.prompt.clone());
        for choice in &ask.choices {
            question =
                question.option(QuestionOption::new(choice.id.clone(), choice.label.clone()));
        }
        let card = cx.new(|cx| QuestionCard::new(window, cx).questions([question]));
        let events = cx.subscribe_in(&card, window, move |this, _, event, _, cx| {
            if let QuestionCardEvent::Answered { answer, .. } = event {
                match this.open_ask().and_then(|ask| reply_for(&ask, answer)) {
                    Some(reply) => this.answer(reply, cx),
                    // Not a clear answer: nothing is sent, and the card
                    // asks again.
                    None => {
                        this.ask_card = None;
                        cx.notify();
                    }
                }
            }
            // "Not now" folds the card and sends nothing.
        });
        AskCard {
            id: ask.id.clone(),
            card: Card::Question(card),
            _events: Some(events),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::reply_for;
    use conversation_model::schema::QuestionId;
    use conversation_model::{Ask, AskChoice, AskState, Reply};
    use ui::extra::question_card::QuestionAnswer;

    fn ask() -> Ask {
        Ask {
            id: QuestionId::new("q1"),
            call: None,
            tool: None,
            input: conversation_model::schema::Value::Null,
            prompt: "Which room?".into(),
            choices: vec![AskChoice {
                id: "a".into(),
                label: "The small one".into(),
            }],
            multiple: false,
            free_text: true,
            state: AskState::Open,
            no_answer: None,
        }
    }

    #[test]
    fn only_a_clear_answer_is_sent() {
        let ask = ask();
        assert_eq!(
            reply_for(&ask, &QuestionAnswer::Option("a".into())),
            Some(Reply::Answered {
                selected: vec!["a".into()],
                text: None
            })
        );
        assert_eq!(
            reply_for(&ask, &QuestionAnswer::Text("  the big one ".into())),
            Some(Reply::Answered {
                selected: Vec::new(),
                text: Some("the big one".into())
            })
        );
        // A choice it never offered, empty words, and an approval are not
        // answers.
        assert_eq!(reply_for(&ask, &QuestionAnswer::Option("z".into())), None);
        assert_eq!(reply_for(&ask, &QuestionAnswer::Text("   ".into())), None);
        assert_eq!(reply_for(&ask, &QuestionAnswer::Approve), None);
        assert_eq!(reply_for(&ask, &QuestionAnswer::Decline), None);
    }
}
