// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Messages that wait when something goes wrong: none is lost, none goes
//! twice, and none goes before its time.

use super::*;
use conversation_host::WaitingState;

fn error(code: &str) -> HostError {
    HostError::new(code, "It did not work.")
}

impl Opened {
    fn take_elsewhere(&self, cx: &mut TestAppContext, at: usize) {
        let id = self.waiting(cx)[at].0.clone();
        let taken = self.store.unsent().take(&id);
        assert_eq!(futures::executor::block_on(taken), Ok(true));
    }

    fn kept(&self, cx: &mut TestAppContext) -> Vec<(String, WaitingState)> {
        let kept = self.store.unsent().waiting(&self.chat(cx));
        let kept = futures::executor::block_on(kept).expect("read").into_iter();
        kept.map(|m| (m.prompt.text, m.state)).collect()
    }
}

#[ui::test]
fn a_chat_opened_again_sends_nothing_by_itself(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.enter(cx, "One");
    let chat = h.chat(cx);
    let id = SessionId::new(chat.to_string());
    h.finish(cx);
    let before = h.host.events(&id).len();
    h.enter(cx, "And");
    h.finish(cx);
    let each = h.host.events(&id).len() - before;
    // Its log is read 512 events at a time: one part ends inside a reply,
    // the next just after one.
    for end in [513, 1_024] {
        while h.host.events(&id).len() + each < end {
            h.host.compact(&id, "Earlier messages were summed up.");
        }
        h.enter(cx, "And");
        h.finish(cx);
        assert_eq!(h.host.events(&id).len(), end);
    }
    h.enter(cx, "Last");
    h.enter(cx, "Waits");
    cx.simulate_keystrokes(h.window.into(), "escape");
    h.settle(cx);
    assert_eq!(h.words(cx), ["Waits"]);
    let next = h.again(cx);
    next.open(cx, &chat);
    next.finish(cx);
    assert_eq!(next.words(cx), ["Waits"]);
    assert_eq!(next.prompts(cx).last().map(String::as_str), Some("Last"));
}

#[ui::test]
fn none_overtakes_one_that_another_window_sends(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.enter(cx, "One");
    h.enter(cx, "Two");
    h.enter(cx, "Three");
    h.take_elsewhere(cx, 0);
    h.finish(cx);
    assert_eq!(h.prompts(cx), ["One"]);
    let states = [WaitingState::Going, WaitingState::Waiting];
    let kept = h.kept(cx).into_iter().map(|(_, state)| state);
    assert_eq!(kept.collect::<Vec<_>>(), states);
}

#[ui::test]
fn one_that_is_refused_waits_again(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.enter(cx, "One");
    let path = h.add(cx, "refused.txt");
    h.enter(cx, "Two");
    h.enter(cx, "Three");
    h.host.refuse_next_send(error("insufficient_memory"));
    h.finish(cx);
    h.finish(cx);
    assert_eq!(h.prompts(cx), ["One"]);
    assert_eq!(h.words(cx), ["Two", "Three"]);
    let chat = h.chat(cx);
    let notice = h.shell.read_with(cx, |shell, cx| {
        let thread = shell.thread(&chat).expect("the chat").read(cx);
        thread.notice().cloned()
    });
    assert_eq!(notice.as_deref(), Some("It did not work."));
    // It is there after a restart, with its file, and goes when asked to.
    let next = h.again(cx);
    next.open(cx, &chat);
    assert_eq!(next.words(cx), ["Two", "Three"]);
    assert_eq!(next.files.kept().len(), 1);
    next.press(cx, "send", 0);
    next.finish(cx);
    next.finish(cx);
    assert_eq!(next.prompts(cx), ["One", "Two", "Three"]);
    assert_eq!(next.kept(cx), []);
    let _ = std::fs::remove_file(path);
}

#[ui::test]
fn one_that_may_have_gone_is_the_persons_to_send(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.enter(cx, "One");
    let path = h.add(cx, "perhaps.txt");
    h.enter(cx, "Two");
    h.enter(cx, "Three");
    h.host.refuse_next_send(error("timed_out"));
    h.finish(cx);
    let two = ("Two".to_owned(), WaitingState::Unsure);
    assert_eq!(h.kept(cx)[0], two);
    h.enter(cx, "Four");
    h.finish(cx);
    h.finish(cx);
    h.finish(cx);
    assert_eq!(h.prompts(cx), ["One", "Four", "Three"]);
    assert_eq!(h.words(cx), ["Two"]);
    // Refused when tried again, it still may have gone the first time.
    h.host.refuse_next_send(error("insufficient_memory"));
    h.press(cx, "send", 0);
    assert_eq!(h.kept(cx), [two]);
    // The host may have its file, also once it is edited.
    h.press(cx, "edit", 0);
    let files = h.shell.read_with(cx, |shell, cx| shell.files(cx));
    let files = files.expect("Chat keeps files");
    cx.update(|cx| {
        files.update(cx, |files, cx| {
            let id = files.files()[0].0;
            files.remove(id, cx);
        })
    });
    h.settle(cx);
    assert_eq!((h.attached(cx), h.files.kept().len()), (0, 1));
    let _ = std::fs::remove_file(path);
}

#[ui::test]
fn after_a_reply_cut_at_the_limit_they_wait(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.host
        .script(ScriptedReply::text("One two three four.").cut_after(2));
    h.write(cx, "One");
    cx.simulate_keystrokes(h.window.into(), "enter");
    h.settle(cx);
    h.enter(cx, "Two");
    h.finish(cx);
    assert_eq!(h.prompts(cx), ["One"]);
    assert_eq!(h.words(cx), ["Two"]);
}

#[ui::test]
fn an_edited_one_is_in_the_draft_before_it_is_gone(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.enter(cx, "One");
    h.enter(cx, "Two");
    h.press(cx, "edit", 0);
    // No time has passed for the draft to be kept by itself.
    let draft = h.store.unsent().draft(&h.chat(cx));
    let draft = futures::executor::block_on(draft).expect("read");
    assert_eq!(draft.map(|draft| draft.text).as_deref(), Some("Two"));
    // It waits again before the draft was looked at: the draft is empty.
    cx.simulate_keystrokes(h.window.into(), "enter");
    h.pass(cx, 600);
    assert_eq!(h.words(cx), ["Two"]);
    let draft = h.store.unsent().draft(&h.chat(cx));
    assert_eq!(futures::executor::block_on(draft), Ok(None));
}

#[ui::test]
fn a_deleted_project_takes_its_draft_along(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.act(cx, |shell, _, cx| shell.make_project("Acme", "", cx));
    let id = h
        .shell
        .read_with(cx, |shell, _| shell.projects()[0].id.clone());
    h.act(cx, |shell, _, cx| shell.open_project(&id, cx));
    let path = h.add(cx, "project.txt");
    h.pass(cx, 600);
    let place = format!("project:{id}");
    let draft = h.store.unsent().draft(&place);
    let draft = futures::executor::block_on(draft).expect("read");
    assert_eq!(draft.map(|draft| draft.files.len()), Some(1));
    h.act(cx, |shell, _, cx| shell.delete_project(&id, true, cx));
    h.pass(cx, 600);
    assert!(h.files.kept().is_empty());
    let draft = h.store.unsent().draft(&place);
    assert_eq!(futures::executor::block_on(draft), Ok(None));
    let _ = std::fs::remove_file(path);
}
