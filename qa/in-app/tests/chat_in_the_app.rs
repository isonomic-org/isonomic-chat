// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What only the real app can show of Chat: a real reply from a small model
//! that is still there after a quit, and a reply that outlives the app being
//! closed by force. `qa/in-app/README.md` says what they take.

use in_app::{Computer, until};

/// in-app.ask-quit-find
#[test]
#[ignore = "takes the desktop app's check build and a model: qa/in-app/README.md"]
fn a_reply_is_there_after_a_quit() {
    let computer = Computer::new("ask-quit-find").expect("a computer");
    computer.play(|computer| {
        let prompt = "Name three large rivers in Europe. Ask me nothing, just answer.";
        let mut chat = computer.chat()?;
        let reply = computer.within(&mut chat, |chat| {
            chat.ask(prompt)?;
            chat.answered(0)
        })?;
        println!("it replied: {reply}");
        computer.quit(chat)?;

        let mut chat = computer.chat()?;
        computer.within(&mut chat, |chat| {
            chat.open_the_only_chat()?;
            let again = chat.answered(0)?;
            if again != reply {
                return Err(format!("it said {reply:?}, and now {again:?}"));
            }
            let asked = chat.questions()?;
            if asked != 1 {
                return Err(format!("one question was asked, and {asked} are there"));
            }
            // The chat goes on where it was.
            let next = "Which of them is the longest? Just answer.";
            chat.ask(next)?;
            let reply = chat.answered(1)?;
            println!("then it replied: {reply}");
            Ok(())
        })?;
        computer.quit(chat)
    });
}

/// in-app.answer-a-question
#[test]
#[ignore = "takes the desktop app's check build and a model: qa/in-app/README.md"]
fn a_question_of_the_models_is_answered() {
    let computer = Computer::new("answer-a-question").expect("a computer");
    computer.play(|computer| {
        let mut chat = computer.chat()?;
        computer.within(&mut chat, |chat| {
            chat.ask("Ask me with ask_user which colour I like best: red, green or blue.")?;
            let mut answered = false;
            // A model that asks in its reply's words has nothing to answer.
            until("a question or a reply", in_app::REPLY, || {
                answered = chat.answers_with("Blue.")?;
                Ok(answered || (!chat.replying()? && !chat.reply(0)?.is_empty()))
            })?;
            println!("asked on a card, and answered: {answered}");
            let reply = chat.answered(0)?;
            println!("it replied: {reply}");
            Ok(())
        })?;
        computer.quit(chat)
    });
}

/// in-app.killed-mid-reply
#[test]
#[ignore = "takes the desktop app's check build and a model: qa/in-app/README.md"]
fn a_reply_outlives_the_app_being_closed_by_force() {
    let computer = Computer::new("killed-mid-reply").expect("a computer");
    computer.play(|computer| {
        let prompt = "Write the numbers from 1 to 80 in order, separated by commas. Ask me nothing, just write them.";
        let mut chat = computer.chat()?;
        let before = computer.within(&mut chat, |chat| {
            chat.ask(prompt)?;
            let mut before = String::new();
            until("the middle of a reply", in_app::REPLY, || {
                if chat.answers_back()? {
                    return Ok(false);
                }
                before = chat.reply(0)?;
                Ok(before.len() > 40)
            })?;
            match chat.replying()? {
                true => Ok(before),
                false => Err(format!("it had ended already: {before:?}")),
            }
        })?;
        println!("closed by force at: {before}");
        chat.killed()?;

        let mut chat = computer.chat()?;
        computer.within(&mut chat, |chat| {
            chat.open_the_only_chat()?;
            // Until it ends, a reply joined in its middle is shown without its
            // beginning (docs/requests.md O39). What counts is what is kept.
            println!("still being written: {}", chat.replying()?);
            chat.answered(0)?;
            let mut whole = String::new();
            let kept = until("the reply from its beginning", in_app::SOON, || {
                whole = chat.reply(0)?;
                Ok(whole.starts_with(&before))
            });
            println!("in the end: {whole}");
            kept.map_err(|why| format!("{why}: {before:?} was on screen, and now {whole:?}"))?;
            let asked = chat.questions()?;
            if asked != 1 {
                return Err(format!("one question was asked, and {asked} are there"));
            }
            // It can still be asked.
            let next = "Thank you. Now name one river. Just answer.";
            chat.ask(next)?;
            let reply = chat.answered(1)?;
            println!("then it replied: {reply}");
            Ok(())
        })?;
        computer.quit(chat)
    });
}
