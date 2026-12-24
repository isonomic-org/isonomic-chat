// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Projects: made, opened and deleted by the person, their chats begun in
//! them and moved, all of it there when Chat starts again.

extern crate ui as gpui;

use conversation_host::{ConversationHost, HostError, ScriptedHost, ScriptedReply, ScriptedTool};
use conversation_model::schema::Value;
use isonomic_chat::store::projects::{Project, ProjectChange};
use isonomic_chat::store::{MemoryStore, Store as _};
use isonomic_chat::{ChatShell, Route, copy, preset};
use std::rc::Rc;
use ui::test::TestWindowExt as _;
use ui::{
    AppContext as _, Bounds, Context, ElementId, Entity, SharedString, TestAppContext, Window,
    WindowBounds, WindowHandle, WindowOptions, base::Root, px, size,
};

struct Opened {
    host: ScriptedHost,
    store: Rc<MemoryStore>,
    window: WindowHandle<Root>,
    shell: Entity<ChatShell>,
}

impl Opened {
    fn new(cx: &mut TestAppContext) -> Self {
        cx.update(|cx| {
            ui::init(cx);
            isonomic_chat::init(cx);
        });
        Self::on(cx, &ScriptedHost::new(), &Rc::default())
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
            store: store.clone(),
            window,
            shell,
        };
        opened.act(cx, |_, window, _| window.activate_window());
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

    fn click(&self, cx: &mut TestAppContext, id: impl Into<ElementId>) {
        let id = id.into();
        cx.update_window(self.window.into(), |_, window, cx| window.click(id, cx))
            .expect("the window is open");
        self.settle(cx);
    }

    fn press(&self, cx: &mut TestAppContext, key: &str) {
        cx.update_window(self.window.into(), |_, window, cx| window.press(key, cx))
            .expect("the window is open");
        self.settle(cx);
    }

    fn type_in(&self, cx: &mut TestAppContext, text: &str) {
        cx.simulate_input(self.window.into(), text);
        self.settle(cx);
    }

    fn sees(&self, cx: &mut TestAppContext, id: impl Into<ElementId>) -> bool {
        let id = id.into();
        cx.update_window(self.window.into(), |_, window, _| {
            window.try_find(id).is_some()
        })
        .expect("the window is open")
    }

    /// Make a project as the person does, and give its id.
    fn make(&self, cx: &mut TestAppContext, name: &str) -> String {
        self.act(cx, |shell, _, cx| shell.open_projects(cx));
        self.act(cx, |shell, window, cx| shell.ask_new_project(window, cx));
        self.type_in(cx, name);
        self.click(cx, "project-ok");
        self.read(cx, |shell| {
            let made = shell.projects().last().expect("a project");
            assert_eq!(made.name, name);
            assert_eq!(shell.route(), &Route::Project(made.id.clone().into()));
            made.id.clone()
        })
    }

    /// Start a chat from the open project's page, and give its id.
    fn chat(&self, cx: &mut TestAppContext, text: &str) -> SharedString {
        self.type_in(cx, text);
        self.press(cx, "enter");
        self.read(cx, |shell| match shell.route() {
            Route::Session(id) => id.clone(),
            other => panic!("no chat opened: {other:?}"),
        })
    }

    fn read<R>(&self, cx: &mut TestAppContext, read: impl FnOnce(&ChatShell) -> R) -> R {
        self.shell.read_with(cx, |shell, _| read(shell))
    }

    fn inside(&self, cx: &mut TestAppContext, project: &str) -> Vec<String> {
        self.read(cx, |shell| {
            let chats = shell.chats_in(project);
            chats.iter().map(|chat| chat.title.to_string()).collect()
        })
    }

    fn kept(&self) -> Vec<Project> {
        futures::executor::block_on(self.store.projects().all()).expect("read")
    }
}

/// chat.projects
#[ui::test]
fn a_project_is_made_a_chat_begins_in_it_and_both_are_there_again(cx: &mut TestAppContext) {
    let chat = Opened::new(cx);
    chat.act(cx, |shell, _, cx| shell.open_projects(cx));
    assert!(chat.sees(cx, "project-first"), "the screen offers one");
    let id = chat.make(cx, "Acme launch");
    let begun = chat.chat(cx, "Plan the launch");
    assert!(begun.starts_with("ses_"), "{begun}");
    let asked = chat.host.created().pop().expect("a session").preset;
    assert_eq!(asked, preset::of_project(&id));
    assert_eq!(asked, format!("isonomic-chat-p-{}", &id[..12]));
    assert_eq!(chat.inside(cx, &id), ["Plan the launch"]);

    // One begun from home is in none, and runs Chat's usual preset.
    chat.act(cx, |shell, window, cx| shell.new_chat(window, cx));
    chat.chat(cx, "Something else");
    let asked = chat.host.created().pop().expect("a session").preset;
    assert_eq!(asked, isonomic_chat::PRESET);
    assert_eq!(chat.inside(cx, &id).len(), 1);

    let again = Opened::on(cx, &chat.host, &chat.store);
    again.read(cx, |shell| {
        let there = shell.chats_in(&id);
        let there: Vec<_> = there.iter().map(|chat| chat.id.clone()).collect();
        assert_eq!(there, std::slice::from_ref(&begun));
    });
    again.act(cx, |shell, _, cx| shell.open_projects(cx));
    again.click(
        cx,
        ElementId::from(SharedString::from(format!("project-{id}"))),
    );
    let row = SharedString::from(format!("project-chat-{begun}"));
    again.click(cx, ElementId::from(row));
    again.read(cx, |shell| {
        assert_eq!(shell.route(), &Route::Session(begun))
    });
}

#[ui::test]
fn a_name_is_needed_and_must_fit(cx: &mut TestAppContext) {
    let chat = Opened::new(cx);
    chat.act(cx, |shell, window, cx| shell.ask_new_project(window, cx));
    chat.click(cx, "project-ok");
    assert!(chat.sees(cx, "project-ok"), "still asked");
    chat.type_in(cx, &"n".repeat(preset::PROJECT_NAME_LIMIT + 1));
    chat.click(cx, "project-ok");
    assert!(chat.sees(cx, "project-ok"), "still asked");
    chat.press(cx, "backspace");
    chat.press(cx, "enter");
    assert_eq!(chat.kept().len(), 1);
}

/// chat.projects-instructions
#[ui::test]
fn its_instructions_are_written_in_a_dialog_and_kept(cx: &mut TestAppContext) {
    let chat = Opened::new(cx);
    let id = chat.make(cx, "Garden");
    chat.click(cx, "project-instructions-edit");
    chat.type_in(cx, "Answer in metric units.");
    chat.click(cx, "project-ok");
    assert_eq!(chat.kept()[0].instructions, "Answer in metric units.");
    assert!(!chat.sees(cx, "project-ok"));
    let again = Opened::on(cx, &chat.host, &chat.store);
    again.act(cx, |shell, _, cx| shell.open_project(&id, cx));
    again.read(cx, |shell| {
        assert_eq!(shell.projects()[0].instructions, "Answer in metric units.");
    });
}

/// chat.projects-list
#[ui::test]
fn the_list_is_searched_sorted_pinned_and_put_away(cx: &mut TestAppContext) {
    let chat = Opened::new(cx);
    let ids = ["Garden", "acme launch", "Taxes"].map(|name| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(2));
        std::thread::sleep(std::time::Duration::from_millis(2));
        chat.make(cx, name)
    });
    chat.act(cx, |shell, _, cx| shell.open_projects(cx));
    let shown = |cx: &mut TestAppContext, archived| {
        chat.shell.read_with(cx, |shell, cx| {
            let shown = shell.shown_projects(archived, cx);
            shown.iter().map(|p| p.name.clone()).collect::<Vec<_>>()
        })
    };
    assert_eq!(shown(cx, false), ["Taxes", "acme launch", "Garden"]);
    chat.act(cx, |shell, _, cx| shell.sort_projects(true, cx));
    assert_eq!(shown(cx, false), ["acme launch", "Garden", "Taxes"]);
    chat.act(cx, |shell, _, cx| {
        shell.change_project(&ids[2], ProjectChange::Pin(true), cx)
    });
    assert_eq!(shown(cx, false), ["Taxes", "acme launch", "Garden"]);

    chat.click(cx, "projects-search-field");
    chat.type_in(cx, "GAR");
    assert_eq!(shown(cx, false), ["Garden"]);
    chat.act(cx, |shell, window, cx| {
        let field = shell.projects_search().expect("the field").clone();
        field.update(cx, |field, cx| field.set_value("", window, cx));
        shell.change_project(&ids[0], ProjectChange::Archive(true), cx);
    });
    assert_eq!(shown(cx, false), ["Taxes", "acme launch"]);
    assert_eq!(shown(cx, true), ["Garden"]);
    let card = ElementId::from(SharedString::from(format!("project-{}", ids[0])));
    assert!(!chat.sees(cx, card.clone()));
    chat.click(cx, "projects-archived");
    chat.click(cx, card);
    chat.click(cx, "project-restore");
    assert_eq!(shown(cx, true), [""; 0]);
    let archived: Vec<_> = chat.kept().iter().map(|p| p.archived).collect();
    assert_eq!(archived, [false; 3]);
}

/// chat.projects-move
#[ui::test]
fn a_chat_is_moved_in_and_out_and_keeps_its_instructions(cx: &mut TestAppContext) {
    let chat = Opened::new(cx);
    let (one, two) = (chat.make(cx, "One"), chat.make(cx, "Two"));
    let begun = chat.chat(cx, "Hello");
    let placed = |chat: &Opened| {
        let chats = futures::executor::block_on(chat.store.projects().chats());
        chats.expect("read").into_iter().next()
    };
    assert_eq!(placed(&chat), Some((begun.to_string(), two.clone())));
    let to = |cx: &mut TestAppContext, project: Option<&str>| {
        chat.act(cx, |shell, window, cx| {
            shell.move_chat(&begun, project, window, cx)
        });
    };
    to(cx, Some(&one));
    assert_eq!(chat.inside(cx, &one), ["Hello"]);
    assert_eq!(placed(&chat), Some((begun.to_string(), one.clone())));
    to(cx, Some("gone"));
    assert_eq!(chat.inside(cx, &one), ["Hello"], "there is no such project");
    to(cx, None);
    assert_eq!(placed(&chat), None);
    assert_eq!(chat.host.created().len(), 1, "it is the same session");
}

/// Moved before the host named its session, it is kept where it was moved.
#[ui::test]
fn a_chat_moved_at_once_is_kept_where_it_was_moved(cx: &mut TestAppContext) {
    let chat = Opened::new(cx);
    let (one, two) = (chat.make(cx, "One"), chat.make(cx, "Two"));
    chat.type_in(cx, "Hello");
    cx.update_window(chat.window.into(), |_, window, cx| {
        window.press("enter", cx);
    })
    .expect("the window is open");
    cx.update_window(chat.window.into(), |_, window, cx| {
        chat.shell.update(cx, |shell, cx| {
            let Route::Session(local) = shell.route().clone() else {
                panic!("no chat opened");
            };
            assert!(local.starts_with("new-"), "{local}");
            shell.move_chat(&local, Some(&one), window, cx);
        });
    })
    .expect("the window is open");
    chat.settle(cx);
    let again = Opened::on(cx, &chat.host, &chat.store);
    assert_eq!(again.inside(cx, &one).len(), 1);
    assert_eq!(again.inside(cx, &two).len(), 0);
}

/// chat.projects-delete
#[ui::test]
fn deleting_one_keeps_its_chats_unless_the_person_says_otherwise(cx: &mut TestAppContext) {
    let chat = Opened::new(cx);
    let one = chat.make(cx, "One");
    let first = chat.chat(cx, "First");
    let ask = |cx: &mut TestAppContext, id: &str| {
        chat.act(cx, |shell, _, cx| shell.open_project(id, cx));
        chat.act(cx, |shell, window, cx| {
            shell.confirm_delete_project(id, window, cx)
        });
    };
    ask(cx, &one);
    chat.press(cx, "escape");
    assert_eq!(chat.kept().len(), 1, "nothing without a yes");
    ask(cx, &one);
    chat.click(cx, "ok");
    assert!(chat.kept().is_empty());
    chat.read(cx, |shell| {
        assert_eq!(shell.route(), &Route::Projects);
        assert_eq!(shell.sessions().len(), 1);
    });

    let two = chat.make(cx, "Two");
    chat.chat(cx, "Second");
    ask(cx, &two);
    let choice = ElementId::Integer(1);
    chat.click(cx, choice);
    chat.click(cx, "ok");
    assert!(chat.kept().is_empty());
    let left = |chat: &Opened, cx: &mut TestAppContext| {
        chat.read(cx, |shell| {
            let left = shell.sessions().iter();
            left.map(|s| s.id.clone()).collect::<Vec<_>>()
        })
    };
    assert_eq!(left(&chat, cx), std::slice::from_ref(&first));
    let again = Opened::on(cx, &chat.host, &chat.store);
    assert_eq!(left(&again, cx), [first]);
}

#[ui::test]
fn what_could_not_be_kept_is_taken_back_and_said(cx: &mut TestAppContext) {
    let chat = Opened::new(cx);
    let id = chat.make(cx, "One");
    let kept = chat.store.memory_projects();
    kept.refuse(Some("the disk is full"));
    chat.act(cx, |shell, _, cx| {
        shell.change_project(&id, ProjectChange::Delete, cx);
        shell.make_project("Two", "", cx);
    });
    chat.read(cx, |shell| {
        assert!(shell.projects().is_empty());
        let said = shell.save_error().map(SharedString::to_string);
        assert_eq!(said.as_deref(), Some("the disk is full"));
    });
    kept.refuse(None);
    chat.act(cx, |shell, _, cx| shell.open_projects(cx));
    chat.read(cx, |shell| assert_eq!(shell.projects().len(), 1));
}

/// The engine's database comes up after the engine: the projects are read
/// again until they are there.
#[ui::test]
fn projects_are_read_again_until_they_can_be(cx: &mut TestAppContext) {
    let first = Opened::new(cx);
    first.make(cx, "One");
    let kept = first.store.memory_projects();
    kept.fail(HostError::new("internal", "starting"));
    let chat = Opened::on(cx, &first.host, &first.store);
    chat.read(cx, |shell| assert!(shell.projects().is_empty()));
    kept.refuse(None);
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(9));
    chat.settle(cx);
    chat.read(cx, |shell| assert_eq!(shell.projects().len(), 1));
}

/// chat.projects-artifacts: a chat reads what another chat in its project
/// made, and only while both are in it.
#[ui::test]
fn chats_in_one_project_share_what_they_made(cx: &mut TestAppContext) {
    let chat = Opened::new(cx);
    let one = chat.make(cx, "One");
    let input = |fields: &[(&str, &str)]| {
        let fields = fields
            .iter()
            .map(|(name, value)| (*name, Value::from(*value)));
        Value::object(fields)
    };
    let made = input(&[
        ("title", "Notes"),
        ("kind", "document"),
        ("content", "Bring the red tent"),
    ]);
    let script = |tool: &str, input: Value| {
        let call = ScriptedTool::ask_tool(tool, input);
        chat.host
            .script(ScriptedReply::text("Done.").with_tool(call));
    };
    script("make_artifact", made);
    let first = chat.chat(cx, "Make notes");
    let last = |cx: &mut TestAppContext, id: &SharedString| {
        let view = chat.read(cx, |shell| shell.thread(id).cloned().expect("open"));
        view.read_with(cx, |view, _| {
            let thread = view.thread();
            let turn = thread.turns().last().expect("a turn");
            turn.tools.last().expect("a call").clone()
        })
    };
    let call = last(cx, &first);
    let id = conversation_host::kept::Made::read(&call).expect("made").id;

    let read = input(&[("id", &id)]);
    script("read_artifact", read.clone());
    chat.act(cx, |shell, _, cx| shell.open_project(&one, cx));
    let second = chat.chat(cx, "Read them");
    let call = last(cx, &second);
    assert!(
        format!("{call:?}").contains("Bring the red tent"),
        "{call:?}"
    );

    chat.act(cx, |shell, window, cx| {
        shell.move_chat(&first, None, window, cx)
    });
    script("read_artifact", read);
    let view = chat.read(cx, |shell| shell.thread(&second).cloned().expect("open"));
    chat.act(cx, |_, _, cx| {
        view.update(cx, |view, cx| view.send("Again".into(), cx))
    });
    let call = last(cx, &second);
    assert!(
        !format!("{call:?}").contains("Bring the red tent"),
        "{call:?}"
    );
}

#[test]
fn what_a_project_tells_is_its_name_line_and_instructions() {
    let base = "id = \"chat\"\n[[prompt]]\nid = \"base\"\ntext = \"You are Isonomic.\"\n";
    let project = |id: &str, instructions: &str| Project {
        id: format!("{id:0>32}"),
        name: "Acme \"launch\"".into(),
        about: "Everything for February.".into(),
        instructions: instructions.into(),
        ..Project::default()
    };
    let away = Project {
        archived: true,
        ..project("3", "")
    };
    let long = "字".repeat(1_300);
    let all = [project("1", "Answer in French."), project("2", &long), away];
    let made = preset::derive(base, "Be brief.", &all).expect("derived");
    let asked: Vec<_> = made
        .iter()
        .map(|d| (d.asked_as.clone(), d.hosted))
        .collect();
    let [one, two] = [0, 1].map(|n| Some(preset::of_project(&all[n].id)));
    let pair = |of: &Option<String>| [(of.clone(), false), (of.clone(), true)];
    assert_eq!(asked, [pair(&None), pair(&one), pair(&two)].concat());
    assert_eq!(made[2].id, one.clone().expect("an id"));
    assert_eq!(made[3].id, format!("{}-h", one.expect("an id")));

    let section = |draft: usize| {
        let text: toml_edit::DocumentMut = made[draft].text.parse().expect("toml");
        let sections = text["prompt"].as_array_of_tables().expect("sections");
        let ids: Vec<_> = sections
            .iter()
            .map(|s| s["id"].as_str().unwrap_or(""))
            .collect();
        let last = sections.iter().last().expect("one");
        (
            ids.join(" "),
            last["text"].as_str().unwrap_or("").to_owned(),
        )
    };
    assert_eq!(section(0).0, "base artifacts person");
    let (ids, told) = section(2);
    assert_eq!(ids, "base artifacts person project");
    assert!(told.contains("Acme \"launch\"") && told.contains("Everything for February."));
    assert!(told.ends_with("Answer in French."));
    // A local model reads what fits, a hosted one all of it.
    let (local, hosted) = (section(4).1, section(5).1);
    assert!(preset::tokens(&local) <= preset::LOCAL_PROJECT);
    assert!(hosted.starts_with(&local) && hosted.ends_with(&long));
    assert!(preset::local_reads_all(&all[0]) && !preset::local_reads_all(&all[1]));
    assert_eq!(
        copy::projects::moved("One"),
        "Moved to One. New instructions apply to new chats here."
    );
}
