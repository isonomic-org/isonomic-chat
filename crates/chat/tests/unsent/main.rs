// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the person wrote and did not send: messages that wait for a reply
//! to end, and drafts, kept through a restart.

extern crate ui as gpui;

mod faults;

use conversation_host::{ConversationHost, HostError, MemoryFiles, ScriptedHost, ScriptedReply};
use conversation_model::TurnState;
use conversation_model::schema::SessionId;
use isonomic_chat::store::{MemoryStore, Store as _};
use isonomic_chat::{ChatShell, Route};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;
use ui::test::TestWindowExt as _;
use ui::{
    AppContext as _, Bounds, Context, Entity, SharedString, TestAppContext, Window, WindowBounds,
    WindowHandle, WindowOptions, base::Root, px, size,
};

#[derive(Clone)]
struct Opened {
    host: ScriptedHost,
    store: Rc<MemoryStore>,
    files: MemoryFiles,
    window: WindowHandle<Root>,
    shell: Entity<ChatShell>,
}

impl Opened {
    fn new(cx: &mut TestAppContext) -> Self {
        cx.update(|cx| {
            ui::init(cx);
            isonomic_chat::init(cx);
        });
        Self::on(
            cx,
            &ScriptedHost::new(),
            &Rc::default(),
            &MemoryFiles::new(),
        )
    }

    /// Chat in a window of its own, on what another may have kept.
    fn on(
        cx: &mut TestAppContext,
        host: &ScriptedHost,
        store: &Rc<MemoryStore>,
        files: &MemoryFiles,
    ) -> Self {
        let shared: Rc<dyn ConversationHost> = Rc::new(host.clone());
        let backend = isonomic_chat::Backend {
            host: shared,
            store: store.clone(),
            install_model: None,
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Default::default(),
                size: size(px(1_280.), px(900.)),
            })),
            ..Default::default()
        };
        let (window, shell) = cx.update(|cx| {
            let (window, shell) = ui::open_window(options, cx, |window, cx| {
                cx.new(|cx| ChatShell::new(Some(backend), window, cx))
            })
            .expect("open the test window");
            let root = window.downcast::<Root>().expect("a root view");
            shell.update(cx, |shell, cx| shell.set_files(Rc::new(files.clone()), cx));
            (root, shell)
        });
        let opened = Self {
            host: host.clone(),
            store: store.clone(),
            files: files.clone(),
            window,
            shell,
        };
        opened.act(cx, |shell, window, cx| {
            window.activate_window();
            shell.new_chat(window, cx);
        });
        opened
    }

    /// Another window on the same engine and store.
    fn again(&self, cx: &mut TestAppContext) -> Self {
        Self::on(cx, &self.host, &self.store, &self.files)
    }

    fn act<R>(
        &self,
        cx: &mut TestAppContext,
        act: impl FnOnce(&mut ChatShell, &mut Window, &mut Context<ChatShell>) -> R,
    ) -> R {
        let shell = self.shell.clone();
        let done = cx.update_window(self.window.into(), |_, window, cx| {
            shell.update(cx, |shell, cx| act(shell, window, cx))
        });
        self.settle(cx);
        done.expect("the window is open")
    }

    /// Let everything asked for end, and draw. No reply goes on.
    fn settle(&self, cx: &mut TestAppContext) {
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update_window(self.window.into(), |_, window, cx| window.render_frame(cx))
                .expect("the window is open");
        }
    }

    /// Let the open reply end.
    fn finish(&self, cx: &mut TestAppContext) {
        self.host.finish();
        self.settle(cx);
    }

    fn pass(&self, cx: &mut TestAppContext, ms: u64) {
        cx.executor().advance_clock(Duration::from_millis(ms));
        self.settle(cx);
    }

    fn write(&self, cx: &mut TestAppContext, words: &str) {
        cx.simulate_input(self.window.into(), words);
        self.settle(cx);
    }

    fn enter(&self, cx: &mut TestAppContext, words: &str) {
        self.host.script(ScriptedReply::text("One two three."));
        self.write(cx, words);
        cx.simulate_keystrokes(self.window.into(), "enter");
        self.settle(cx);
    }

    /// Press a button of the waiting message at `at`.
    fn press(&self, cx: &mut TestAppContext, button: &str, at: usize) {
        let id = self.waiting(cx)[at].0.clone();
        let id = SharedString::from(format!("{button}-queued-{id}"));
        cx.update_window(self.window.into(), |_, window, cx| window.click(id, cx))
            .expect("the window is open");
        self.settle(cx);
    }

    fn chat(&self, cx: &mut TestAppContext) -> SharedString {
        self.shell.read_with(cx, |shell, _| match shell.route() {
            Route::Session(id) => id.clone(),
            _ => panic!("no chat is open"),
        })
    }

    fn open(&self, cx: &mut TestAppContext, chat: &SharedString) {
        self.act(cx, |shell, window, cx| {
            shell.open_session(chat.clone(), window, cx)
        });
    }

    fn waiting(&self, cx: &mut TestAppContext) -> Vec<(String, String)> {
        let chat = self.chat(cx);
        self.shell.read_with(cx, |shell, cx| {
            let thread = shell.thread(&chat).expect("the open chat").read(cx);
            let waiting = thread.waiting().iter();
            waiting
                .map(|m| (m.id.clone(), m.prompt.text.clone()))
                .collect()
        })
    }

    fn words(&self, cx: &mut TestAppContext) -> Vec<String> {
        let waiting = self.waiting(cx).into_iter();
        waiting.map(|(_, text)| text).collect()
    }

    fn typed(&self, cx: &mut TestAppContext) -> String {
        let chat = self.chat(cx);
        self.shell.read_with(cx, |shell, cx| {
            let thread = shell.thread(&chat).expect("the open chat").read(cx);
            thread.composer_text(cx).to_string()
        })
    }

    fn sent(&self, cx: &mut TestAppContext) -> Vec<(String, TurnState)> {
        let chat = self.chat(cx);
        self.shell.read_with(cx, |shell, cx| {
            let thread = shell.thread(&chat).expect("the open chat").read(cx);
            let turns = thread.thread();
            let turns = turns.turns().iter();
            turns.map(|t| (t.prompt.clone(), t.state.clone())).collect()
        })
    }

    fn prompts(&self, cx: &mut TestAppContext) -> Vec<String> {
        self.sent(cx)
            .into_iter()
            .map(|(prompt, _)| prompt)
            .collect()
    }

    fn home(&self, cx: &mut TestAppContext) -> String {
        self.shell
            .read_with(cx, |shell, cx| shell.draft(cx).to_string())
    }

    /// Add a file to the composer on screen.
    fn add(&self, cx: &mut TestAppContext, name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("unsent-{}-{name}", std::process::id()));
        std::fs::write(&path, "a line\n").expect("the file is written");
        let files = self.shell.read_with(cx, |shell, cx| shell.files(cx));
        let files = files.expect("Chat keeps files");
        let paths = vec![path.clone()];
        cx.update(|cx| files.update(cx, |files, cx| files.add(paths, cx)));
        self.settle(cx);
        path
    }

    fn attached(&self, cx: &mut TestAppContext) -> usize {
        let files = self.shell.read_with(cx, |shell, cx| shell.files(cx));
        cx.update(|cx| files.expect("files").read(cx).files().len())
    }
}

#[ui::test]
fn messages_wait_and_go_in_order_and_one_taken_out_never_goes(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.enter(cx, "One");
    for words in ["Two", "Three", "Four", "Five"] {
        h.enter(cx, words);
    }
    assert_eq!(h.words(cx), ["Two", "Three", "Four", "Five"]);
    assert_eq!(h.prompts(cx), ["One"]);
    h.press(cx, "remove", 1);
    assert_eq!(h.words(cx), ["Two", "Four", "Five"]);
    h.finish(cx);
    assert_eq!(h.prompts(cx), ["One", "Two"]);
    assert_eq!(h.words(cx), ["Four", "Five"]);
    h.finish(cx);
    h.finish(cx);
    h.finish(cx);
    assert_eq!(h.prompts(cx), ["One", "Two", "Four", "Five"]);
    assert!(h.words(cx).is_empty());
    let kept = h.store.unsent().waiting(&h.chat(cx));
    assert_eq!(futures::executor::block_on(kept), Ok(Vec::new()));
}

#[ui::test]
fn after_a_stop_they_wait_for_the_person(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.enter(cx, "One");
    h.enter(cx, "Two");
    h.enter(cx, "Three");
    h.write(cx, "");
    cx.simulate_keystrokes(h.window.into(), "escape");
    h.settle(cx);
    assert_eq!(h.sent(cx), [("One".to_owned(), TurnState::Stopped)]);
    assert_eq!(h.words(cx), ["Two", "Three"]);
    // One is sent now, before the other; then the other goes by itself.
    h.press(cx, "send", 1);
    assert_eq!(h.prompts(cx), ["One", "Three"]);
    h.finish(cx);
    assert_eq!(h.prompts(cx), ["One", "Three", "Two"]);
}

#[ui::test]
fn send_now_stops_the_reply_first(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.enter(cx, "One");
    h.enter(cx, "Two");
    h.enter(cx, "Three");
    h.press(cx, "send", 1);
    let sent = h.sent(cx);
    assert_eq!(sent[0], ("One".to_owned(), TurnState::Stopped));
    assert_eq!((sent[1].0.as_str(), sent.len()), ("Three", 2));
    assert_eq!(h.words(cx), ["Two"]);
}

#[ui::test]
fn one_is_edited_with_its_file(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.enter(cx, "One");
    let path = h.add(cx, "edited.txt");
    h.enter(cx, "Two");
    assert_eq!((h.attached(cx), h.files.kept().len()), (0, 1));
    h.press(cx, "edit", 0);
    assert_eq!((h.typed(cx).as_str(), h.attached(cx)), ("Two", 1));
    assert!(h.words(cx).is_empty());
    // Waiting again, then taken out for good: its file goes too.
    h.enter(cx, "");
    h.press(cx, "remove", 0);
    assert!(h.files.kept().is_empty());
    let _ = std::fs::remove_file(path);
}

#[ui::test]
fn they_wait_through_a_restart(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.enter(cx, "One");
    h.enter(cx, "Two");
    h.enter(cx, "Three");
    let chat = h.chat(cx);
    // Another window was sending the first when it went away.
    let first = h.waiting(cx)[0].0.clone();
    let taken = h.store.unsent().take(&first);
    assert_eq!(futures::executor::block_on(taken), Ok(true));
    let next = h.again(cx);
    next.open(cx, &chat);
    h.store.memory_unsent().lose_sight();
    next.pass(cx, 61_500);
    assert_eq!(next.words(cx), ["Two", "Three"]);
    // Nobody knows whether the first went: it goes only when asked to.
    next.finish(cx);
    next.finish(cx);
    assert_eq!(next.prompts(cx), ["One", "Three"]);
    assert_eq!(next.words(cx), ["Two"]);
    next.press(cx, "send", 0);
    assert_eq!(next.prompts(cx), ["One", "Three", "Two"]);
}

#[ui::test]
fn two_windows_send_each_once(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.enter(cx, "One");
    let chat = h.chat(cx);
    let other = h.again(cx);
    other.open(cx, &chat);
    h.enter(cx, "Two");
    h.enter(cx, "Three");
    for _ in 0..3 {
        h.host.finish();
        h.settle(cx);
        other.settle(cx);
    }
    assert_eq!(h.prompts(cx), ["One", "Two", "Three"]);
    let events = h.host.events(&SessionId::new(chat.to_string()));
    let events = format!("{events:?}");
    assert_eq!(events.matches("\"Two\"").count(), 1, "{events}");
    assert_eq!(other.prompts(cx), ["One", "Two", "Three"]);
    assert!(other.words(cx).is_empty());
}

#[ui::test]
fn one_that_cannot_be_kept_goes_back_to_the_composer(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.enter(cx, "One");
    let away = HostError::new("sql_error", "Away.");
    h.store.memory_unsent().fail(Some(away));
    h.enter(cx, "Two");
    assert!(h.words(cx).is_empty());
    assert_eq!(h.typed(cx), "Two");
    h.finish(cx);
    assert_eq!(h.prompts(cx), ["One"]);
}

#[ui::test]
fn a_draft_and_its_file_are_back_after_a_restart(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.write(cx, "At home");
    h.pass(cx, 600);
    let next = h.again(cx);
    assert_eq!(next.home(cx), "At home");
    next.enter(cx, "");
    next.finish(cx);
    let chat = next.chat(cx);
    let path = next.add(cx, "draft.txt");
    next.write(cx, "In the chat");
    next.pass(cx, 600);

    let last = next.again(cx);
    assert_eq!(last.home(cx), "", "it was sent");
    last.open(cx, &chat);
    assert_eq!(last.prompts(cx), ["At home"]);
    assert_eq!(last.typed(cx), "In the chat");
    assert_eq!(last.attached(cx), 1);
    last.enter(cx, "");
    let texts = last.shell.read_with(cx, |shell, cx| {
        let thread = shell.thread(&chat).expect("the chat").read(cx);
        let turns = thread.thread();
        let files = turns.turns()[1].files.iter();
        files.map(|file| file.text.clone()).collect::<Vec<_>>()
    });
    assert_eq!(texts, [Some("a line\n".to_owned())]);
    last.pass(cx, 600);
    let kept = h.store.unsent().draft(&chat);
    assert_eq!(futures::executor::block_on(kept), Ok(None));
    let _ = std::fs::remove_file(path);
}

/// CH05.3: stopped right after Enter, the words are not also a draft.
#[ui::test]
fn a_sent_message_is_no_draft_even_right_after(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.write(cx, "At home");
    h.pass(cx, 600);
    h.enter(cx, "");
    let kept = h.store.unsent().draft("home");
    assert_eq!(futures::executor::block_on(kept), Ok(None), "no wait first");
    assert_eq!(h.again(cx).home(cx), "");
}

#[ui::test]
fn nothing_kept_is_written_over_while_it_cannot_be_read(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.write(cx, "Before");
    h.pass(cx, 600);
    let away = HostError::new("internal", "the database is not available");
    h.store.memory_unsent().fail(Some(away));
    let next = h.again(cx);
    next.write(cx, "After");
    next.pass(cx, 600);
    h.store.memory_unsent().fail(None);
    next.pass(cx, 2_000);
    next.pass(cx, 2_000);
    assert_eq!(next.home(cx), "Before\nAfter");
}

#[ui::test]
fn a_deleted_chat_takes_its_words_and_files_along(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.enter(cx, "One");
    let one = h.add(cx, "waits.txt");
    h.enter(cx, "Two");
    let two = h.add(cx, "drafted.txt");
    h.write(cx, "Three");
    h.pass(cx, 600);
    let chat = h.chat(cx);
    assert_eq!(h.files.kept().len(), 2);
    h.act(cx, |shell, window, cx| {
        shell.delete_session(&chat, window, cx)
    });
    h.pass(cx, 600);
    assert!(h.files.kept().is_empty(), "{:?}", h.files.kept());
    let unsent = h.store.unsent();
    let left = futures::executor::block_on(unsent.waiting(&chat));
    assert_eq!(left, Ok(Vec::new()));
    let left = futures::executor::block_on(unsent.draft(&chat));
    assert_eq!(left, Ok(None));
    for path in [one, two] {
        let _ = std::fs::remove_file(path);
    }
}

/// #213: a message that waited comes into view when it goes, as one sent
/// at once does.
#[ui::test]
fn one_that_waited_comes_into_view_when_it_goes(cx: &mut TestAppContext) {
    let h = Opened::new(cx);
    h.host
        .script(ScriptedReply::text("A line.\n\n".repeat(120)));
    h.write(cx, "One");
    cx.simulate_keystrokes(h.window.into(), "enter");
    h.settle(cx);
    h.enter(cx, "Two");
    assert_eq!(h.words(cx), ["Two"]);
    h.host.pump(100);
    h.settle(cx);
    let chat = h.chat(cx);
    let thread = h
        .shell
        .read_with(cx, |shell, _| shell.thread(&chat).cloned());
    let thread = thread.expect("the open chat");
    thread.update(cx, |view, cx| view.scroll_to_row(0, cx));
    h.settle(cx);
    let up = |cx: &mut TestAppContext| thread.read_with(cx, |view, cx| view.is_scrolled_up(cx));
    assert!(up(cx), "read from the start");
    assert_eq!(h.prompts(cx), ["One"], "the first still writes");
    h.finish(cx);
    assert_eq!(h.prompts(cx), ["One", "Two"]);
    assert!(!up(cx), "the one that waited is in sight");
}
