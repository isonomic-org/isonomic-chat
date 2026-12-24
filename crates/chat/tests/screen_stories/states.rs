// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The screens the stories open, each in one state: what the host holds
//! before Chat opens, and what the person did to get there.

use conversation_host::{
    ConversationHost as _, HostError, NewSession, ScriptedHost, ScriptedReply, ScriptedTool,
};
use conversation_model::schema::SessionEvent;
use conversation_model::{Availability, ModelCatalog, ModelOption};
use isonomic_chat::store::projects::ProjectChange;
use isonomic_chat::{Route, SettingsPage};
use ui::test::TestWindowExt as _;
use ui::{ElementId, SharedString};

use crate::asks;
use crate::files;
use crate::parts;
use crate::scene::Scene;
use crate::scenes;

/// What stands behind the window.
pub enum World {
    /// The example chats, with no host.
    Demo,
    /// A scripted host, prepared by this.
    Live(fn(&ScriptedHost)),
    /// A recorded log.
    Log(fn() -> Vec<SessionEvent>),
}

pub struct State {
    pub id: String,
    pub world: World,
    pub setup: Box<dyn Fn(&mut Scene) + Send + Sync>,
    /// What is open over the rest of the screen, if anything is.
    pub within: Option<&'static str>,
    /// What is over the rest where the window has no room for it beside.
    pub sheet: Option<&'static str>,
    /// Too long to go all the way through at every size.
    pub long: bool,
}

pub fn state(
    id: impl Into<String>,
    world: World,
    setup: impl Fn(&mut Scene) + Send + Sync + 'static,
) -> State {
    State {
        id: id.into(),
        world,
        setup: Box::new(setup),
        within: None,
        sheet: None,
        long: false,
    }
}

impl State {
    fn within(self, id: &'static str) -> Self {
        Self {
            within: Some(id),
            ..self
        }
    }

    fn or_sheet(self) -> Self {
        Self {
            sheet: Some("drawer-content"),
            ..self
        }
    }

    fn long(self) -> Self {
        Self { long: true, ..self }
    }
}

fn nothing(_: &ScriptedHost) {}

fn as_it_opens(_: &mut Scene) {}

pub fn all() -> Vec<State> {
    let mut all = home();
    all.extend(rail());
    all.extend(thread());
    all.extend(over());
    all.extend(settings());
    all.extend(projects());
    all.extend(parts::all());
    all
}

fn home() -> Vec<State> {
    use World::{Demo, Live};
    vec![
        state("home.empty", Live(scenes::models), as_it_opens),
        state("home.examples", Demo, as_it_opens),
        state("home.draft", Live(scenes::models), |scene| {
            draft(scene, "Explain how keys work, in plain terms.")
        }),
        state("home.long_draft", Live(scenes::models), |scene| {
            draft(scene, &LONG.repeat(12))
        }),
        state("home.sidebar_closed", Demo, |scene| {
            scene.shell(|shell, _, cx| shell.set_sidebar_open(false, cx))
        }),
        state("home.no_model", Live(scenes::install), as_it_opens),
        state("home.model_downloading", Live(downloading), as_it_opens),
        state("home.engine_away", Live(away), as_it_opens),
    ]
}

fn rail() -> Vec<State> {
    use World::{Demo, Live};
    vec![
        state("rail.empty", Live(nothing), open_rail),
        state("rail.one", Live(|host| chats(host, 1)), open_rail),
        state("rail.pinned", Demo, open_rail),
        state("rail.thousand", Live(|host| chats(host, 1_000)), open_rail).long(),
        state("rail.marks", Live(asks), |scene| {
            // The first waits for the person, the second has a new reply.
            for at in [0, 1, 2] {
                open_chat(scene, at);
            }
            open_rail(scene);
        }),
        state("rail.archived", Live(|host| chats(host, 3)), |scene| {
            archive(scene, 1);
            open_rail(scene);
        }),
        state("archived.list", Live(|host| chats(host, 60)), |scene| {
            archive(scene, 55);
            scene.shell(|shell, _, cx| shell.open_archived(cx));
        }),
        state("archived.empty", Live(nothing), |scene| {
            scene.shell(|shell, _, cx| shell.open_archived(cx))
        }),
        state("artifacts.list", Live(nothing), scenes::artifacts),
        state("artifacts.open", Live(nothing), scenes::artifacts_open).or_sheet(),
        state("artifacts.trash", Live(nothing), scenes::artifacts_trash),
        state("artifacts.empty", Live(nothing), |scene| {
            scene.shell(|shell, _, cx| shell.open_artifacts(cx))
        }),
        state("rail.row_menu", Demo, |scene| {
            open_rail(scene);
            click(scene, SharedString::from("chat-row-menu-s2"));
        }),
    ]
}

fn thread() -> Vec<State> {
    use World::{Demo, Live, Log};
    vec![
        state("thread.empty", Demo, |scene| {
            scene.shell(|shell, window, cx| shell.open_session("s2".into(), window, cx))
        }),
        state("thread.short", Live(nothing), scenes::earlier_reply),
        state("thread.long", Log(long_log), |scene| {
            scene.shell(|shell, window, cx| {
                let first = shell.sessions()[0].id.clone();
                shell.open_session(first, window, cx)
            })
        })
        .long(),
        state("thread.thinking", Live(nothing), scenes::thinking),
        state("thread.streaming", Live(nothing), scenes::streaming),
        state("thread.stopped", Live(nothing), scenes::thread),
        state("thread.failed", Live(nothing), scenes::failed),
        state("thread.too_long", Live(nothing), scenes::errors),
        state("thread.versions", Live(nothing), scenes::versions),
        state("thread.editing", Live(nothing), scenes::editing),
        state("thread.read_only", Demo, scenes::transcript),
        state("thread.long_draft", Live(nothing), |scene| {
            scenes::markdown(scene);
            scene.shell(|shell, window, cx| {
                let Route::Session(id) = shell.route().clone() else {
                    return;
                };
                let thread = shell.thread(&id).cloned().expect("a conversation");
                thread.update(cx, |thread, cx| thread.focus_composer(window, cx));
            });
            scene.type_in(&LONG.repeat(4));
        }),
        state("thread.second_pane", Demo, |scene| {
            scene.shell(|shell, window, cx| {
                shell.open_session("s2".into(), window, cx);
                shell.set_second_pane_open(true, cx);
            })
        }),
        state("thread.artifact", Live(nothing), scenes::artifact).or_sheet(),
        state(
            "thread.artifact_editing",
            Live(nothing),
            scenes::artifact_editing,
        )
        .or_sheet(),
        state(
            "thread.artifact_changed",
            Live(nothing),
            scenes::artifact_changed,
        )
        .or_sheet(),
        state("thread.artifact_table", Live(nothing), |scene| {
            let text = "Item,Cost,Paid by\n".to_owned() + &"Hall hire,300,The club\n".repeat(40);
            scenes::made(scene, "table", "Costs of the launch", &text);
        })
        .or_sheet(),
        state("thread.files", Live(nothing), files::sent),
        state("thread.file_open", Live(nothing), |scene| {
            files::sent(scene);
            files::open(scene);
        })
        .or_sheet(),
        state("thread.waiting", Live(nothing), files::waiting),
        state("thread.answer_refused", Live(nothing), asks::refused),
        state(
            "thread.approval_refused",
            Live(nothing),
            asks::approval_refused,
        ),
        state("composer.attachments", Live(nothing), files::attached),
        state("thread.rename", Demo, |scene| {
            scene.shell(|shell, window, cx| {
                shell.open_session("s2".into(), window, cx);
                shell.begin_rename(window, cx);
            })
        }),
        state("thread.title_menu", Demo, |scene| {
            scene.shell(|shell, window, cx| shell.open_session("s2".into(), window, cx));
            click(scene, "chat-title-menu");
        }),
    ]
}

/// What opens over a screen.
fn over() -> Vec<State> {
    use World::{Demo, Live};
    let search = |scene: &mut Scene| {
        scene.shell(|shell, window, cx| shell.open_search(window, cx));
        scene.frame();
    };
    vec![
        state("search.recent", Demo, search).within("search-palette"),
        state("search.results", Demo, move |scene| {
            search(scene);
            scene.type_in("quantum");
        })
        .within("search-palette"),
        state("search.no_match", Demo, move |scene| {
            search(scene);
            scene.type_in("zzzz");
        })
        .within("search-palette"),
        state("search.words", Live(nothing), scenes::search::words).within("search-palette"),
        state("search.reading", Live(nothing), scenes::search::reading).within("search-palette"),
        state("find.results", Live(nothing), scenes::search::find),
        state("find.none", Live(nothing), scenes::search::find_none),
        state("model_picker.open", Live(scenes::models), |scene| {
            click(scene, (ElementId::from("model-picker"), "trigger"))
        }),
        state("confirm.delete_chat", Demo, |scene| {
            scene.shell(|shell, window, cx| {
                shell.open_session("s2".into(), window, cx);
                shell.confirm_delete(&"s2".into(), window, cx);
            })
        })
        .within("dialog"),
        state("confirm.delete_all", Demo, scenes::delete_all_confirm).within("dialog"),
    ]
}

fn settings() -> Vec<State> {
    use World::{Demo, Live};
    vec![
        state(
            "settings.general",
            Live(scenes::models),
            scenes::general_settings,
        ),
        state("settings.chats", Demo, scenes::settings_chats),
        state("settings.inference", Demo, |scene| {
            scene.shell(|shell, _, cx| shell.open_settings_page(SettingsPage::Inference, cx))
        }),
        state("settings.inference_form", Demo, scenes::inference_form),
        state(
            "settings.inference_platform",
            Demo,
            scenes::inference_platform,
        ),
        state(
            "settings.inference_not_offered",
            Live(nothing),
            scenes::settings_not_offered,
        ),
    ]
}

fn projects() -> Vec<State> {
    use World::{Demo, Live};
    let open = |scene: &mut Scene| scene.shell(|shell, _, cx| shell.open_projects(cx));
    vec![
        state("projects.list", Demo, open),
        state("projects.empty", Live(nothing), open),
        state("projects.cards", Live(nothing), |scene| {
            some_projects(scene);
            scene.shell(|shell, _, cx| shell.open_projects(cx));
            scene.frame();
            click(scene, "projects-archived");
        }),
        state("projects.page", Live(nothing), |scene| {
            some_projects(scene);
        }),
        state("projects.files", Live(nothing), |scene| {
            let id = some_projects(scene);
            files::kept(scene, &id);
        }),
        state("projects.page_archived", Live(nothing), |scene| {
            let id = some_projects(scene);
            let away = ProjectChange::Archive(true);
            scene.shell(|shell, _, cx| shell.change_project(&id, away, cx));
        }),
        state("projects.new", Live(nothing), |scene| {
            scene.shell(|shell, window, cx| shell.ask_new_project(window, cx));
            scene.frame();
            click(scene, "project-ok");
        })
        .within("dialog"),
        state("projects.instructions", Live(nothing), |scene| {
            let id = some_projects(scene);
            scene.shell(|shell, window, cx| shell.ask_instructions(&id, window, cx));
        })
        .within("dialog"),
        state("projects.delete", Live(nothing), |scene| {
            let id = some_projects(scene);
            scene.shell(|shell, window, cx| shell.confirm_delete_project(&id, window, cx));
        })
        .within("dialog"),
        state("projects.new_worker", Demo, scenes::new_worker),
        state("projects.question", Demo, scenes::worker_question),
        state("projects.thread", Demo, scenes::coordinator_thread),
    ]
}

/// Three projects, one put away and one with a chat, whose page is open.
fn some_projects(scene: &mut Scene) -> String {
    let about = "Everything for the launch in February, and what is left to settle";
    let mut make = |name: &str, about: &str| {
        scene.shell(|shell, _, cx| shell.make_project(name, about, cx));
        scene.settle();
        let mut id = String::new();
        scene.shell(|shell, _, _| id.clone_from(&shell.projects().last().expect("made").id));
        id
    };
    let away = make("Taxes", "");
    make("Garden", "What to plant, and when");
    let id = make("Acme launch in three countries", about);
    let told = "Answer in metric units. ".repeat(50);
    scene.shell(|shell, _, cx| {
        shell.change_project(&away, ProjectChange::Archive(true), cx);
        shell.change_project(&id, ProjectChange::Pin(true), cx);
        shell.change_project(&id, ProjectChange::Instruct(told), cx);
    });
    scene.settle();
    scene.frame();
    scene.type_in("Plan the launch");
    let sent = scene
        .cx
        .update_window(scene.handle, |_, window, cx| window.press("enter", cx));
    sent.expect("the window is open");
    scene.settle();
    scene.shell(|shell, _, cx| shell.open_project(&id, cx));
    id
}

const LONG: &str = "Compare the three plans we looked at last week, line by line, and say \
    which one costs least over two years once the move itself is counted. ";

fn draft(scene: &mut Scene, text: &str) {
    scene.shell(|shell, window, cx| shell.set_draft(text, window, cx))
}

/// Open the sidebar, which a small window opens without.
fn open_rail(scene: &mut Scene) {
    scene.shell(|shell, _, cx| shell.set_sidebar_open(true, cx));
    scene.frame();
}

/// Archive the first of the chats, this many.
fn archive(scene: &mut Scene, count: usize) {
    scene.settle();
    for _ in 0..count {
        scene.shell(|shell, window, cx| {
            let id = shell.sessions()[0].id.clone();
            shell.archive_session(&id, window, cx);
        });
    }
    scene.settle();
}

/// Three chats, and replies for the first two opened: a question, and words.
fn asks(host: &ScriptedHost) {
    chats(host, 3);
    let ask = ScriptedTool::question("Which month?", &[("may", "May"), ("june", "June")]);
    host.script(ScriptedReply::text("").with_tool(ask));
    host.script(ScriptedReply::text("It is all in the plan."));
}

/// Open a chat, and send in it unless it is the last.
fn open_chat(scene: &mut Scene, at: usize) {
    scene.settle();
    scene.shell(|shell, window, cx| {
        let id = shell.sessions()[at].id.clone();
        shell.open_session(id.clone(), window, cx);
        if at < 2 {
            let thread = shell.thread(&id).expect("it is open").clone();
            thread.update(cx, |thread, cx| thread.send("When is it?".into(), cx));
        }
    });
}

/// Press what has this id, when the screen has it at this size.
fn click(scene: &mut Scene, id: impl Into<ElementId>) {
    let id = id.into();
    scene
        .cx
        .update_window(scene.handle, |_, window, cx| {
            window.render_frame(cx);
            window.click(id, cx);
        })
        .expect("the window is open");
    scene.settle();
}

fn chats(host: &ScriptedHost, count: usize) {
    for n in 1..=count {
        let new = NewSession {
            preset: "chat".into(),
            title: Some(format!(
                "Chat {n} about the plan for the autumn and what is left"
            )),
            ..Default::default()
        };
        futures::executor::block_on(host.create(new)).expect("a chat");
    }
}

fn downloading(host: &ScriptedHost) {
    let model = ModelOption {
        id: "medium".into(),
        name: "Medium".into(),
        remote: false,
        availability: Availability::Downloading,
    };
    host.set_models(ModelCatalog::new(vec![model], Some("medium".into())));
}

fn away(host: &ScriptedHost) {
    host.refuse_list(HostError::new(
        "disconnected",
        "Not connected to the engine.",
    ));
    host.script(ScriptedReply::text("Sure."));
}

/// The longest recorded session, of more than 10,000 events.
fn long_log() -> Vec<SessionEvent> {
    let all = harness_testkit::fixtures::all().into_iter();
    let longest = all.max_by_key(|fixture| fixture.events.len());
    longest.expect("the recorded sessions").events
}
