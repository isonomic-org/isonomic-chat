// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Search over everything Chat has, the words said in the chats too, and
//! Find in the open chat.

extern crate ui as gpui;

#[path = "support/run.rs"]
#[allow(dead_code)]
mod run;

use conversation_host::found::{TextStore as _, words};
use conversation_host::{HostError, ScriptedHost, ScriptedReply, ScriptedTool};
use conversation_model::schema::Value;
use futures::executor::block_on;
use isonomic_chat::Route;
use isonomic_chat::store::MemoryStore;
use run::Run;
use std::rc::Rc;
use std::time::Duration;
use ui::test::{TestQueryExt as _, TestWindowExt as _};
use ui::{AppContext as _, SharedString, TestAppContext};

const MOD: &str = if cfg!(target_os = "macos") {
    "cmd"
} else {
    "ctrl"
};

/// Let the words be read, which waits a moment.
fn read(cx: &mut TestAppContext) {
    for _ in 0..8 {
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
    }
}

/// Send `prompt` as a new chat titled `title`, answered with `reply`.
fn chat(run: &Run, cx: &mut TestAppContext, title: &str, prompt: &str, reply: &str) {
    run.act(cx, |window, cx| window.press(&format!("{MOD}-shift-o"), cx));
    let reply = ScriptedReply::text(reply).with_title(title);
    run.host.script(reply);
    run.ask(cx, prompt);
    run.answered(cx);
}

fn go_on(run: &Run, cx: &mut TestAppContext, reply: &str) {
    run.host.script(ScriptedReply::text(reply));
    run.ask(cx, "Go on");
    run.answered(cx);
}

fn start(cx: &mut TestAppContext) -> (Run, ScriptedHost, Rc<MemoryStore>) {
    let (host, store) = run::setup(cx);
    let run = Run::start(cx, &host, &store);
    chat(
        &run,
        cx,
        "Garden",
        "What grows here?",
        "Tomatoes.\n\nAnd *basil* by the wall.",
    );
    for _ in 0..12 {
        go_on(&run, cx, &"Water them well. ".repeat(40));
    }
    chat(&run, cx, "Trip", "Where to?", "Lisbon, in spring.");
    read(cx);
    (run, host, store)
}

/// Open search and type.
fn search(run: &Run, cx: &mut TestAppContext, typed: &str) {
    run.act(cx, |window, cx| window.press(&format!("{MOD}-shift-k"), cx));
    run.act(cx, |window, cx| window.input(typed, cx));
}

/// The rows, by id, with what each says.
fn rows(run: &Run, cx: &mut TestAppContext) -> Vec<(String, String)> {
    cx.update_window(run.window.into(), |_, window, cx| {
        window.render_frame(cx);
        let all = window.elements().into_iter().filter_map(|element| {
            let id = element.path().last()?.to_string();
            let id = id.strip_prefix("command-")?;
            let meta = id.ends_with("-meta");
            let label = element.label().unwrap_or_default().to_string();
            (!meta).then(|| (id.to_owned(), label))
        });
        all.collect()
    })
    .expect("the window is open")
}

fn id_of(run: &Run, cx: &mut TestAppContext, title: &str) -> SharedString {
    run.shell.read_with(cx, |shell, _| {
        let mut chats = shell.sessions().iter().chain(shell.archived());
        chats
            .find(|chat| chat.title == title)
            .expect("listed")
            .id
            .clone()
    })
}

/// chat.search-words, chat.search-turn
#[ui::test]
fn a_word_said_long_ago_opens_its_chat_at_the_turn(cx: &mut TestAppContext) {
    let (run, _, _) = start(cx);
    let garden = id_of(&run, cx, "Garden");
    search(&run, cx, "BASIL wall");
    let found = rows(&run, cx);
    assert_eq!(
        found[0],
        (
            garden.to_string(),
            "Garden: And *basil* by the wall.".into()
        )
    );
    assert_eq!(found[1].0, "action:ask");
    assert_eq!(found.len(), 2);
    run.act(cx, |window, cx| window.press("enter", cx));
    run.shell.read_with(cx, |shell, cx| {
        assert_eq!(shell.route(), &Route::Session(garden.clone()));
        let thread = shell.thread(&garden).expect("open").read(cx);
        assert_eq!(thread.marked_turn(), Some(0));
    });
    // The keyboard is in the message box.
    run.act(cx, |window, cx| window.input("Thanks", cx));
    let draft = run.shell.read_with(cx, |shell, cx| {
        shell
            .thread(&garden)
            .expect("open")
            .read(cx)
            .composer_text(cx)
    });
    assert_eq!(draft, "Thanks");
}

/// chat.search-restart, chat.search-archived, chat.search-forgets
#[ui::test]
fn chats_from_before_are_found_the_archived_marked_and_the_deleted_not(cx: &mut TestAppContext) {
    let (run, host, _) = start(cx);
    run.quit(cx);
    // Another database: every chat is read again.
    let store = Rc::new(MemoryStore::default());
    let run = Run::start(cx, &host, &store);
    read(cx);
    let (garden, trip) = (id_of(&run, cx, "Garden"), id_of(&run, cx, "Trip"));
    run.act(cx, |window, cx| {
        run.shell
            .update(cx, |shell, cx| shell.archive_session(&garden, window, cx))
    });
    read(cx);
    search(&run, cx, "basil");
    assert_eq!(rows(&run, cx)[0].0, garden.to_string());
    let note = format!("command-{garden}-meta");
    assert_eq!(run.shows(cx, |id| id == note).len(), 1);
    run.act(cx, |window, cx| window.press("enter", cx));
    run.shell
        .read_with(cx, |shell, _| assert_eq!(shell.route(), &Route::Archived));

    run.act(cx, |window, cx| {
        run.shell
            .update(cx, |shell, cx| shell.delete_session(&trip, window, cx))
    });
    read(cx);
    search(&run, cx, "lisbon");
    assert_eq!(rows(&run, cx).len(), 1, "only a new chat about it");
    let kept = store.memory_texts().find(words("lisbon"));
    assert_eq!(block_on(kept), Ok(Vec::new()), "its words are gone too");
}

/// chat.search-everything
#[ui::test]
fn projects_and_artifacts_are_found_and_the_words_start_a_chat(cx: &mut TestAppContext) {
    let (host, store) = run::setup(cx);
    let run = Run::start(cx, &host, &store);
    run.act(cx, |_, cx| {
        run.shell
            .update(cx, |shell, cx| shell.make_project("Garden club", "", cx))
    });
    let draft = [
        ("title", "Garden plan"),
        ("kind", "document"),
        ("content", "Beds"),
    ];
    let input = draft.map(|(key, value)| (key.to_owned(), Value::from(value)));
    let call = ScriptedTool::ask_tool("make_artifact", Value::Object(input.into_iter().collect()));
    let reply = ScriptedReply::text("Done.").with_title("Beds");
    host.script(reply.with_tool(call));
    run.ask(cx, "Plan it");
    for _ in 0..4 {
        run.answered(cx);
    }
    search(&run, cx, "");
    run.act(cx, |window, cx| window.press("escape", cx));
    let artifact = run.shell.read_with(cx, |shell, _| {
        let all = shell.all_artifacts();
        all.first().expect("made").artifact.id.clone()
    });
    read(cx);
    search(&run, cx, "garden");
    let ids: Vec<String> = rows(&run, cx).into_iter().map(|(id, _)| id).collect();
    assert!(ids[0].starts_with("project:"), "{ids:?}");
    assert_eq!(ids[1], format!("artifact:{}", artifact));
    assert_eq!(ids[2], "action:ask");
    run.act(cx, |window, cx| window.press("down", cx));
    run.act(cx, |window, cx| window.press("enter", cx));
    run.shell.read_with(cx, |shell, _| {
        assert_eq!(shell.open_artifact_id(), Some(&*artifact))
    });

    search(&run, cx, "when to prune");
    run.act(cx, |window, cx| window.press("enter", cx));
    run.shell.read_with(cx, |shell, cx| {
        assert_eq!(shell.route(), &Route::Home);
        assert_eq!(shell.draft(cx), "when to prune");
    });
    assert_eq!(host.sessions().len(), 1, "nothing is sent");
}

/// chat.search-unread
#[ui::test]
fn it_says_so_while_older_chats_are_still_read(cx: &mut TestAppContext) {
    let (run, host, _) = start(cx);
    run.quit(cx);
    let store = Rc::new(MemoryStore::default());
    let away = HostError::new("unavailable", "The engine is away");
    store.memory_texts().fail(Some(away));
    let run = Run::start(cx, &host, &store);
    let says =
        |run: &Run, cx: &mut TestAppContext| run.shows(cx, |id| id == "search-reading").len();
    search(&run, cx, "basil");
    assert_eq!(says(&run, cx), 1);
    assert_eq!(rows(&run, cx).len(), 1);
    run.act(cx, |window, cx| window.press("escape", cx));
    assert!(!run.shell.read_with(cx, |shell, _| shell.is_searching()));
    store.memory_texts().fail(None);
    read(cx);
    search(&run, cx, "basil");
    assert_eq!((says(&run, cx), rows(&run, cx).len()), (0, 2));
}

/// chat.find-key
#[ui::test]
fn find_opens_in_the_chat_from_the_keyboard(cx: &mut TestAppContext) {
    let (run, _, _) = start(cx);
    let garden = id_of(&run, cx, "Garden");
    run.act(cx, |window, cx| {
        run.shell.update(cx, |shell, cx| {
            shell.open_session(garden.clone(), window, cx)
        })
    });
    // Not behind search.
    search(&run, cx, "");
    run.act(cx, |window, cx| window.press(&format!("{MOD}-f"), cx));
    assert_eq!(run.shows(cx, |id| id == "find-bar").len(), 0);
    run.act(cx, |window, cx| window.press("escape", cx));
    run.act(cx, |window, cx| window.press(&format!("{MOD}-f"), cx));
    run.act(cx, |window, cx| window.input("basil", cx));
    let says = run.shell.read_with(cx, |shell, cx| {
        let thread = shell.thread(&garden).expect("open").read(cx);
        thread.find_status().map(|says| says.to_string())
    });
    assert_eq!(says.as_deref(), Some("1 of 1"));
    run.act(cx, |window, cx| window.press("escape", cx));
    assert_eq!(run.shows(cx, |id| id == "find-bar").len(), 0);
}

/// chat.search-windows
#[ui::test]
fn another_window_neither_brings_a_deleted_chat_back_nor_forgets_a_new_one(
    cx: &mut TestAppContext,
) {
    let (one, host, store) = start(cx);
    let two = Run::start(cx, &host, &store);
    read(cx);
    let trip = id_of(&two, cx, "Trip");
    two.act(cx, |window, cx| {
        two.shell
            .update(cx, |shell, cx| shell.delete_session(&trip, window, cx))
    });
    chat(&two, cx, "Boat", "What floats?", "A catamaran.");
    read(cx);
    // The first window still lists the one, and not the other.
    chat(&one, cx, "Tea", "Which tea?", "Oolong.");
    read(cx);
    let kept = |typed: &str| block_on(store.memory_texts().find(words(typed))).map(|h| h.len());
    assert_eq!(
        ["lisbon", "catamaran", "oolong"].map(kept),
        [Ok(0), Ok(1), Ok(1)]
    );
}

/// chat.search-many
#[ui::test]
fn many_titles_leave_room_for_what_was_said(cx: &mut TestAppContext) {
    let (run, ..) = start(cx);
    for n in 0..22 {
        chat(
            &run,
            cx,
            &format!("Basil {n}"),
            "How do I grow basil?",
            "Hi.",
        );
    }
    read(cx);
    let garden = id_of(&run, cx, "Garden");
    search(&run, cx, "basil");
    run.shell.read_with(cx, |shell, cx| {
        let ids = shell.found_ids(cx);
        assert_eq!(
            ids.len(),
            22,
            "twenty by title, one that says it, a new one"
        );
        assert!(ids.contains(&garden));
    });
}

/// chat.search-lost
#[ui::test]
fn a_chat_that_could_not_be_read_is_read_again_and_said_to_be_on_its_way(cx: &mut TestAppContext) {
    let (run, host, _) = start(cx);
    run.quit(cx);
    let lost = HostError::new("disconnected", "The engine went away");
    // The newest chat, then the other, then both again.
    host.refuse_following(vec![lost; 4]);
    let run = Run::start(cx, &host, &Rc::new(MemoryStore::default()));
    cx.executor().advance_clock(Duration::from_millis(1_100));
    cx.run_until_parked();
    search(&run, cx, "basil");
    assert_eq!(run.shows(cx, |id| id == "search-reading").len(), 1);
    run.act(cx, |window, cx| window.press("escape", cx));
    // Nothing changes in the chats; they are read all the same.
    read(cx);
    search(&run, cx, "basil");
    assert_eq!(rows(&run, cx).len(), 2);
    assert_eq!(run.shows(cx, |id| id == "search-reading").len(), 0);
}

/// chat.search-versions
#[ui::test]
fn the_words_of_the_version_on_show_are_found(cx: &mut TestAppContext) {
    let (host, store) = run::setup(cx);
    let run = Run::start(cx, &host, &store);
    chat(&run, cx, "Fruit", "Name a fruit", "Apple.");
    go_on(&run, cx, "Banana.");
    go_on(&run, cx, "Plum.");
    read(cx);
    run.host.script(ScriptedReply::text("Cherry."));
    let id = run.facts(cx).chat.expect("a chat is open");
    run.act(cx, |_, cx| {
        let view = run.shell.read(cx).thread(&id).expect("open").clone();
        view.update(cx, |view, cx| view.edit(1, "Another one".into(), cx));
    });
    run.answered(cx);
    go_on(&run, cx, "Mango.");
    read(cx);
    let found = |run: &Run, cx: &mut TestAppContext, word: &str| {
        run.act(cx, |window, cx| window.press("escape", cx));
        search(run, cx, word);
        let rows = rows(run, cx);
        let chats = rows.iter().filter(|(id, _)| !id.starts_with("action:"));
        chats.into_iter().any(|(_, said)| said.contains(word))
    };
    assert!(found(&run, cx, "Cherry"), "the new version");
    assert!(found(&run, cx, "Mango"), "after it");
    assert!(!found(&run, cx, "Plum"), "the hidden version");
    // Shown again, the older version is the one found.
    run.act(cx, |window, cx| window.press("escape", cx));
    run.act(cx, |_, cx| {
        let view = run.shell.read(cx).thread(&id).expect("open").clone();
        view.update(cx, |view, cx| view.show_version(1, 0, cx));
    });
    read(cx);
    assert!(found(&run, cx, "Plum"), "shown again");
    assert!(!found(&run, cx, "Mango"), "now hidden");
}
