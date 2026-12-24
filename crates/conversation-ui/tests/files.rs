// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Files that go with a message: read and kept as they are added, sent with
//! the words, cut to what the model has room for, refused or tried again,
//! and let go when they are not sent.

extern crate ui as gpui;

use conversation_host::files::{Cut, HOSTED_BUDGET, LOCAL_BUDGET, Refusal};
use conversation_host::{
    ConversationHost, HostError, MemoryFiles, ScriptedHost, ScriptedReply, ScriptedTool,
};
use conversation_model::schema::Block;
use conversation_model::{Turn, TurnState, Zone, Zones};
use conversation_ui::{Attachments, ConversationCopy, ConversationView, FileState};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;
use ui::prelude::Context;
use ui::test::TestWindowExt as _;
use ui::{ElementId, Entity, SharedString, TestAppContext, VisualTestContext};

struct Harness {
    host: ScriptedHost,
    store: MemoryFiles,
    view: Entity<ConversationView>,
    window: VisualTestContext,
    folder: PathBuf,
}

impl Drop for Harness {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// `name` keeps the files of tests that run at once apart.
fn open(cx: &mut TestAppContext, name: &str) -> Harness {
    cx.update(ui::init);
    let host = ScriptedHost::new();
    let shared: Rc<dyn ConversationHost> = Rc::new(host.clone());
    let store = MemoryFiles::new();
    let files = Rc::new(store.clone());
    let (view, window) = cx.add_window_view(|window, cx| {
        let copy = ConversationCopy::default();
        let mut view = ConversationView::new(shared, "test", copy, window, cx);
        view.set_files(files, cx);
        view.set_zones(Zones::CONVERSATION.with(Zone::Panel), cx);
        view
    });
    let window = window.clone();
    let folder = std::env::temp_dir().join(format!("files-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    cx.run_until_parked();
    Harness {
        host,
        store,
        view,
        window,
        folder,
    }
}

impl Harness {
    fn write(&self, name: &str, bytes: impl AsRef<[u8]>) -> PathBuf {
        let path = self.folder.join(name);
        std::fs::write(&path, bytes).expect("the file is written");
        path
    }

    fn files(&self) -> Entity<Attachments> {
        self.window
            .read(|cx| self.view.read(cx).files().cloned())
            .expect("files")
    }

    fn add(&mut self, paths: Vec<PathBuf>) {
        let files = self.files();
        self.window
            .update(|_, cx| files.update(cx, |files, cx| files.add(paths, cx)));
        self.window.run_until_parked();
    }

    fn states(&self) -> Vec<(String, FileState)> {
        let files = self.files();
        let files = self.window.read(|cx| files.read(cx).files());
        files
            .into_iter()
            .map(|(_, name, state)| (name, state))
            .collect()
    }

    fn draw(&mut self) {
        for _ in 0..3 {
            self.window.update(|window, cx| window.render_frame(cx));
            self.window.run_until_parked();
        }
    }

    fn click(&mut self, id: &str) {
        self.draw();
        let id = ElementId::Name(SharedString::from(id.to_owned()));
        self.window.update(|window, cx| window.click(id, cx));
        self.window.run_until_parked();
    }

    fn shows(&mut self, id: &str) -> bool {
        self.draw();
        let id = ElementId::Name(SharedString::from(id.to_owned()));
        self.window
            .update(|window, _| window.try_find(id).is_some())
    }

    /// Type words, if any, and press Enter.
    fn enter(&mut self, words: &str) {
        let view = self.view.clone();
        self.window
            .update(|window, cx| view.update(cx, |view, cx| view.focus_composer(window, cx)));
        self.draw();
        self.window.simulate_input(words);
        self.window.simulate_keystrokes("enter");
        self.window.run_until_parked();
        self.host.finish();
        self.window.run_until_parked();
    }

    fn turns(&self) -> Vec<Turn> {
        self.window
            .read(|cx| self.view.read(cx).thread().turns().to_vec())
    }
}

const READY: FileState = FileState::Ready(None);

#[ui::test]
fn a_file_goes_with_the_words_and_opens_from_the_chat(cx: &mut TestAppContext) {
    let mut h = open(cx, "goes");
    let table: String = (0..200).map(|n| format!("item {n},{n}\n")).collect();
    let path = h.write("stock.csv", &table);
    h.add(vec![path]);
    assert_eq!(h.states(), [("stock.csv".into(), READY)]);
    assert_eq!(h.store.kept(), [("text/csv".to_owned(), table.len())]);

    h.host.script(ScriptedReply::text("200 items."));
    h.enter("How many items?");
    assert!(h.states().is_empty(), "the composer is empty again");
    let session = h.host.sessions().remove(0);
    let sent = format!("{:?}", h.host.events(&session));
    assert!(sent.contains("item 199,199"), "the host got the text");
    let turns = h.turns();
    assert_eq!(
        (turns.len(), turns[0].prompt.as_str()),
        (1, "How many items?")
    );
    let file = &turns[0].files[0];
    assert_eq!(
        (file.name.as_str(), file.bytes),
        ("stock.csv", table.len() as u64)
    );
    assert_eq!(file.text.as_deref(), Some(table.as_str()));
    assert_eq!(h.store.kept().len(), 1, "a sent file is kept");

    h.click("sent-file-0-0");
    let opened = |h: &Harness| h.window.read(|cx| h.view.read(cx).opened_file().cloned());
    assert_eq!(opened(&h), Some(file.blob.clone()));
    let view = h.view.clone();
    assert!(h.window.read(|cx| view.read(cx).detail(cx).is_some()));
    h.click("sent-file-0-0");
    assert_eq!(opened(&h), None);
}

#[ui::test]
fn files_can_go_alone_and_stay_with_a_new_version(cx: &mut TestAppContext) {
    let mut h = open(cx, "alone");
    let path = h.write("notes.md", "# Notes");
    h.add(vec![path]);
    h.host.script(ScriptedReply::text("Notes."));
    h.enter("");
    let sent = h.turns();
    assert_eq!((sent[0].prompt.as_str(), sent[0].files.len()), ("", 1));

    let view = h.view.clone();
    h.host.script(ScriptedReply::text("Again."));
    h.window
        .update(|_, cx| view.update(cx, |view, cx| view.regenerate(0, cx)));
    h.window.run_until_parked();
    h.host.finish();
    h.window.run_until_parked();
    assert_eq!(
        (h.turns()[0].reply(), h.turns()[0].files.len()),
        ("Again.".into(), 1)
    );

    h.host.script(ScriptedReply::text("Edited."));
    h.window
        .update(|_, cx| view.update(cx, |view, cx| view.edit(0, "Sum it up".into(), cx)));
    h.window.run_until_parked();
    h.host.finish();
    h.window.run_until_parked();
    let turn = h.turns().remove(0);
    assert_eq!(
        (turn.prompt.as_str(), turn.files),
        ("Sum it up", sent[0].files.clone())
    );
}

#[ui::test]
fn a_long_file_is_cut_to_the_models_room_and_says_so(cx: &mut TestAppContext) {
    let mut h = open(cx, "long");
    let log: String = (0..160_000)
        .map(|n| format!("{n:>7} an ordinary line of a log\n"))
        .collect();
    assert!(log.len() > 5 << 20);
    let path = h.write("server.log", &log);
    h.add(vec![path]);
    let cut = |h: &Harness| match h.states().remove(0).1 {
        FileState::Ready(Some(Cut::Lines { kept, of: 160_000 })) => kept,
        other => panic!("not cut: {other:?}"),
    };
    let local = cut(&h);
    let files = h.files();
    h.window
        .update(|_, cx| files.update(cx, |files, cx| files.set_budget(HOSTED_BUDGET, cx)));
    assert!(cut(&h) > local * 30, "a hosted model has room for more");
    h.window
        .update(|_, cx| files.update(cx, |files, cx| files.set_budget(LOCAL_BUDGET, cx)));
    h.host.script(ScriptedReply::text("Quiet."));
    h.enter("Anything odd?");
    let text = h.turns()[0].files[0].text.clone().expect("its text");
    assert!(text.chars().count() <= LOCAL_BUDGET);
    assert!(text.ends_with(&format!("[Only the first {local} of 160000 lines.]")));
}

#[ui::test]
fn twenty_files_at_once_and_one_taken_off_while_it_is_kept(cx: &mut TestAppContext) {
    let mut h = open(cx, "twenty");
    let paths: Vec<_> = (0..20)
        .map(|n| h.write(&format!("{n}.txt"), format!("file {n}")))
        .collect();
    h.store.hold();
    h.add(paths);
    assert!(
        h.states()
            .iter()
            .all(|(_, state)| *state == FileState::Reading)
    );
    // Enter does nothing while a file is being read.
    h.enter("All of these");
    assert!(h.turns().is_empty());

    // The first is on its way to the store: gone once it gets there.
    h.click("remove-1");
    h.store.release();
    h.window.run_until_parked();
    let states = h.states();
    assert_eq!(states.len(), 19);
    assert!(
        states.iter().all(|(_, state)| *state == READY),
        "{states:?}"
    );
    assert_eq!(states[0].0, "1.txt", "in the order they were added");
    assert_eq!(h.store.kept().len(), 19);
    // One that is ready goes at once.
    h.click("remove-2");
    assert_eq!(h.store.kept().len(), 18);
    h.host.script(ScriptedReply::text("Read."));
    h.enter("");
    let turn = h.turns().remove(0);
    assert_eq!(
        (turn.prompt.as_str(), turn.files.len()),
        ("All of these", 18)
    );
}

#[ui::test]
fn a_file_that_cannot_go_says_why_and_holds_nothing_up(cx: &mut TestAppContext) {
    let mut h = open(cx, "refused");
    let paths = vec![
        h.write("a.pdf", "%PDF-1.7"),
        h.write("b.png", "x"),
        h.write("empty.txt", ""),
        h.folder.clone(),
        h.write("fine.txt", "fine"),
    ];
    h.add(paths);
    let states: Vec<_> = h.states().into_iter().map(|(_, state)| state).collect();
    let refused = [
        Refusal::Pdf,
        Refusal::Picture,
        Refusal::Empty,
        Refusal::Folder,
    ];
    assert_eq!(states[..4], refused.map(FileState::Refused));
    assert_eq!(states[4], READY);
    assert!(h.shows("file-trouble-1") && h.shows("file-trouble-4"));
    assert!(!h.shows("file-trouble-5"));

    h.host.script(ScriptedReply::text("Fine."));
    h.enter("Look");
    assert_eq!(h.turns()[0].files.len(), 1);
    assert!(h.states().is_empty());
    assert!(!h.shows("file-trouble-1"));
}

#[ui::test]
fn a_file_that_failed_can_be_tried_again(cx: &mut TestAppContext) {
    let mut h = open(cx, "again");
    let path = h.write("a.txt", "a");
    h.store
        .refuse(HostError::new("disconnected", "Not connected."));
    h.add(vec![path, h.folder.join("gone.txt")]);
    let failed = |name: &str| (name.to_owned(), FileState::Failed);
    assert_eq!(h.states(), [failed("a.txt"), failed("gone.txt")]);
    // A message without it leaves it there.
    h.host.script(ScriptedReply::text("Hi."));
    h.enter("Hello");
    assert_eq!((h.turns()[0].files.len(), h.states().len()), (0, 2));
    let files = h.files();
    h.window.update(|_, cx| {
        files.update(cx, |files, cx| {
            files.retry(1, cx);
            files.remove(2, cx);
        })
    });
    h.window.run_until_parked();
    assert_eq!(h.states(), [("a.txt".into(), READY)]);
}

#[ui::test]
fn a_file_stuck_for_a_minute_fails_and_is_not_kept_after_all(cx: &mut TestAppContext) {
    let mut h = open(cx, "stuck");
    let paths = (0..20).map(|n| h.write(&format!("{n}.txt"), "a")).collect();
    h.store.hold();
    h.add(paths);
    h.window.executor().advance_clock(Duration::from_secs(59));
    assert_eq!(h.states()[0].1, FileState::Reading);
    h.window.executor().advance_clock(Duration::from_secs(2));
    h.window.run_until_parked();
    let all_failed = |h: &Harness| {
        let states = h.states();
        states.len() == 20 && states.iter().all(|(_, state)| *state == FileState::Failed)
    };
    assert!(all_failed(&h), "those waiting do not hold it a minute each");
    h.store.release();
    h.window.run_until_parked();
    assert!(all_failed(&h));
    assert!(h.store.kept().is_empty());
}

#[ui::test]
fn a_file_added_after_the_stuck_ones_has_its_own_minute(cx: &mut TestAppContext) {
    let mut h = open(cx, "after");
    let paths = (0..3).map(|n| h.write(&format!("{n}.txt"), "a")).collect();
    h.store.hold();
    h.add(paths);
    h.window.executor().advance_clock(Duration::from_secs(50));
    let files = h.files();
    h.window
        .update(|_, cx| files.update(cx, |files, cx| (1..4).for_each(|id| files.remove(id, cx))));
    let good = h.write("good.txt", "a");
    h.add(vec![good]);
    h.window.executor().advance_clock(Duration::from_secs(11));
    h.window.run_until_parked();
    assert_eq!(h.states(), [("good.txt".into(), FileState::Reading)]);
    h.store.release();
    h.window.run_until_parked();
    assert_eq!(h.states(), [("good.txt".into(), READY)]);
}

#[ui::test]
fn files_never_sent_go_with_the_view(cx: &mut TestAppContext) {
    let mut h = open(cx, "never");
    let path = h.write("a.txt", "a");
    h.add(vec![path]);
    assert_eq!(h.store.kept().len(), 1);
    let files = h.files().downgrade();
    h.window.update(|window, _| window.remove_window());
    let store = h.store.clone();
    drop(h);
    cx.update(|_| {});
    cx.run_until_parked();
    assert!(files.upgrade().is_none());
    assert!(store.kept().is_empty());
}

#[ui::test]
fn two_messages_sent_while_an_answer_is_on_its_way_go_as_one(cx: &mut TestAppContext) {
    let mut h = open(cx, "two");
    let ask = ScriptedTool::question("Which month?", &[("may", "May")]);
    h.host.script(ScriptedReply::text("").with_tool(ask));
    h.enter("Plan it");
    let long = "a line\n".repeat(2_000);
    let paths = vec![h.write("a.txt", &long), h.write("b.txt", &long)];
    let files = h.files();
    let view = h.view.clone();
    h.host.script(ScriptedReply::text("Read."));
    let mut prompts = Vec::new();
    for (path, words) in paths.into_iter().zip(["first", "second"]) {
        h.add(vec![path]);
        let take = |cx: &mut ui::App| files.update(cx, |files, cx| files.take(words.into(), cx));
        prompts.push(h.window.update(|_, cx| take(cx)));
    }
    // The second before the host has heard of the first.
    h.window.update(|_, cx| {
        for prompt in prompts {
            view.update(cx, |view, cx| view.send_prompt(prompt, cx));
        }
    });
    h.window.run_until_parked();
    h.host.finish();
    h.window.run_until_parked();
    let turns = h.turns();
    let sent: Vec<_> = turns[1..]
        .iter()
        .flat_map(|turn| turn.prompt.lines().map(str::to_owned))
        .collect();
    let files: Vec<_> = turns.iter().flat_map(|turn| turn.files.clone()).collect();
    assert_eq!(
        (sent, files.len()),
        (vec!["first".into(), "second".into()], 2)
    );
    let texts = files.iter().filter_map(|file| file.text.as_ref());
    let all: usize = texts.map(|text| text.chars().count()).sum();
    assert!(all <= LOCAL_BUDGET, "together they fit: {all}");
}

#[ui::test]
fn a_message_takes_fifty_files(cx: &mut TestAppContext) {
    let mut h = open(cx, "fifty");
    let long = "a line\n".repeat(2_000);
    let paths = (0..51)
        .map(|n| h.write(&format!("{n}.txt"), &long))
        .collect();
    h.add(paths);
    let states = h.states();
    assert_eq!(states[50].1, FileState::Refused(Refusal::TooMany));
    h.host.script(ScriptedReply::text("Read."));
    h.enter("");
    let files = h.turns().remove(0).files;
    let all = files.iter().filter_map(|file| file.text.as_ref());
    let all: usize = all.map(|text| text.chars().count()).sum();
    assert_eq!(files.len(), 50);
    assert!(all <= LOCAL_BUDGET, "{all}");
}

impl Harness {
    /// Close the view, and count the files still kept.
    fn close(mut self, cx: &mut TestAppContext) -> usize {
        self.window.update(|window, _| window.remove_window());
        let store = self.store.clone();
        drop(self);
        cx.update(|_| {});
        cx.run_until_parked();
        store.kept().len()
    }

    /// Send a file, and have the message refused with `code`, if any.
    fn send_file(&mut self, code: Option<&str>) {
        let path = self.write("a.txt", "a");
        self.add(vec![path]);
        self.refuse(code);
        self.enter("Look");
    }

    fn refuse(&self, code: Option<&str>) {
        if let Some(code) = code {
            let error = HostError::new(code, "No.");
            self.host.refuse_next_send(error);
        }
    }

    fn act(&mut self, act: impl FnOnce(&mut ConversationView, &mut Context<ConversationView>)) {
        let view = self.view.clone();
        self.window.update(|_, cx| view.update(cx, act));
        self.window.run_until_parked();
        self.host.finish();
        self.window.run_until_parked();
    }
}

#[ui::test]
fn the_files_of_a_refused_message_go_with_the_view_unless_it_may_have_been_taken(
    cx: &mut TestAppContext,
) {
    let codes = [("busy", 0), ("timed_out", 1), ("unexpected_reply", 1)];
    for (code, left) in codes {
        let mut h = open(cx, &format!("refused-{code}"));
        h.host.script(ScriptedReply::text("Hi."));
        h.enter("Hello");
        h.send_file(Some(code));
        assert_eq!(h.turns()[1].files.len(), 1, "it can be tried again");
        // Refused for certain now, but the first try may have been taken.
        h.refuse(Some("busy"));
        h.act(|view, cx| view.retry(cx));
        assert_eq!(h.close(cx), left, "{code}");
    }
    // Another message sent after it changes nothing.
    let mut h = open(cx, "refused-then-more");
    h.send_file(Some("busy"));
    h.host.script(ScriptedReply::text("Hi."));
    h.enter("Hello");
    assert_eq!(h.close(cx), 0);
}

#[ui::test]
fn a_reply_that_failed_keeps_its_files_when_trying_again_is_refused(cx: &mut TestAppContext) {
    let mut h = open(cx, "failed");
    h.host
        .script(ScriptedReply::text("One two three.").fail_after(1, "It broke."));
    h.send_file(None);
    assert!(matches!(h.turns()[0].state, TurnState::Failed(_)));
    h.refuse(Some("busy"));
    h.act(|view, cx| view.retry(cx));
    assert_eq!(h.close(cx), 1);
}

#[ui::test]
fn a_refused_new_version_leaves_the_files_of_the_first(cx: &mut TestAppContext) {
    let mut h = open(cx, "version");
    h.host.script(ScriptedReply::text("Read."));
    h.send_file(None);
    h.refuse(Some("model_unavailable"));
    h.act(|view, cx| view.regenerate(0, cx));
    assert!(matches!(h.turns()[0].state, TurnState::Rejected(_)));
    assert_eq!(h.close(cx), 1);
}

/// The content as a host gets it: the files first, then the words.
#[test]
fn a_message_is_its_files_then_its_words() {
    let mut prompt = conversation_model::Prompt::from("Hi");
    prompt.files.push(conversation_model::schema::Attachment {
        blob: conversation_model::schema::BlobId::new("b"),
        name: "a.txt".into(),
        media_type: "text/plain".into(),
        bytes: 1,
        text: Some("a".into()),
    });
    let blocks = prompt.blocks();
    assert!(matches!(
        &blocks[..],
        [Block::Attachment(_), Block::Text { .. }]
    ));
}
