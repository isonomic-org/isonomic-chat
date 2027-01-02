// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The question the model asked the person: one card above the composer,
//! and the person's reply through the host. Nothing is sent without their
//! input; anything unclear is no answer.

use super::ConversationView;
use conversation_model::schema::{ErrorInfo, QuestionId, SessionId, ask::validate_answer};
use conversation_model::{Ask, Reply};
use std::rc::Rc;
use ui::component::alert::Alert;
use ui::component::v_flex;
use ui::extra::question_card::{QuestionCard, QuestionCardEvent};
use ui::prelude::*;
use ui::{AnyElement, Entity, SharedString, Subscription, TestSupportExt as _, Window, div};

/// Element id of the line above an ask's card that says why its last answer
/// did not go.
pub const ASK_REFUSED_ID: &str = "ask-refused";

/// One card in one load of a session. Replacing even a card for the
/// same question invalidates callbacks that belonged to its predecessor.
struct AskTarget {
    session: SessionId,
    load: u64,
    id: QuestionId,
}

impl AskTarget {
    fn matches(&self, view: &ConversationView, ask: &Ask) -> bool {
        self.load == view.loads
            && view.session().as_ref() == Some(&self.session)
            && self.id == ask.id
    }
}

/// The card showing an open ask.
pub(super) struct AskCard {
    target: Rc<AskTarget>,
    pub(super) card: Card,
    /// The words last entered in a question card's field, which it lets go
    /// of as it reports them.
    words: Option<SharedString>,
    _events: Option<Subscription>,
}

/// What shows an open ask.
pub(super) enum Card {
    /// A question, or an ask tool no binding can draw: the question card.
    Question(Entity<QuestionCard>),
    /// The card an ask binding made.
    Bound(crate::AskCard),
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
            (Some(tool), Some(call), Some(answer)) => {
                // The engine records the result as sent. Check it before
                // requesting an action token or forwarding any values.
                if validate_answer(tool, &answer).is_ok() {
                    self.host.answer_call(&session, call, answer)
                } else {
                    let error = ErrorInfo::new(
                        "ask.unreadable",
                        "The answer could not be read; ask in words.",
                    );
                    self.host.tool_result(&session, call, Err(error))
                }
            }
            (Some(_), _, _) => return,
            (None, _, _) => self.host.answer(&session, &ask.id, reply),
        };
        let request = self.desk.first(&session, request);
        self.answer_refused = None;
        self.answering.push(ask.id.clone());
        self.rows_changed(cx);
        let id = ask.id.clone();
        let loads = self.loads;
        self.spawn_request(cx, async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |this, cx| {
                this.answering.retain(|a| a != &id);
                // The card comes back to be answered again, with what the
                // person put in it and why it did not go, unless another
                // load put up other turns since.
                if let Err(error) = result
                    && this.loads == loads
                {
                    this.reopen_ask_card(cx);
                    let reason =
                        crate::inference::fill(&this.copy.answer_refused, "reason", &error.message);
                    this.answer_refused = Some((id, reason));
                    // A message held to follow, whichever reply was refused,
                    // is not sent later, unasked: back to the composer.
                    if !this.input_state().can_send()
                        && let Some(text) = this.queued.take()
                    {
                        this.return_unsent(text, cx);
                        if !this.read_only {
                            this.notice = Some(this.copy.not_waiting.clone());
                        }
                    }
                    this.refused(error, cx);
                }
                this.flush_queued(cx);
                this.rows_changed(cx);
            });
        });
    }

    /// A message sent while a question is open: the question goes back as
    /// moved on, and the message is sent once the turn has ended. Another
    /// one sent before that goes with it.
    pub(super) fn move_on(&mut self, prompt: conversation_model::Prompt, cx: &mut Context<Self>) {
        self.queued = Some(match self.queued.take() {
            Some(earlier) => {
                let mut both = earlier.and(prompt);
                if let Some(files) = &self.files {
                    // Each was cut to fill the room there is by itself.
                    files.read(cx).fit_again(&mut both.files);
                }
                both
            }
            None => prompt,
        });
        self.answer(Reply::MovedOn, cx);
    }

    /// Send a message held for the end of the turn, once it can go.
    pub(super) fn flush_queued(&mut self, cx: &mut Context<Self>) {
        if self.input_state().can_send()
            && let Some(prompt) = self.queued.take()
        {
            self.send_again(prompt, cx);
        }
    }

    /// Check both the mounted card and the live thread. A new question
    /// can arrive before the old card has been redrawn.
    fn current_card(&self, target: &Rc<AskTarget>) -> Option<Ask> {
        let card = self.ask_card.as_ref()?;
        if !Rc::ptr_eq(&card.target, target) || !self.may_answer() {
            return None;
        }
        self.open_ask().filter(|ask| target.matches(self, ask))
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
        let Some(ask) = self.open_ask().filter(|_| self.may_answer()) else {
            self.ask_card = None;
            self.answer_refused = None;
            return None;
        };
        // Out of sight while the answer is on its way, and kept in case it
        // is refused.
        if self.answering.contains(&ask.id) {
            return None;
        }
        if self
            .ask_card
            .as_ref()
            .is_none_or(|card| !card.target.matches(self, &ask))
        {
            let target = Rc::new(AskTarget {
                session: self.session()?,
                load: self.loads,
                id: ask.id.clone(),
            });
            self.ask_card = Some(match self.bound(&ask) {
                Some(binding) => {
                    let view = cx.weak_entity();
                    let mounted = target.clone();
                    let context = crate::AskContext {
                        on_answer: Rc::new(move |reply, _: &mut Window, cx: &mut ui::App| {
                            let _ = view.update(cx, |view, cx| {
                                if view.current_card(&mounted).is_some() {
                                    view.answer(reply, cx);
                                }
                            });
                        }),
                        copy: self.copy.clone(),
                    };
                    AskCard {
                        target,
                        card: Card::Bound(binding.open(&ask, &context, window, cx)),
                        words: None,
                        _events: None,
                    }
                }
                None => self.question_card(&ask, target, window, cx),
            });
        }
        let card = match &self.ask_card.as_ref()?.card {
            Card::Question(card) => card.clone().into_any_element(),
            Card::Bound(card) => card.draw(window, cx),
        };
        let refused = self.answer_refused.as_ref().filter(|(id, _)| *id == ask.id);
        Some(match refused {
            Some((_, reason)) => v_flex()
                .w_full()
                .gap_2()
                .child(
                    div()
                        .id(ASK_REFUSED_ID)
                        .child(Alert::error("reason", reason.clone()))
                        .test_support(),
                )
                .child(card)
                .into_any_element(),
            None => card,
        })
    }

    /// Why the last answer to the open ask did not go, if it was refused.
    pub fn answer_refused(&self) -> Option<&SharedString> {
        self.answer_refused.as_ref().map(|(_, reason)| reason)
    }

    /// Let the open ask's card take an answer again, with what the person
    /// put in it. One that cannot is made anew.
    fn reopen_ask_card(&mut self, cx: &mut Context<Self>) {
        let Some(shown) = self.ask_card.take() else {
            return;
        };
        let Some(ask) = self
            .open_ask()
            .filter(|ask| shown.target.matches(self, ask))
        else {
            return;
        };
        let stays = match &shown.card {
            Card::Bound(card) => card.reopen(cx),
            Card::Question(card) => {
                let question = super::plain::question(&ask, shown.words.as_ref(), &self.copy);
                card.update(cx, |card, cx| card.update(question, cx));
                true
            }
        };
        self.ask_card = stays.then_some(shown);
        cx.notify();
    }

    /// The binding that draws an ask in the dock, if one can. A binding
    /// whose card would go where this view draws none leaves the ask to
    /// the question card: it is never left undrawn.
    fn bound(&self, ask: &Ask) -> Option<Rc<dyn crate::AskBinding>> {
        let binding = self.asks.binding(ask)?;
        let at = conversation_model::resolve(&binding.placement(), self.zones)?;
        (at.zone == conversation_model::Zone::Dock).then_some(binding)
    }

    /// After the zones change: the open card stays, with what the person
    /// has put in it, unless the ask is now drawn by the other kind.
    pub(super) fn keep_ask_card(&mut self) {
        let bound = self.open_ask().map(|ask| self.bound(&ask).is_some());
        self.ask_card = self
            .ask_card
            .take()
            .filter(|card| bound == Some(matches!(card.card, Card::Bound(_))));
    }

    fn question_card(
        &mut self,
        ask: &Ask,
        target: Rc<AskTarget>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AskCard {
        let question = super::plain::question(ask, None, &self.copy);
        let card = cx.new(|cx| QuestionCard::new(window, cx).questions([question]));
        let mounted = target.clone();
        let events = cx.subscribe_in(&card, window, move |this, _, event, _, cx| {
            if let QuestionCardEvent::Answered { answer, .. } = event {
                let Some(ask) = this.current_card(&mounted) else {
                    return;
                };
                let kept = this.ask_card.as_mut().map(|card| &mut card.words);
                let answer = super::plain::said(&ask, answer, kept);
                match super::plain::reply_for(&ask, &answer) {
                    Some(reply) => this.answer(reply, cx),
                    // Not a clear answer: nothing is sent, and the card
                    // asks again.
                    None => this.reopen_ask_card(cx),
                }
            }
            // "Not now" folds the card and sends nothing.
        });
        AskCard {
            target,
            card: Card::Question(card),
            words: None,
            _events: Some(events),
        }
    }
}
