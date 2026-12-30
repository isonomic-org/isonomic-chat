// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The files of a project: kept on its page, carried by the first message
//! of its chats, read by the model when it needs one, and let go with it.

extern crate ui as gpui;

use conversation_host::{
    ConversationHost, HostError, MemoryFiles, ScriptedHost, ScriptedReply, ScriptedTool,
};
use conversation_model::schema::{Attachment, BlobId, SessionId, Value};
use conversation_model::{Availability, ModelCatalog, ModelOption, Prompt, Turn, TurnState};
use isonomic_chat::store::MemoryStore;
use isonomic_chat::store::projects::ProjectChange;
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
    blobs: MemoryFiles,
    store: Rc<MemoryStore>,
}
impl Opened {
    fn new(cx: &mut TestAppContext, host: &ScriptedHost) -> Self {
        cx.update(|cx| {
            ui::init(cx);
            isonomic_chat::init(cx);
        });
        Self::on(cx, host, &Rc::default(), MemoryFiles::new())
    }

    /// Chat in a window of its own, on what another may have kept.
    fn on(
        cx: &mut TestAppContext,
        host: &ScriptedHost,
        store: &Rc<MemoryStore>,
        blobs: MemoryFiles,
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
            (window.downcast::<Root>().expect("a root view"), shell)
        });
        let opened = Self {
            host: host.clone(),
            window,
            shell,
            blobs,
            store: store.clone(),
        };
        let files = Rc::new(opened.blobs.clone());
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

    /// A project, whose page is open.
    fn project(&self, cx: &mut TestAppContext) -> String {
        self.act(cx, |shell, _, cx| shell.make_project("Acme", "", cx));
        self.act(cx, |shell, _, _| shell.projects()[0].id.clone())
    }

    fn add(&self, cx: &mut TestAppContext, project: &str, paths: Vec<PathBuf>) {
        self.act(cx, |shell, _, cx| {
            let adding = shell.adding_files(project, cx).expect("Chat keeps files");
            adding.update(cx, |files, cx| files.add(paths, cx));
        });
    }

    fn names(&self, cx: &mut TestAppContext, project: &str) -> Vec<String> {
        self.act(cx, |shell, _, _| {
            let files = shell.project_files(project).iter();
            files.map(|file| file.name.clone()).collect()
        })
    }

    /// Start a chat in the project whose page is open.
    fn begin(&self, cx: &mut TestAppContext, project: &str) -> Turn {
        self.act(cx, |shell, _, cx| shell.open_project(project, cx));
        self.enter(cx, "What is in them?");
        self.turns(cx).remove(0)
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

/// A folder of its own for each test, with a file in it for each text.
fn folder(name: &str, files: &[(&str, &str)]) -> Vec<PathBuf> {
    let folder = std::env::temp_dir().join(format!("project-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the folder is made");
    let write = |(name, text): &(&str, &str)| {
        std::fs::write(folder.join(name), text).expect("the file is written");
        folder.join(name)
    };
    files.iter().map(write).collect()
}

fn models(host: &ScriptedHost) {
    let option = |id: &str, remote| ModelOption {
        id: id.into(),
        name: id.into(),
        remote,
        availability: Availability::Installed,
    };
    let models = vec![option("near", false), option("far", true)];
    host.set_models(ModelCatalog::new(models, None));
}

fn input(fields: &[(&str, &str)]) -> Value {
    Value::object(
        fields
            .iter()
            .map(|(key, value)| (*key, Value::from(*value))),
    )
}

#[ui::test]
fn a_local_chat_knows_the_names_and_reads_one_when_asked(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    models(&host);
    let h = Opened::new(cx, &host);
    h.act(cx, |shell, _, cx| shell.pick_model("near".into(), cx));
    let project = h.project(cx);
    let paths = folder(
        "local",
        &[("plan.md", "Ship on Friday"), ("old.pdf", "%PDF-1.7")],
    );
    h.add(cx, &project, paths.clone());
    h.add(cx, &project, paths[..1].to_vec());
    assert_eq!(h.names(cx, &project), ["plan.md", "plan (2).md"]);

    let call = ScriptedTool::ask_tool("read_project_file", input(&[("name", "Plan.md")]));
    h.host
        .script(ScriptedReply::text("Friday.").with_tool(call));
    let turn = h.begin(cx, &project);
    assert_eq!(turn.files.len(), 1, "{:?}", turn.files);
    assert_eq!(turn.files[0].name, "Files in Acme");
    let text = turn.files[0].text.as_deref().expect("its text");
    assert!(
        text.contains("- plan.md (1 KB of text)\n- plan (2).md"),
        "{text}"
    );
    assert!(!text.contains("Friday"), "{text}");
    let read = &turn.tools[0].output;
    assert_eq!(read, "plan.md\n\nShip on Friday");

    // Only the first message carries them.
    h.enter(cx, "And then?");
    assert!(h.turns(cx)[1].files.is_empty());
}

#[ui::test]
fn a_hosted_chat_begins_with_the_texts_that_fit(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    models(&host);
    let h = Opened::new(cx, &host);
    h.act(cx, |shell, _, cx| shell.pick_model("far".into(), cx));
    let project = h.project(cx);
    let long = "a line of a long log\n".repeat(11_000);
    let files = [
        ("one.log", long.as_str()),
        ("two.log", long.as_str()),
        ("note.txt", "Ship on Friday"),
    ];
    for path in folder("hosted", &files) {
        h.add(cx, &project, vec![path]);
    }
    let turn = h.begin(cx, &project);
    let text = turn.files[0].text.as_deref().expect("its text");
    assert!(text.contains("===== one.log ====="));
    assert!(!text.contains("===== two.log ====="), "it does not fit");
    assert!(text.ends_with("===== note.txt =====\nShip on Friday\n"));
}

#[ui::test]
fn a_file_taken_out_and_a_project_deleted_let_the_bytes_go(cx: &mut TestAppContext) {
    let h = Opened::new(cx, &ScriptedHost::new());
    let project = h.project(cx);
    let paths = folder("gone", &[("a.txt", "a"), ("b.txt", "b"), ("c.txt", "c")]);
    h.add(cx, &project, paths);
    assert_eq!(h.blobs.kept().len(), 3);

    // Another window has them, and takes one out.
    let other = Opened::on(cx, &h.host, &h.store, h.blobs.clone());
    other.act(cx, |shell, _, cx| shell.open_project(&project, cx));
    assert_eq!(other.names(cx, &project), ["a.txt", "b.txt", "c.txt"]);
    other.act(cx, |shell, _, cx| {
        let first = shell.project_files(&project)[0].file.clone();
        shell.remove_project_file(&project, &first, cx);
    });
    assert_eq!(h.blobs.kept().len(), 2);
    h.act(cx, |shell, _, cx| shell.open_project(&project, cx));
    assert_eq!(h.names(cx, &project), ["b.txt", "c.txt"]);

    h.act(cx, |shell, _, cx| {
        shell.change_project(&project, ProjectChange::Delete, cx)
    });
    assert!(h.blobs.kept().is_empty());
}

#[ui::test]
fn a_file_that_cannot_be_kept_says_so_and_is_let_go(cx: &mut TestAppContext) {
    let h = Opened::new(cx, &ScriptedHost::new());
    let project = h.project(cx);
    let library = h.store.memory_projects();
    library
        .library()
        .fail(Some(HostError::new("sql_error", "Full.")));
    h.add(cx, &project, folder("full", &[("a.txt", "a")]));
    let said = h.act(cx, |shell, _, _| shell.save_error().cloned());
    assert_eq!(said.as_deref(), Some("Full."));
    assert!(h.blobs.kept().is_empty());

    library.library().fail(None);
    h.act(cx, |shell, _, cx| shell.open_project(&project, cx));
    assert!(h.names(cx, &project).is_empty());
}

#[ui::test]
fn a_chat_never_goes_without_its_projects_files_unsaid(cx: &mut TestAppContext) {
    let h = Opened::new(cx, &ScriptedHost::new());
    let project = h.project(cx);
    h.add(cx, &project, folder("away", &[("a.txt", "a")]));
    let library = h.store.memory_projects();
    let away = HostError::new("disconnected", "Not connected.");
    library.library().fail(Some(away));
    let turn = h.begin(cx, &project);
    assert!(
        matches!(turn.state, TurnState::Rejected(_)),
        "{:?}",
        turn.state
    );
    assert!(h.host.sessions().is_empty(), "nothing was sent");

    library.library().fail(None);
    // The next try carries them, and a refused one leaves nothing behind.
    let retry = |cx: &mut TestAppContext| {
        h.act(cx, |shell, _, cx| {
            let Route::Session(id) = shell.route().clone() else {
                panic!("no chat is open");
            };
            let thread = shell.thread(&id).cloned().expect("the open chat");
            thread.update(cx, |thread, cx| thread.retry(cx));
        });
    };
    h.host.refuse_next_send(HostError::new("busy", "Busy."));
    retry(cx);
    assert_eq!(h.blobs.kept().len(), 1, "only the project's own");
    retry(cx);
    let turns = h.turns(cx);
    assert_eq!((turns.len(), turns[0].files.len()), (1, 1));
    assert_eq!(h.blobs.kept().len(), 2);
}

#[ui::test]
fn sixty_files_at_once_are_kept(cx: &mut TestAppContext) {
    let h = Opened::new(cx, &ScriptedHost::new());
    let project = h.project(cx);
    let names: Vec<String> = (0..60).map(|n| format!("{n}.txt")).collect();
    let files: Vec<_> = names.iter().map(|name| (name.as_str(), "a")).collect();
    h.add(cx, &project, folder("sixty", &files));
    assert_eq!(h.names(cx, &project).len(), 60);
}

#[ui::test]
fn one_name_kept_by_two_windows_is_two_files(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    models(&host);
    let h = Opened::new(cx, &host);
    h.act(cx, |shell, _, cx| shell.pick_model("near".into(), cx));
    let project = h.project(cx);
    let other = Opened::on(cx, &h.host, &h.store, h.blobs.clone());
    other.act(cx, |shell, _, cx| shell.open_project(&project, cx));
    // Its letters are written in parts, as some systems keep names.
    let name = "re\u{301}sume\u{301}.txt";
    h.add(cx, &project, folder("first", &[(name, "one")]));
    other.add(cx, &project, folder("second", &[(name, "two")]));
    let asked = input(&[("name", "R\u{e9}sum\u{e9} (2).txt")]);
    let call = ScriptedTool::ask_tool("read_project_file", asked);
    h.host.script(ScriptedReply::text("Two.").with_tool(call));
    let turn = h.begin(cx, &project);
    assert!(
        turn.tools[0].output.ends_with("\n\ntwo"),
        "{:?}",
        turn.tools[0]
    );
}

/// Try the first message of the only chat again.
fn retry(h: &Opened, cx: &mut TestAppContext) -> Turn {
    h.act(cx, |shell, _, cx| {
        let id = shell.sessions()[0].id.clone();
        let thread = shell.thread(&id).cloned().expect("the open chat");
        thread.update(cx, |thread, cx| thread.retry(cx));
    });
    h.turns(cx).remove(0)
}

fn move_to(h: &Opened, cx: &mut TestAppContext, project: Option<&str>) {
    h.act(cx, |shell, window, cx| {
        let id = shell.sessions()[0].id.clone();
        shell.move_chat(&id, project, window, cx)
    });
}

#[ui::test]
fn a_chat_moved_before_it_began_carries_what_its_project_keeps(cx: &mut TestAppContext) {
    for back in [false, true] {
        let host = ScriptedHost::new();
        models(&host);
        let h = Opened::new(cx, &host);
        let project = h.project(cx);
        h.add(cx, &project, folder("moved", &[("secret.txt", "SECRET")]));
        h.host.refuse_next_send(HostError::new("busy", "Busy."));
        h.begin(cx, &project);
        // Another model for new chats is not this one's.
        h.act(cx, |shell, _, cx| shell.pick_model("far".into(), cx));
        move_to(&h, cx, None);
        if back {
            move_to(&h, cx, Some(&project));
        }
        let turn = retry(&h, cx);
        assert_eq!(turn.files.len(), usize::from(back));
        for file in &turn.files {
            let text = file.text.as_deref().unwrap_or_default();
            assert!(!text.contains("SECRET"), "only names: {text}");
        }
    }
}

#[ui::test]
fn a_chat_moved_while_it_begins_takes_no_files_along(cx: &mut TestAppContext) {
    let h = Opened::new(cx, &ScriptedHost::new());
    let project = h.project(cx);
    h.add(cx, &project, folder("moving", &[("secret.txt", "a")]));
    h.blobs.hold();
    h.begin(cx, &project);
    move_to(&h, cx, None);
    h.blobs.release();
    h.settle(cx);
    let turn = h.turns(cx).remove(0);
    assert_eq!((&turn.state, turn.files.len()), (&TurnState::Done, 0));
    // What was made for the project it left is let go.
    assert_eq!(h.blobs.kept().len(), 1);
}

#[ui::test]
fn an_edited_first_message_carries_the_files_once(cx: &mut TestAppContext) {
    let h = Opened::new(cx, &ScriptedHost::new());
    let project = h.project(cx);
    h.add(cx, &project, folder("edited", &[("a.txt", "a")]));
    // The host has the message, and its answer came too late.
    h.host
        .refuse_next_send(HostError::new("timed_out", "Late."));
    h.begin(cx, &project);
    let last = |cx: &mut TestAppContext| h.turns(cx).pop().expect("a turn");
    let id = h.act(cx, |shell, _, _| shell.sessions()[0].id.clone());
    let carried = Prompt {
        text: "What is in them?".to_owned(),
        files: vec![Attachment {
            blob: BlobId::new("taken"),
            name: "Files in Acme".to_owned(),
            media_type: "text/plain".to_owned(),
            bytes: 1,
            text: Some("a".to_owned()),
        }],
    };
    let taken = h
        .host
        .send(&SessionId::new(id.to_string()), carried.blocks());
    futures::executor::block_on(taken).expect("the host takes it");
    h.settle(cx);
    assert_eq!(last(cx).files.len(), 1);
    h.host.script(ScriptedReply::text("More."));
    h.act(cx, |shell, window, cx| {
        let thread = shell.thread(&id).cloned().expect("the open chat");
        thread.update(cx, |thread, cx| {
            thread.begin_edit(1, window, cx);
            let field = thread.edit_field().expect("the edit field is open");
            field.update(cx, |field, cx| field.set_value("Say more.", window, cx));
            thread.save_edit(window, cx);
        });
    });
    let edited = last(cx);
    let state = (&*edited.prompt, &edited.state, edited.files.len());
    assert_eq!(state, ("Say more.", &TurnState::Done, 1));
}

#[ui::test]
fn a_chat_in_no_project_is_told_its_attachments_are_all_it_has(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    models(&host);
    let h = Opened::new(cx, &host);
    let asked = input(&[("name", "ids.csv"), ("from_line", "4901")]);
    let call = ScriptedTool::ask_tool("read_project_file", asked);
    h.host.script(ScriptedReply::text("No.").with_tool(call));
    h.act(cx, |shell, window, cx| shell.new_chat(window, cx));
    h.enter(cx, "What is the last id?");
    let told = &h.turns(cx)[0].tools[0].output;
    assert!(told.contains("in no project"), "{told}");
    assert!(
        told.contains("the rest of a cut one cannot be read"),
        "{told}"
    );
}

#[path = "project_files/routing.rs"]
mod routing;
