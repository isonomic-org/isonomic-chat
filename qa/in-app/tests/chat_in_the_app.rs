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
        let prompt = "Name three large rivers in Europe.";
        let mut chat = computer.chat()?;
        let reply = computer.within(&mut chat, |chat| {
            chat.ask(prompt)?;
            chat.answered(0, prompt)
        })?;
        println!("it replied: {reply}");
        chat.quit()?;
        computer.engine_ends()?;

        let mut chat = computer.chat()?;
        computer.within(&mut chat, |chat| {
            chat.open_the_only_chat()?;
            let again = chat.answered(0, prompt)?;
            if again != reply {
                return Err(format!("it said {reply:?}, and now {again:?}"));
            }
            if !chat.turn(0)?.iter().any(|words| words == prompt) {
                return Err("the question is not there".into());
            }
            // The chat goes on where it was.
            let next = "Which of them is the longest?";
            chat.ask(next)?;
            let reply = chat.answered(1, next)?;
            println!("then it replied: {reply}");
            Ok(())
        })?;
        chat.quit()?;
        computer.engine_ends()
    });
}

/// in-app.killed-mid-reply
#[test]
#[ignore = "takes the desktop app's check build and a model: qa/in-app/README.md"]
fn a_reply_outlives_the_app_being_closed_by_force() {
    let computer = Computer::new("killed-mid-reply").expect("a computer");
    computer.play(|computer| {
        let prompt = "Write the numbers from 1 to 80 in order, separated by commas.";
        let mut chat = computer.chat()?;
        let before = computer.within(&mut chat, |chat| {
            chat.ask(prompt)?;
            let mut before = String::new();
            until("the middle of a reply", in_app::REPLY, || {
                before = chat.reply(0, prompt)?;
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
            let whole = chat.answered(0, prompt)?;
            println!("in the end: {whole}");
            let asked = chat.turn(0)?.iter().filter(|w| *w == prompt).count();
            if asked != 1 {
                return Err(format!("the question is there {asked} times"));
            }
            if !chat.turn(1)?.is_empty() {
                return Err("there is a second turn nobody asked for".into());
            }
            if !whole.starts_with(&before) {
                return Err(format!("{before:?} was on screen, and now {whole:?}"));
            }
            // It can still be asked.
            let next = "Thank you. Now name one river.";
            chat.ask(next)?;
            let reply = chat.answered(1, next)?;
            println!("then it replied: {reply}");
            Ok(())
        })?;
        chat.quit()?;
        computer.engine_ends()
    });
}
