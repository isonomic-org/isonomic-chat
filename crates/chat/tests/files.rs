// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Files in messages, in Chat: from home and from a project's page into a
//! new chat, and more of them for a hosted model.

extern crate ui as gpui;

use conversation_host::files::{HOSTED_BUDGET, LOCAL_BUDGET};
use conversation_host::{ConversationHost, MemoryFiles, ScriptedHost, ScriptedReply};
use conversation_model::{Availability, ModelCatalog, ModelOption, Turn};
use conversation_ui::Attachments;
use isonomic_chat::store::MemoryStore;
use isonomic_chat::{ChatShell, Route};
use std::path::PathBuf;
use std::rc::Rc;
use ui::test::TestWindowExt as _;
use ui::{
    AppContext as _, Bounds, Context, Entity, TestAppContext, Window, WindowBounds, WindowHandle,
    WindowOptions, base::Root, px, size,
};

struct Opened {
    host: ScriptedHost,
    window: WindowHandle<Root>,
    shell: Entity<ChatShell>,
    store: MemoryFiles,
}

impl Opened {
    fn new(cx: &mut TestAppContext, host: &ScriptedHost) -> Self {
        cx.update(|cx| {
            ui::init(cx);
            isonomic_chat::init(cx);
        });
        Self::on(cx, host, &Rc::default())
    }

    /// Chat in a window of its own, on what another may have kept.
    fn on(cx: &mut TestAppContext, host: &ScriptedHost, store: &Rc<MemoryStore>) -> Self {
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
            (window.downcast::<Root>().expect("a root view"), shell)
        });
        let opened = Self {
            host: host.clone(),
            window,
            shell,
            store: MemoryFiles::new(),
        };
        let files = Rc::new(opened.store.clone());
        opened.act(cx, |shell, window, cx| {
            window.activate_window();
            shell.set_files(files, cx);
        });
        opened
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

    /// Let everything asked for end, and draw.
    fn settle(&self, cx: &mut TestAppContext) {
        for _ in 0..4 {
            cx.run_until_parked();
            self.host.finish();
            cx.update_window(self.window.into(), |_, window, cx| window.render_frame(cx))
                .expect("the window is open");
        }
    }

    fn add(&self, cx: &mut TestAppContext, files: &Entity<Attachments>, path: PathBuf) {
        cx.update(|cx| files.update(cx, |files, cx| files.add(vec![path], cx)));
        self.settle(cx);
    }

    fn enter(&self, cx: &mut TestAppContext, words: &str) {
        self.host.script(ScriptedReply::text("Read."));
        cx.simulate_input(self.window.into(), words);
        cx.simulate_keystrokes(self.window.into(), "enter");
        self.settle(cx);
    }

    fn turns(&self, cx: &mut TestAppContext) -> Vec<Turn> {
        self.shell.read_with(cx, |shell, cx| {
            let Route::Session(id) = shell.route() else {
                panic!("no chat is open");
            };
            let thread = shell.thread(id).expect("the open chat");
            thread.read(cx).thread().turns().to_vec()
        })
    }
}

/// A file of its own for each test.
fn log(name: &str, lines: usize) -> PathBuf {
    let path = std::env::temp_dir().join(format!("{}-{name}", std::process::id()));
    let text: String = (0..lines)
        .map(|n| format!("{n:>7} a line of a log\n"))
        .collect();
    std::fs::write(&path, text).expect("the file is written");
    path
}

#[ui::test]
fn a_file_from_home_starts_a_chat_and_the_next_one_goes_from_there(cx: &mut TestAppContext) {
    let h = Opened::new(cx, &ScriptedHost::new());
    h.act(cx, |shell, window, cx| shell.new_chat(window, cx));
    let path = log("home.log", 3);
    let home = h
        .shell
        .read_with(cx, |shell, cx| shell.files(cx))
        .expect("files");
    h.add(cx, &home, path.clone());
    // Alone, it names the chat.
    h.enter(cx, "");
    let turns = h.turns(cx);
    assert_eq!((turns[0].prompt.as_str(), turns[0].files.len()), ("", 1));
    let title = h
        .shell
        .read_with(cx, |shell, _| shell.sessions()[0].title.clone());
    assert!(title.contains("home.log"), "{title}");

    let chat = h
        .shell
        .read_with(cx, |shell, cx| shell.files(cx))
        .expect("files");
    assert_ne!(chat.entity_id(), home.entity_id());
    h.add(cx, &chat, path.clone());
    h.enter(cx, "And this one?");
    let turns = h.turns(cx);
    assert_eq!((turns.len(), turns[1].files.len()), (2, 1));
    assert_eq!(h.store.kept().len(), 2);
    let _ = std::fs::remove_file(path);
}

#[ui::test]
fn a_hosted_model_is_sent_more_of_a_long_file(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let option = |id: &str, remote| ModelOption {
        id: id.into(),
        name: id.into(),
        remote,
        availability: Availability::Installed,
    };
    host.set_models(ModelCatalog::new(
        vec![option("near", false), option("far", true)],
        None,
    ));
    let h = Opened::new(cx, &host);
    let path = log("long.log", 20_000);
    let mut sent = |model: &str| {
        h.act(cx, |shell, window, cx| {
            shell.pick_model(model.into(), cx);
            shell.new_chat(window, cx);
        });
        let files = h
            .shell
            .read_with(cx, |shell, cx| shell.files(cx))
            .expect("files");
        h.add(cx, &files, path.clone());
        h.enter(cx, "What happened?");
        let text = h.turns(cx)[0].files[0].text.clone().expect("its text");
        text.chars().count()
    };
    let (near, far) = (sent("near"), sent("far"));
    assert!(
        (LOCAL_BUDGET - 100..=LOCAL_BUDGET).contains(&near),
        "{near}"
    );
    assert!(
        (HOSTED_BUDGET - 100..=HOSTED_BUDGET).contains(&far),
        "{far}"
    );
    let _ = std::fs::remove_file(path);
}
