// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chat in the real app under much at once and for long: ten replies open
//! together, and hours of chatting. `qa/in-app/README.md` says what they take.

use std::time::{Duration, Instant};

use in_app::usage::{Usage, middle};
use in_app::{Chat, Computer, Outcome};

/// Each chat counts in a hundred of its own, so a number tells whose it is.
/// Counting ends by itself; a small model asked to repeat a word may never stop.
const CHATS: u32 = 10;
const COUNTED: u32 = 25;

/// in-app.ten-at-once
#[test]
#[ignore = "takes the desktop app's check build and a model: qa/in-app/README.md"]
fn ten_replies_at_once_stay_apart() {
    let computer = Computer::new("ten-at-once").expect("a computer");
    computer.play(|computer| {
        let mut chat = computer.chat()?;
        computer.within(&mut chat, |chat| {
            let mut ids = Vec::new();
            for chat_number in 1..=CHATS {
                if !ids.is_empty() {
                    chat.start_another()?;
                }
                let (from, to) = (chat_number * 100 + 1, chat_number * 100 + COUNTED);
                let ask = format!("Write the numbers from {from} to {to}. Just write them, without tools.");
                ids.push(chat.ask_in_a_new_chat(&ask)?);
            }
            let mut open = 0;
            let mut slowest = Duration::ZERO;
            for id in &ids {
                let pressed = Instant::now();
                chat.open_chat(id)?;
                slowest = slowest.max(pressed.elapsed());
                open += usize::from(chat.replying()?);
            }
            println!("{open} of 10 replies were open together; the slowest of those chats opened in {} ms", slowest.as_millis());
            if open < 5 {
                return Err(format!("only {open} replies were open at once, which proves nothing"));
            }
            // Read twice: what is kept is what was drawn.
            let since = Instant::now();
            let mut replies = Vec::new();
            for (id, chat_number) in ids.iter().zip(1..) {
                chat.open_chat(id)?;
                let left = (in_app::REPLY * 3).saturating_sub(since.elapsed());
                match chat.answered_within(0, left.max(in_app::SOON * 2)) {
                    Ok(reply) => {
                        println!("chat {chat_number}: {}", reply.replace('\n', " "));
                        replies.push((id, chat_number, reply));
                    }
                    // A small model can go round and round. That is its own
                    // fault, as long as the chat still writes or says why not.
                    Err(why) if chat.replying()? || chat.has_notice()? => {
                        println!("chat {chat_number} is stopped: {why}");
                        chat.tell()?;
                        chat.stop()?;
                    }
                    Err(why) => return Err(format!("chat {chat_number}: {why}")),
                }
            }
            println!("{} of 10 replies are whole", replies.len());
            if replies.len() < 8 {
                return Err("too few replies are whole".to_owned());
            }
            for (id, chat_number, reply) in &replies {
                chat.open_chat(id)?;
                let again = chat.answered(0)?;
                if again != *reply {
                    return Err(format!("it said {reply:?}, and now {again:?}"));
                }
                counted(*chat_number, reply)?;
                if chat.questions()? != 1 {
                    return Err(format!("chat {chat_number} does not hold one question"));
                }
            }
            Ok(())
        })?;
        computer.quit(chat)
    });
}

/// The reply holds the numbers of its own chat, and no other chat's. A small
/// model may miss one in the middle; its first and last must be there.
fn counted(chat_number: u32, reply: &str) -> Outcome {
    let numbers = reply.split(|c: char| !c.is_ascii_digit());
    let numbers: Vec<u32> = numbers.filter_map(|n| n.parse().ok()).collect();
    let own = |n: &u32| n / 100 == chat_number;
    if let Some(other) = numbers.iter().find(|n| **n > 100 && !own(n)) {
        return Err(format!(
            "chat {chat_number} holds another's {other}: {reply:?}"
        ));
    }
    let (from, to) = (chat_number * 100 + 1, chat_number * 100 + COUNTED);
    match numbers.contains(&from) && numbers.contains(&to) {
        true => Ok(()),
        false => Err(format!("chat {chat_number} is not whole: {reply:?}")),
    }
}

/// How many questions a chat gets before the next one is started.
const TURNS: usize = 8;
const ASKS: [&str; 8] = [
    "Name one fruit. Just answer.",
    "Name one city in Spain. Just answer.",
    "Write one short sentence about rain. Just answer.",
    "Name one planet. Just answer.",
    "Name one animal that swims. Just answer.",
    "Write the numbers from 1 to 20. Just write them.",
    "Name one colour. Just answer.",
    "Say good night in one short sentence. Just answer.",
];

/// What a long session shows as it goes.
#[derive(Default)]
struct Session {
    turns: usize,
    /// Turns the model did not finish in time, which were stopped.
    stopped: usize,
    /// Turns that ended without a word.
    empty: usize,
    chats: usize,
    /// When, and how much memory the app took then.
    memory: Vec<(Duration, f64)>,
    /// When, and how long the chat before took to open, in milliseconds.
    opened: Vec<(Duration, f64)>,
}

impl Session {
    fn look(&mut self, chat: &Chat, since: Instant) {
        let (at, usage) = (since.elapsed(), Usage::of(chat.id()));
        println!(
            "{:>4.0} min, {} turns in {} chats: {usage}",
            at.as_secs_f64() / 60.,
            self.turns,
            self.chats
        );
        self.memory.push((at, usage.app()));
    }

    /// The memory after the first `warm` against that at the end.
    fn growth(&self, warm: Duration) -> (f64, f64) {
        let settled = self.memory.iter().filter(|(at, _)| *at >= warm);
        let sizes: Vec<f64> = settled.map(|(_, size)| *size).collect();
        let few = sizes.len().min(5);
        (middle(&sizes[..few]), middle(&sizes[sizes.len() - few..]))
    }
}

/// in-app.long-session
#[test]
#[ignore = "takes the desktop app's check build and a model: qa/in-app/README.md"]
fn a_long_session_keeps_its_pace() {
    let minutes = std::env::var("ISONOMIC_APP_MINUTES").ok();
    let minutes: u64 = minutes.map_or(10, |m| m.parse().expect("whole minutes"));
    let length = Duration::from_secs(minutes * 60);
    // The first half hour fills what is kept on purpose.
    let warm = (length / 3).min(Duration::from_secs(30 * 60));
    let computer = Computer::new("long-session").expect("a computer");
    computer.play(|computer| {
        let mut chat = computer.chat()?;
        let mut session = Session::default();
        let since = Instant::now();
        let last = computer.within(&mut chat, |chat| {
            chat.look_less_often();
            session.look(chat, since);
            let mut before: Option<(String, usize, String)> = None;
            loop {
                let one = one_chat(chat, &mut session, since, length)?;
                // The chat before is still what it was.
                if let Some((id, index, reply)) = &before {
                    let pressed = Instant::now();
                    chat.open_chat(id)?;
                    let took = pressed.elapsed().as_secs_f64() * 1000.;
                    session.opened.push((since.elapsed(), took));
                    let again = chat.answered(*index)?;
                    if again != *reply {
                        return Err(format!("it said {reply:?}, and now {again:?}"));
                    }
                }
                before = one.or(before);
                if since.elapsed() >= length {
                    break;
                }
                chat.start_another()?;
            }
            Ok(before)
        })?;
        session.look(&chat, since);
        let opened = |late: bool| {
            let half = session.opened.iter().filter(|(at, _)| (*at > length / 2) == late);
            middle(&half.map(|(_, took)| *took).collect::<Vec<_>>())
        };
        println!(
            "SUMMARY: {} turns in {} chats over {:.0} minutes, {} stopped, {} without a word; a chat opened in {:.0} ms in the first half and {:.0} in the second",
            session.turns,
            session.chats,
            since.elapsed().as_secs_f64() / 60.,
            session.stopped,
            session.empty,
            opened(false),
            opened(true),
        );
        let (early, late) = session.growth(warm);
        let grown = late - early;
        println!(
            "SUMMARY: the app took {early:.0} MB after {:.0} minutes and {late:.0} MB at the end ({grown:+.0} MB, {:+.0}%)",
            warm.as_secs_f64() / 60.,
            100. * grown / early.max(1.),
        );
        computer.quit(chat)?;

        let mut chat = computer.chat()?;
        computer.within(&mut chat, |chat| {
            let Some((id, index, reply)) = &last else {
                return Ok(());
            };
            chat.open_chat(id)?;
            let again = chat.answered(*index)?;
            match again == *reply {
                true => Ok(()),
                false => Err(format!("before the quit it said {reply:?}, and now {again:?}")),
            }
        })?;
        computer.quit(chat)?;

        if session.stopped > 1 + session.turns / 50 {
            return Err(format!("{} of {} turns did not end", session.stopped, session.turns));
        }
        // A small model says nothing now and then. More than that is a fault.
        if session.empty > 2 + session.turns / 10 {
            return Err(format!("{} of {} turns ended without a word", session.empty, session.turns));
        }
        // A short session says nothing about growth.
        let long = length >= Duration::from_secs(2 * 60 * 60);
        if long && (grown > 50. || grown > early * 0.1) {
            return Err(format!("the app grew from {early:.0} to {late:.0} MB"));
        }
        Ok(())
    });
}

/// One chat of up to `TURNS` questions; its id, and the index and words of
/// its last whole reply, if it got one.
fn one_chat(
    chat: &mut Chat,
    session: &mut Session,
    since: Instant,
    length: Duration,
) -> Outcome<Option<(String, usize, String)>> {
    let mut id = String::new();
    let mut last = (0, String::new());
    session.chats += 1;
    for (index, ask) in ASKS.iter().take(TURNS).enumerate() {
        match index {
            0 => id = chat.ask_in_a_new_chat(ask)?,
            _ => chat.ask(ask)?,
        }
        session.turns += 1;
        match chat.answered(index) {
            Ok(reply) => last = (index, reply),
            Err(why) => {
                println!("turn {index} has no whole reply: {why}");
                match why == in_app::NO_WORDS {
                    true => session.empty += 1,
                    false => session.stopped += 1,
                }
                chat.tell()?;
                chat.stop()?;
                // Is it there once the chat is drawn anew? Then it was the
                // window that missed it, not the model.
                chat.start_another()?;
                chat.open_chat(&id)?;
                std::thread::sleep(Duration::from_secs(2));
                println!("opened again, turn {index} reads {:?}", chat.reply(index)?);
                chat.tell()?;
                // What is left of it is not compared.
                break;
            }
        }
        let due = session.memory.last().map_or(Duration::ZERO, |(at, _)| *at);
        if since.elapsed() > due + Duration::from_secs(60) {
            session.look(chat, since);
        }
        if since.elapsed() >= length {
            break;
        }
    }
    Ok((!last.1.is_empty()).then_some((id, last.0, last.1)))
}
