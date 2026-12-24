// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The person's answers in Chat's own window, by real clicks and key
//! presses, with a token gate that opens and closes as the Isonomic
//! window's does: only while the window hands Chat the input, to the first
//! who asks, and shut before anything the input set off runs. The engine
//! takes no answer without the token.

extern crate ui as gpui;

mod support;

use conversation_model::{Reply, TurnState};
use conversation_ui::{ASK_REFUSED_ID, ConversationEvent, ConversationView};
use isonomic_app::testing::{TestHost, wait_until};
use isonomic_app::{App as _, ShellUserActions};
use isonomic_chat::Chat;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use ui::component::Root;
use ui::prelude::*;
use ui::test::{ClickOptions, TestQueryExt as _, TestWindowExt as _};
use ui::{AnyView, AnyWindowHandle, ElementId, Entity, TestAppContext, Window, div, point, px};

/// Open while an input is being handed to the app, for one ask.
type Gate = Arc<AtomicBool>;

/// The tab the window hosts Chat in: it opens the gate from its capture
/// listeners, and shuts it once the input was handed on.
struct Tab {
    app: AnyView,
    gate: Gate,
}

impl Render for Tab {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let arm = || {
            let gate = self.gate.clone();
            move |cx: &mut ui::App| {
                gate.store(true, Ordering::SeqCst);
                let gate = gate.clone();
                cx.defer(move |_| gate.store(false, Ordering::SeqCst));
            }
        };
        let (down, up, key, key_up) = (arm(), arm(), arm(), arm());
        div()
            .size_full()
            .capture_any_mouse_down(move |_, _, cx| down(cx))
            .capture_any_mouse_up(move |_, _, cx| up(cx))
            .capture_key_down(move |_, _, cx| key(cx))
            .capture_key_up(move |_, _, cx| key_up(cx))
            .child(self.app.clone())
    }
}

/// Chat with a conversation that waits on the person.
struct Asked {
    host: TestHost,
    window: AnyWindowHandle,
    view: Entity<ConversationView>,
    refused: Rc<RefCell<Vec<String>>>,
    /// Set while another app is in front: the window gives no token.
    away: Gate,
}

impl Asked {
    /// A new chat whose model calls `tool` with `input`, then says `after`.
    fn new(cx: &mut TestAppContext, (tool, input): (&str, &str), after: &str) -> Self {
        cx.update(ui::init);
        let host = TestHost::new();
        host.engine().agents().with(|memory| {
            memory.model.calls(&[(tool, input)]);
            memory.model.text(after);
            memory.model.text("A title");
        });
        support::name_engine_models(&host);
        let gate = Gate::default();
        let taken = gate.clone();
        let shell = host.engine().client_on(host.runtime()).agents();
        let away = Gate::default();
        let behind = away.clone();
        let source = ShellUserActions::new(shell, move |_| {
            taken.swap(false, Ordering::SeqCst) && !behind.load(Ordering::SeqCst)
        });
        let (app, _) = host.context::<Chat>();
        let app = app.with_user_actions(Arc::new(source));
        let mut chat = None;
        let window = cx.add_window(|window, cx| {
            let view = Chat::build(app, window, cx);
            chat = view.clone().downcast::<Chat>().ok();
            let tab = cx.new(|_| Tab { app: view, gate });
            Root::new(tab, window, cx)
        });
        let window = window.into();
        let shell = chat
            .expect("Chat's view")
            .read_with(cx, |chat, _| chat.shell().clone());
        wait_until(cx, &shell, |shell| {
            shell.is_loaded() && shell.catalog().is_some()
        });
        cx.update_window(window, |_, window, cx| {
            shell.update(cx, |shell, cx| shell.set_draft("Plan a trip", window, cx));
            window.render_frame(cx);
            window.press("enter", cx);
        })
        .unwrap();
        let view = shell.read_with(cx, |shell, _| {
            let id = shell.sessions()[0].id.clone();
            shell.thread(&id).cloned().expect("a conversation")
        });
        wait_until(cx, &view, |view| {
            view.open_ask().is_some() || view.thread().turns()[0].pending_approval().is_some()
        });
        let refused = Rc::<RefCell<Vec<String>>>::default();
        let told = refused.clone();
        cx.update(|cx| {
            cx.subscribe(&view, move |_, event, _| {
                if let ConversationEvent::HostError(message) = event {
                    told.borrow_mut().push(message.to_string());
                }
            })
            .detach();
        });
        Self {
            host,
            window,
            view,
            refused,
            away,
        }
    }

    /// Wait for an answer to be refused; the card is back, and says why.
    fn turned_down(&self, cx: &mut TestAppContext) {
        wait_until(cx, &self.view, |view| view.pending_requests() == 0);
        self.act(cx, |_, _| {});
        self.act(cx, |window, _| {
            assert!(window.try_find(ASK_REFUSED_ID).is_some(), "the reason");
        });
        self.view.read_with(cx, |view, _| {
            assert!(view.open_ask().is_some());
            assert_eq!(
                view.answer_refused().map(|reason| reason.as_ref()),
                Some("Your answer wasn't sent. Try again from this window.")
            );
        });
        self.away.store(false, Ordering::SeqCst);
        self.refused.borrow_mut().clear();
    }

    /// One frame drawn, then `act` in the window, as the person.
    fn act(&self, cx: &mut TestAppContext, act: impl FnOnce(&mut Window, &mut ui::App)) {
        cx.run_until_parked();
        cx.update_window(self.window, |_, window, cx| {
            window.render_frame(cx);
            act(window, cx);
        })
        .unwrap();
    }

    fn click(&self, cx: &mut TestAppContext, id: impl Into<ElementId>) {
        let id = id.into();
        self.act(cx, |window, cx| window.click(id, cx));
    }

    /// Put the keyboard in the field that shows `placeholder`, and type.
    fn write(&self, cx: &mut TestAppContext, placeholder: &str, text: &str) {
        self.act(cx, |window, cx| {
            let field = window
                .elements()
                .into_iter()
                .find(|e| e.placeholder() == Some(placeholder))
                .and_then(|e| {
                    let named = |id: &&ElementId| matches!(id, ElementId::NamedInteger(name, _) if name == "input");
                    e.path().iter().rev().find(named).cloned()
                });
            window.click(field.expect("the field"), cx);
            window.render_frame(cx);
            window.input(text, cx);
        });
    }

    fn done(&self, cx: &mut TestAppContext, turn: usize, reply: &str) {
        wait_until(cx, &self.view, |view| {
            let thread = view.thread();
            (thread.turns().get(turn)).is_some_and(|turn| turn.state == TurnState::Done)
        });
        self.view.read_with(cx, |view, _| {
            assert!(view.open_ask().is_none());
            assert_eq!(view.thread().turns()[turn].reply(), reply);
        });
        assert_eq!(*self.refused.borrow(), Vec::<String>::new());
    }
}

const CHOICES: (&str, &str) = (
    "ask_user",
    r#"{"prompt":"Which city?","options":[{"id":"lis","label":"Lisbon"},{"id":"por","label":"Porto"}]}"#,
);
const WORDS: (&str, &str) = ("ask_user", r#"{"prompt":"Which city?"}"#);
const FORM: (&str, &str) = (
    "ask_form",
    r#"{"title":"Book","fields":[{"name":"name","label":"Name","kind":"text","placeholder":"Your name"}]}"#,
);

/// The first choice's row, inside the question's card.
const FIRST_ROW: (f32, f32) = (80., 78.);

#[ui::test]
fn a_choice_clicked_answers_the_question(cx: &mut TestAppContext) {
    let chat = Asked::new(cx, CHOICES, "Lisbon it is.");
    chat.act(cx, |window, cx| {
        let at = point(px(FIRST_ROW.0), px(FIRST_ROW.1));
        window.click_with_options("ask-card", ClickOptions::new().with_offset(at), cx);
    });
    chat.done(cx, 0, "Lisbon it is.");
    let answered = chat
        .view
        .read_with(cx, |view, _| view.thread().turns()[0].asks[0].clone());
    assert!(
        format!("{:?}", answered.state).contains("lis"),
        "{answered:?}"
    );
}

#[ui::test]
fn words_typed_and_entered_answer_the_question(cx: &mut TestAppContext) {
    let chat = Asked::new(cx, WORDS, "Lisbon it is.");
    chat.write(cx, "Or write your own…", "Lisbon");
    chat.act(cx, |window, cx| window.press("enter", cx));
    chat.done(cx, 0, "Lisbon it is.");
}

#[ui::test]
fn a_form_sent_answers_its_ask(cx: &mut TestAppContext) {
    let chat = Asked::new(cx, FORM, "Booked for Ana.");
    chat.write(cx, "Your name", "Ana");
    chat.click(cx, "submit");
    chat.done(cx, 0, "Booked for Ana.");
}

#[ui::test]
fn a_form_skipped_goes_on_without_one(cx: &mut TestAppContext) {
    let chat = Asked::new(cx, FORM, "Not booked.");
    chat.click(cx, "skip");
    chat.done(cx, 0, "Not booked.");
}

/// Words whose answer is refused, as when another app is in front, are
/// still on the card, with the reason, and go when they are sent again.
#[ui::test]
fn words_refused_are_still_there_and_go_the_next_time(cx: &mut TestAppContext) {
    let chat = Asked::new(cx, WORDS, "Lisbon it is.");
    chat.away.store(true, Ordering::SeqCst);
    chat.write(cx, "Or write your own…", "Lisbon");
    chat.act(cx, |window, cx| window.press("enter", cx));
    chat.turned_down(cx);
    chat.act(cx, |window, cx| {
        let at = point(px(FIRST_ROW.0), px(FIRST_ROW.1));
        // The card starts below the line with the reason.
        let line = window.find(ASK_REFUSED_ID).bounds().size.height + px(8.);
        let at = point(at.x, at.y + line);
        window.click_with_options("ask-card", ClickOptions::new().with_offset(at), cx);
    });
    chat.done(cx, 0, "Lisbon it is.");
    let answered = chat
        .view
        .read_with(cx, |view, _| view.thread().turns()[0].asks[0].clone());
    assert_eq!(answered.answer_text().as_deref(), Some("Lisbon"));
}

/// The same for a form: its fields keep what was typed.
#[ui::test]
fn a_form_refused_keeps_its_fields(cx: &mut TestAppContext) {
    let chat = Asked::new(cx, FORM, "Booked for Ana.");
    chat.away.store(true, Ordering::SeqCst);
    chat.write(cx, "Your name", "Ana");
    chat.click(cx, "submit");
    chat.turned_down(cx);
    chat.click(cx, "submit");
    chat.done(cx, 0, "Booked for Ana.");
    let answered = chat
        .view
        .read_with(cx, |view, _| view.thread().turns()[0].asks[0].clone());
    assert!(
        format!("{:?}", answered.state).contains("Ana"),
        "{answered:?}"
    );
}

/// A message typed while a question is open: the question goes back as
/// moved on from, then the message is sent.
#[ui::test]
fn a_message_entered_instead_moves_on_from_the_question(cx: &mut TestAppContext) {
    let chat = Asked::new(cx, WORDS, "Never mind, then.");
    chat.host.engine().agents().reply("Porto is lovely.");
    chat.act(cx, |window, cx| {
        let view = chat.view.clone();
        view.update(cx, |view, cx| view.focus_composer(window, cx));
        window.render_frame(cx);
        window.input("Tell me about Porto", cx);
        window.press("enter", cx);
    });
    chat.done(cx, 1, "Porto is lovely.");
    chat.view.read_with(cx, |view, _| {
        assert_eq!(view.thread().turns()[1].prompt, "Tell me about Porto");
    });
}

/// Not the person's input, so no token: nothing is sent, the question
/// stays, and words meant to follow it go back to the composer, never out
/// later by themselves.
#[ui::test]
fn without_the_persons_input_nothing_is_sent(cx: &mut TestAppContext) {
    let chat = Asked::new(cx, WORDS, "Unused.");
    chat.view
        .update(cx, |view, cx| view.send("Tell me about Porto".into(), cx));
    wait_until(cx, &chat.view, |view| view.pending_requests() == 0);
    chat.act(cx, |_, _| {});
    assert_eq!(*chat.refused.borrow(), ["Try again from this window."]);
    chat.view.read_with(cx, |view, cx| {
        assert!(view.open_ask().is_some());
        assert_eq!(view.composer_text(cx), "Tell me about Porto");
        let words = &conversation_ui::ConversationCopy::default().not_waiting;
        assert_eq!(view.notice(), Some(words));
        assert_eq!(view.thread().turns().len(), 1);
    });
}

/// The same for a message sent while an answer that is then refused is on
/// its way.
#[ui::test]
fn a_message_behind_a_refused_answer_goes_back_to_the_composer(cx: &mut TestAppContext) {
    let chat = Asked::new(cx, WORDS, "Unused.");
    chat.view.update(cx, |view, cx| {
        view.answer(Reply::Skipped, cx);
        view.send("Tell me about Porto".into(), cx);
    });
    wait_until(cx, &chat.view, |view| view.pending_requests() == 0);
    chat.act(cx, |_, _| {});
    chat.view.read_with(cx, |view, cx| {
        assert!(view.open_ask().is_some());
        assert_eq!(view.composer_text(cx), "Tell me about Porto");
        let words = &conversation_ui::ConversationCopy::default().not_waiting;
        assert_eq!(view.notice(), Some(words));
    });
}
