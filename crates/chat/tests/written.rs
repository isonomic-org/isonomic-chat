// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A chat copied and saved as Markdown, from its two menus.

extern crate ui as gpui;

#[path = "support/run.rs"]
#[allow(dead_code)]
mod run;

use conversation_host::{HostError, ScriptedHost, ScriptedReply};
use isonomic_chat::store::MemoryStore;
use run::Run;
use std::rc::Rc;
use ui::component::WindowExt as _;
use ui::{ClipboardItem, SharedString, TestAppContext};

fn say(run: &Run, cx: &mut TestAppContext, prompt: &str, reply: &str) {
    let reply = ScriptedReply::text(reply).with_title("Fruit: a/b");
    run.host.script(reply);
    run.ask(cx, prompt);
    run.answered(cx);
}

/// A chat of two turns, the second written anew.
fn start(cx: &mut TestAppContext) -> (Run, ScriptedHost, Rc<MemoryStore>) {
    let (host, store) = run::setup(cx);
    let run = Run::start(cx, &host, &store);
    say(&run, cx, "Name a *fruit*", "Apple.\n\n```rs\nlet a;");
    say(&run, cx, "Another", "Banana.");
    run.host.script(ScriptedReply::text("Cherry."));
    let id = run.facts(cx).chat.expect("a chat is open");
    run.act(cx, |_, cx| {
        let view = run.shell.read(cx).thread(&id).expect("open").clone();
        view.update(cx, |view, cx| view.edit(1, "One more".into(), cx));
    });
    run.answered(cx);
    (run, host, store)
}

const FIRST: &str =
    "# Fruit: a/b\n\n## You\n\nName a *fruit*\n\n## Chat\n\nApple.\n\n```rs\nlet a;\n```\n\n";

fn copied(cx: &mut TestAppContext) -> Option<String> {
    cx.read_from_clipboard()?.text()
}

/// Click an item of a menu.
fn pick(run: &Run, cx: &mut TestAppContext, menu: &str, item: &str) {
    run.click(cx, SharedString::from(menu.to_owned()));
    run.click(cx, SharedString::from(format!("{menu}-{item}")));
}

/// chat.copy-markdown
#[ui::test]
fn the_open_chat_is_copied_in_the_version_on_show(cx: &mut TestAppContext) {
    let (run, ..) = start(cx);
    pick(&run, cx, "chat-title-menu", "copy");
    let last = |prompt: &str, reply: &str| {
        let text = format!("{FIRST}## You\n\n{prompt}\n\n## Chat\n\n{reply}\n");
        Some(text)
    };
    assert_eq!(copied(cx), last("One more", "Cherry."));

    let id = run.facts(cx).chat.expect("a chat is open");
    run.act(cx, |_, cx| {
        let view = run.shell.read(cx).thread(&id).expect("open").clone();
        view.update(cx, |view, cx| view.show_version(1, 0, cx));
    });
    pick(&run, cx, "chat-title-menu", "copy");
    assert_eq!(copied(cx), last("Another", "Banana."));
}

/// chat.save-markdown
#[ui::test]
fn a_chat_that_is_not_open_is_saved_from_its_row(cx: &mut TestAppContext) {
    let (run, host, store) = start(cx);
    let id = run.facts(cx).chat.expect("a chat is open");
    run.quit(cx);
    let run = Run::start(cx, &host, &store);
    let path = std::env::temp_dir().join(format!("{id}-written.md"));
    pick(&run, cx, &format!("chat-row-menu-{id}"), "save");
    let to = path.clone();
    cx.simulate_new_path_selection(move |_| Some(to));
    run.act(cx, |_, _| {});
    let text = std::fs::read_to_string(&path).expect("saved");
    std::fs::remove_file(&path).expect("remove it");
    assert_eq!(
        text,
        format!("{FIRST}## You\n\nOne more\n\n## Chat\n\nCherry.\n")
    );
}

/// chat.copy-fails
#[ui::test]
fn a_chat_that_cannot_be_read_says_so_and_leaves_the_clipboard(cx: &mut TestAppContext) {
    let (run, host, store) = start(cx);
    let id = run.facts(cx).chat.expect("a chat is open");
    run.quit(cx);
    let run = Run::start(cx, &host, &store);
    cx.write_to_clipboard(ClipboardItem::new_string("mine".into()));
    host.refuse_following([HostError::new("disconnected", "The engine went away")]);
    pick(&run, cx, &format!("chat-row-menu-{id}"), "copy");
    assert_eq!(copied(cx).as_deref(), Some("mine"));
    let said = run.act(cx, |window, cx| window.notifications(cx).len());
    assert_eq!(said, 1);
}

/// chat.copy-running
#[ui::test]
fn a_reply_as_it_stands_and_a_refusal_are_copied(cx: &mut TestAppContext) {
    let (host, store) = run::setup(cx);
    let run = Run::start(cx, &host, &store);
    host.script(ScriptedReply::refusal("I will not do that.").with_title("No"));
    run.ask(cx, "Do it");
    run.answered(cx);
    host.script(ScriptedReply::text("one two three four"));
    run.ask(cx, "Count");
    host.pump(2);
    cx.run_until_parked();
    let shown = run.reads(cx).pop().expect("a turn").1;
    assert!(!shown.is_empty() && shown.len() < 18, "{shown}");
    pick(&run, cx, "chat-title-menu", "copy");
    let text = copied(cx).expect("copied");
    assert!(text.contains("## Chat\n\nI will not do that.\n\n## You\n\nCount\n\n## Chat"));
    assert!(text.ends_with(&format!("{}\n", shown.trim_end())), "{text}");
}
