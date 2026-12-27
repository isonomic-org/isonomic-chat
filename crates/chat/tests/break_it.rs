// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a person, or a model, does to break Chat, and what has to hold.
//! `qa/break-it.yaml` lists every such attack with the tests that make it.

extern crate ui as gpui;

#[path = "support/run.rs"]
#[allow(dead_code)]
mod run;

use conversation_host::{ScriptedReply, ScriptedTool};
use isonomic_chat::Waiting;
use run::{Run, setup};
use std::time::Duration;
use ui::component::{Theme, ThemeMode};
use ui::test::{ClickOptions, TestWindowExt as _};
use ui::{ElementId, TestAppContext, px, size};

const COUNT: &str = "One two three four five six seven.";

/// The prompts of the open chat.
fn prompts(chat: &Run, cx: &mut TestAppContext) -> Vec<String> {
    chat.reads(cx)
        .into_iter()
        .map(|(prompt, _)| prompt)
        .collect()
}

/// B01: Send and Stop pressed again and again.
#[ui::test]
fn many_clicks_send_once_and_stop_once(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    host.script(ScriptedReply::text("Yes."));
    chat.ask(cx, "Begin");
    chat.answered(cx);

    host.script(ScriptedReply::text(COUNT));
    host.script(ScriptedReply::text("Never asked for."));
    chat.write(cx);
    chat.act(cx, |window, cx| {
        window.input("Count to seven", cx);
        let send = ClickOptions::new().with_count(2);
        window.render_frame(cx);
        window.click_with_options("send", send, cx);
    });
    // The button is Stop now; Enter is what a hurried hand presses on.
    chat.act(cx, |window, cx| {
        for _ in 0..50 {
            window.press("enter", cx);
        }
    });
    let sent = prompts(&chat, cx);
    assert_eq!(sent, ["Begin", "Count to seven"]);
    // The second click may have been Stop's: either way one turn ends once.
    host.pump(3);
    cx.run_until_parked();
    if chat.facts(cx).streaming {
        chat.act(cx, |window, cx| {
            window.click_with_options("stop", ClickOptions::new().with_count(2), cx)
        });
    }
    chat.answered(cx);
    assert!(!chat.facts(cx).streaming);
    assert_eq!(prompts(&chat, cx), sent);
}

/// B03: keys that must not send, or answer, by accident.
#[ui::test]
fn shift_enter_and_escape_send_and_answer_nothing(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    chat.write(cx);
    chat.act(cx, |window, cx| {
        window.input("Line one", cx);
        window.press("shift-enter", cx);
        window.input("line two", cx);
        window.press("escape", cx);
    });
    assert_eq!(chat.facts(cx).chat, None, "nothing was sent");
    let ask = ScriptedTool::question("Which day?", &[("mon", "Monday"), ("tue", "Tuesday")]);
    host.script(ScriptedReply::text("Booked.").with_tool(ask));
    chat.write(cx);
    chat.act(cx, |window, cx| window.press("enter", cx));
    chat.answered(cx);
    assert_eq!(prompts(&chat, cx), ["Line one\nline two"]);
    assert_eq!(chat.facts(cx).waiting, Some(Waiting::Answer));
    chat.act(cx, |window, cx| {
        window.press("escape", cx);
        window.press("escape", cx);
    });
    chat.answered(cx);
    assert!(host.answers().is_empty(), "Escape is no answer");

    // The same of an approval, after a message in the answer's place.
    host.script(ScriptedReply::text("As you like."));
    chat.ask(cx, "Never mind the day");
    chat.answered(cx);
    chat.answered(cx);
    let send = ScriptedTool::new("send_mail", conversation_model::schema::Value::Null, "sent")
        .asking("Send the mail to Dana");
    host.script(ScriptedReply::text("Sent.").with_tool(send));
    chat.ask(cx, "Tell Dana");
    chat.answered(cx);
    assert_eq!(chat.facts(cx).waiting, Some(Waiting::Approval));
    chat.act(cx, |window, cx| {
        window.press("escape", cx);
        window.press("enter", cx);
    });
    chat.answered(cx);
    let read = chat.reads(cx);
    assert_ne!(read.last().expect("a turn").1, "Sent.", "it did not run");
}

/// B06, B07: the worst text, asked and answered.
#[ui::test]
fn odd_and_endless_text_is_kept_whole(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    let odd = [
        format!("{family} \u{1f1f5}\u{1f1f9} e\u{301}\u{323} \u{1f44d}\u{1f3fd}"),
        "\u{5e9}\u{5dc}\u{5d5}\u{5dd} hello \u{645}\u{631}\u{62d}\u{628}\u{627} 123".to_owned(),
        "zero\u{200b}width\u{2060}and\u{feff}marks\u{202e}turned\u{202c}".to_owned(),
        "a".repeat(10_000),
    ];
    for text in &odd {
        host.script(ScriptedReply::text(text.clone()));
        chat.write(cx);
        let view = text.clone();
        cx.write_to_clipboard(ui::ClipboardItem::new_string(view));
        chat.act(cx, |window, cx| {
            window.press(
                if cfg!(target_os = "macos") {
                    "cmd-v"
                } else {
                    "ctrl-v"
                },
                cx,
            );
            window.render_frame(cx);
            window.press("enter", cx);
        });
        chat.answered(cx);
        chat.act(cx, |window, cx| window.render_frame(cx));
        let read = chat.reads(cx);
        let (prompt, reply) = read.last().expect("a turn");
        assert_eq!(
            (prompt.as_str(), reply.trim()),
            (text.as_str(), text.as_str())
        );
    }
    let code = format!("```rust\n{}```", "let x = 1;\n".repeat(10_000));
    host.script(ScriptedReply::text(code.clone()));
    chat.ask(cx, "Ten thousand lines, please");
    chat.answered(cx);
    chat.act(cx, |window, cx| window.render_frame(cx));
    assert_eq!(chat.reads(cx).last().expect("a turn").1.trim(), code);
}

/// B09: the window, the theme and the text change under a reply and an ask.
#[ui::test]
fn a_change_of_size_theme_or_text_loses_nothing(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    let ask = ScriptedTool::question("Which day?", &[("mon", "Monday"), ("tue", "Tuesday")]);
    host.script(ScriptedReply::text(COUNT));
    host.script(ScriptedReply::text("Booked.").with_tool(ask));
    chat.ask(cx, "Count to seven");
    let looks = [
        (ThemeMode::Dark, 24., 620.),
        (ThemeMode::Light, 13., 1_900.),
        (ThemeMode::Dark, 16., 900.),
    ];
    let change = |cx: &mut TestAppContext, (theme, text, width): (ThemeMode, f32, f32)| {
        cx.update(|cx| {
            Theme::change(theme, None, cx);
            Theme::global_mut(cx).font_size = px(text);
        });
        cx.simulate_window_resize(chat.window.into(), size(px(width), px(700.)));
        chat.act(cx, |window, cx| window.render_frame(cx));
    };
    for look in looks {
        host.pump(1);
        cx.run_until_parked();
        change(cx, look);
    }
    chat.answered(cx);
    assert_eq!(chat.reads(cx)[0].1.trim(), COUNT);

    chat.ask(cx, "Book the tram");
    chat.answered(cx);
    assert_eq!(chat.facts(cx).waiting, Some(Waiting::Answer));
    // Words in the ask's own field.
    let typed = "The first one with a window seat";
    chat.act(cx, |window, cx| {
        window.within("question-card").click("input-state", cx)
    });
    chat.act(cx, |window, cx| window.input(typed, cx));

    for look in looks {
        change(cx, look);
    }
    chat.act(cx, |window, cx| window.press("enter", cx));
    chat.answered(cx);
    let answers = host.answers();
    assert_eq!(answers.len(), 1);
    assert!(format!("{answers:?}").contains(typed), "{answers:?}");
}

/// C01: sends, stops and switches in the middle of a reply.
#[ui::test]
fn a_switch_and_a_send_mid_reply_lose_nothing(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    host.script(ScriptedReply::text("The other chat."));
    chat.ask(cx, "Another matter");
    chat.answered(cx);
    let other = chat.rows(cx);
    chat.click(cx, "chat-new");
    host.script(ScriptedReply::text(COUNT));
    chat.ask(cx, "Count to seven");
    host.pump(2);
    cx.run_until_parked();

    // Away and back while it is written.
    chat.click(cx, other[0].clone());
    assert_eq!(prompts(&chat, cx), ["Another matter"]);
    host.pump(2);
    cx.run_until_parked();
    let rows = chat.rows(cx);
    let first: Vec<&ElementId> = rows.iter().filter(|row| **row != other[0]).collect();
    chat.click(cx, first[0].clone());
    assert_eq!(chat.reads(cx)[0].1.trim(), "One two three four");

    // Stop, and send at once.
    host.script(ScriptedReply::text("As you like."));
    chat.click(cx, "stop");
    chat.ask(cx, "Enough");
    chat.answered(cx);
    chat.answered(cx);
    let read = chat.reads(cx);
    let read: Vec<_> = read.iter().map(|(p, r)| (p.as_str(), r.trim())).collect();
    assert_eq!(
        read,
        [
            ("Count to seven", "One two three four"),
            ("Enough", "As you like.")
        ]
    );
}

/// C03: a chat deleted while its reply is written.
#[ui::test]
fn a_chat_deleted_mid_reply_is_gone_and_stays_gone(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    host.script(ScriptedReply::text(COUNT));
    chat.ask(cx, "Count to seven");
    host.pump(2);
    cx.run_until_parked();
    let id = chat.facts(cx).chat.expect("a chat");
    chat.act(cx, |window, cx| {
        chat.shell
            .update(cx, |shell, cx| shell.confirm_delete(&id, window, cx));
    });
    chat.act(cx, |window, cx| window.press("enter", cx));
    chat.answered(cx);
    assert_eq!(chat.facts(cx).chat, None);
    assert!(chat.rows(cx).is_empty());
    chat.quit(cx);
    let chat = Run::start(cx, &host, &store);
    assert!(chat.rows(cx).is_empty(), "nor at the next start");
}

/// B12: a hosted model that fails for a while, then for good.
#[ui::test]
fn a_model_that_keeps_failing_says_so_and_sends_once(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    host.script(ScriptedReply::text(COUNT).retry_after(3, "The model is busy."));
    chat.ask(cx, "Count to seven");
    chat.answered(cx);
    assert_eq!(chat.reads(cx)[0].1.trim(), COUNT);
    host.script(ScriptedReply::text(COUNT).fail_after(3, "The model is not there."));
    chat.ask(cx, "And again");
    chat.answered(cx);
    cx.executor().advance_clock(Duration::from_secs(60));
    chat.answered(cx);
    assert!(!chat.facts(cx).streaming);
    assert_eq!(prompts(&chat, cx), ["Count to seven", "And again"]);
    // The next one goes through.
    host.script(ScriptedReply::text("Here."));
    chat.ask(cx, "Still there?");
    chat.answered(cx);
    assert_eq!(chat.reads(cx).last().expect("a turn").1, "Here.");
}

/// B17: the same chat in two windows, deleted in one.
#[ui::test]
fn one_chat_in_two_windows_ends_the_same_in_both(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let one = Run::start(cx, &host, &store);
    host.script(ScriptedReply::text("Yes."));
    one.ask(cx, "Begin");
    one.answered(cx);
    let two = Run::start(cx, &host, &store);
    let row = two.rows(cx)[0].clone();
    two.click(cx, row);
    host.script(ScriptedReply::text("From one."));
    one.ask(cx, "Typed in the first");
    one.answered(cx);
    host.script(ScriptedReply::text("From two."));
    two.ask(cx, "Typed in the second");
    two.answered(cx);
    let read = one.reads(cx);
    assert_eq!(read.len(), 3);
    assert_eq!(read, two.reads(cx));

    let id = one.facts(cx).chat.expect("a chat");
    one.act(cx, |window, cx| {
        one.shell
            .update(cx, |shell, cx| shell.delete_session(&id, window, cx));
    });
    assert!(one.rows(cx).is_empty());
    // The other still reads, and a message to it does not hang.
    two.ask(cx, "Are you there?");
    two.answered(cx);
    assert!(!two.facts(cx).streaming);
}

/// A chat with one answer, writing its second.
fn writing(cx: &mut TestAppContext) -> (conversation_host::ScriptedHost, Run) {
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    host.script(ScriptedReply::text("Yes."));
    chat.ask(cx, "Begin");
    chat.answered(cx);
    host.script(ScriptedReply::text(COUNT));
    chat.ask(cx, "Count");
    assert!(host.is_busy());
    (host, chat)
}

/// CH01.7: a chat deleted while it writes stops writing.
#[ui::test]
fn a_chat_deleted_while_it_writes_stops(cx: &mut TestAppContext) {
    let (host, chat) = writing(cx);
    let id = chat.facts(cx).chat.expect("a chat");
    chat.act(cx, |window, cx| {
        chat.shell
            .update(cx, |shell, cx| shell.delete_session(&id, window, cx));
    });
    cx.run_until_parked();
    assert!(!host.is_busy(), "nothing streams on unseen");
}

/// CH01.7: Delete all stops a reply being written too.
#[ui::test]
fn delete_all_stops_a_reply_being_written(cx: &mut TestAppContext) {
    let (host, chat) = writing(cx);
    chat.act(cx, |window, cx| {
        chat.shell
            .update(cx, |shell, cx| shell.delete_all_sessions(window, cx));
    });
    cx.run_until_parked();
    assert!(!host.is_busy(), "nothing streams on unseen");
}

/// A delete the host refuses leaves the reply writing.
#[ui::test]
fn a_refused_delete_leaves_the_reply_writing(cx: &mut TestAppContext) {
    let (host, chat) = writing(cx);
    let id = chat.facts(cx).chat.expect("a chat");
    let full = conversation_host::HostError::new("sql_error", "The disk is full.");
    host.refuse_next_write(full);
    chat.act(cx, |window, cx| {
        chat.shell
            .update(cx, |shell, cx| shell.delete_session(&id, window, cx));
    });
    cx.run_until_parked();
    assert!(host.is_busy(), "it was not deleted");
}

/// CH01.2: a chat whose reply was stopped before the host named it keeps
/// its first words, and the host keeps them for a restart.
#[ui::test]
fn a_stopped_first_reply_keeps_the_first_words(cx: &mut TestAppContext) {
    use conversation_host::ConversationHost as _;
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    host.script(ScriptedReply::text(COUNT).with_title("Counting"));
    chat.ask(cx, "Plan a trip to Lisbon");
    let id = chat.facts(cx).chat.expect("a chat");
    chat.act(cx, |_, cx| {
        let thread = chat.shell.read(cx).thread(&id).cloned().expect("a chat");
        thread.update(cx, |thread, cx| thread.stop(cx));
    });
    cx.run_until_parked();
    // A restart reads what the host keeps: the first words, with no reload.
    let title = |shell: &isonomic_chat::ChatShell| shell.sessions()[0].title.to_string();
    assert_eq!(
        chat.shell.read_with(cx, |shell, _| title(shell)),
        "Plan a trip to Lisbon"
    );
    let listed = futures::executor::block_on(host.list(Default::default())).expect("a list");
    assert_eq!(listed[0].title.as_deref(), Some("Plan a trip to Lisbon"));
}

/// CH01.2: a failed first reply keeps the first words too; one stopped
/// after it wrote is left for the host to name, once it is continued.
#[ui::test]
fn a_failed_first_reply_keeps_the_first_words_and_a_written_one_waits(cx: &mut TestAppContext) {
    use conversation_host::ConversationHost as _;
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    host.script(ScriptedReply::text(COUNT).fail_after(1, "It broke."));
    chat.ask(cx, "Plan a trip to Porto");
    host.finish();
    cx.run_until_parked();
    host.script(ScriptedReply::text(COUNT).with_title("Counting"));
    chat.act(cx, |window, cx| {
        chat.shell
            .update(cx, |shell, cx| shell.new_chat(window, cx))
    });
    chat.ask(cx, "Count for me");
    host.pump(2);
    cx.run_until_parked();
    let id = chat.facts(cx).chat.expect("a chat");
    chat.act(cx, |_, cx| {
        let thread = chat.shell.read(cx).thread(&id).cloned().expect("a chat");
        thread.update(cx, |thread, cx| thread.stop(cx));
    });
    cx.run_until_parked();
    let listed = futures::executor::block_on(host.list(Default::default())).expect("a list");
    let titles: Vec<_> = listed.iter().map(|chat| chat.title.as_deref()).collect();
    assert!(titles.contains(&Some("Plan a trip to Porto")), "{titles:?}");
    assert!(!titles.contains(&Some("Count for me")), "{titles:?}");
}

/// C02: a question left alone is still there, and still answers. (What the
/// engine does after an hour is the stress suite's.)
#[ui::test]
fn a_question_left_alone_still_answers(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    let ask = ScriptedTool::question("Which day?", &[("mon", "Monday"), ("tue", "Tuesday")]);
    host.script(ScriptedReply::text("Booked.").with_tool(ask));
    chat.ask(cx, "Book the tram");
    chat.answered(cx);
    cx.executor().advance_clock(Duration::from_secs(120));
    cx.run_until_parked();
    assert_eq!(chat.facts(cx).waiting, Some(Waiting::Answer));
    chat.act(cx, |window, cx| {
        window.within("question-card").click("input-state", cx);
        window.input("Tuesday", cx);
        window.press("enter", cx);
    });
    chat.answered(cx);
    assert_eq!(host.answers().len(), 1);
    assert_eq!(chat.reads(cx).last().expect("a turn").1, "Booked.");
}

/// B29: ten chats written at once keep their words apart.
#[ui::test]
fn ten_replies_at_once_never_mix(cx: &mut TestAppContext) {
    let (host, store) = setup(cx);
    let chat = Run::start(cx, &host, &store);
    let reply = |n: usize| {
        let words = (0..40).map(|word| format!("{n}-{word}"));
        words.collect::<Vec<_>>().join(" ")
    };
    let mut chats = Vec::new();
    for n in 0..10 {
        host.script(ScriptedReply::text(reply(n)));
        chat.ask(cx, &format!("Chat {n}"));
        chats.push(chat.facts(cx).chat.expect("a chat"));
        host.pump(1);
        cx.run_until_parked();
        if n < 9 {
            chat.click(cx, "chat-new");
        }
    }
    let running = |cx: &mut TestAppContext| {
        chat.shell.read_with(cx, |shell, cx| {
            chats.iter().filter(|id| shell.is_running(id, cx)).count()
        })
    };
    assert_eq!(running(cx), 10, "all of them are being written");
    // Look at one after another while they are.
    for id in chats.iter().cycle().take(20) {
        host.pump(1);
        cx.run_until_parked();
        chat.click(cx, ElementId::Name(format!("chat-row-{id}").into()));
    }
    chat.answered(cx);
    assert_eq!(running(cx), 0);
    for (n, id) in chats.iter().enumerate() {
        chat.click(cx, ElementId::Name(format!("chat-row-{id}").into()));
        assert_eq!(chat.reads(cx), [(format!("Chat {n}"), reply(n))]);
    }
}
