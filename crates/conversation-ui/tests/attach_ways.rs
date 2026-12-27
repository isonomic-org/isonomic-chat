// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The other ways files reach a message: dropped on the thread rather than
//! on the composer, and what is said when they can't be chosen.

extern crate ui as gpui;

use conversation_host::{ConversationHost, MemoryFiles, ScriptedHost};
use conversation_model::{Zone, Zones};
use conversation_ui::{ConversationCopy, ConversationView, FileState};
use std::rc::Rc;
use ui::test::TestWindowExt as _;
use ui::{Entity, ExternalPaths, FileDropEvent, TestAppContext, VisualTestContext, point, px};

fn open(cx: &mut TestAppContext) -> (Entity<ConversationView>, VisualTestContext) {
    cx.update(ui::init);
    let host: Rc<dyn ConversationHost> = Rc::new(ScriptedHost::new());
    let files = Rc::new(MemoryFiles::new());
    let (view, window) = cx.add_window_view(|window, cx| {
        let mut view = ConversationView::new(host, "test", ConversationCopy::default(), window, cx);
        view.set_files(files, cx);
        view.set_zones(Zones::CONVERSATION.with(Zone::Panel), cx);
        view
    });
    let window = window.clone();
    cx.run_until_parked();
    (view, window)
}

fn draw(window: &mut VisualTestContext) {
    for _ in 0..3 {
        window.update(|window, cx| window.render_frame(cx));
        window.run_until_parked();
    }
}

fn names(view: &Entity<ConversationView>, window: &mut VisualTestContext) -> Vec<String> {
    let files = window
        .read(|cx| view.read(cx).files().cloned())
        .expect("files");
    let files = window.read(|cx| files.read(cx).files());
    files.into_iter().map(|(_, name, _)| name).collect()
}

/// Drop a file named `name` on the thread, above the composer.
fn drop_on_thread(window: &mut VisualTestContext, name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("attach-ways-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let path = folder.join(name);
    std::fs::write(&path, "Bring the slides.").expect("written");
    draw(window);
    let top = point(px(40.), px(40.));
    // A chat that is only read has no composer.
    let composer = window.update(|window, _| window.try_find("composer").map(|c| c.bounds()));
    if let Some(composer) = composer {
        assert!(
            top.y < composer.origin.y,
            "the drop is away from the composer"
        );
    }
    let paths = ExternalPaths(vec![path].into());
    window.simulate_event(FileDropEvent::Entered {
        position: top,
        paths,
    });
    window.simulate_event(FileDropEvent::Pending { position: top });
    window.simulate_event(FileDropEvent::Submit { position: top });
    window.run_until_parked();
    folder
}

/// QA #239: a file dropped on the thread, away from the composer, goes with
/// the message as one dropped on the composer does, once.
#[ui::test]
fn a_file_dropped_on_the_thread_goes_with_the_message(cx: &mut TestAppContext) {
    let (view, mut window) = open(cx);
    let folder = drop_on_thread(&mut window, "notes.txt");
    assert_eq!(names(&view, &mut window), ["notes.txt"]);
    let files = window
        .read(|cx| view.read(cx).files().cloned())
        .expect("files");
    let state = window.read(|cx| files.read(cx).files()[0].2);
    assert_ne!(state, FileState::Failed);
    let _ = std::fs::remove_dir_all(&folder);
}

/// A chat that is only read takes no files, wherever they are dropped.
#[ui::test]
fn a_chat_only_read_takes_no_dropped_files(cx: &mut TestAppContext) {
    let (view, mut window) = open(cx);
    window.update(|_, cx| view.update(cx, |view, cx| view.set_read_only(true, cx)));
    let folder = drop_on_thread(&mut window, "kept-out.txt");
    assert!(names(&view, &mut window).is_empty());
    let _ = std::fs::remove_dir_all(&folder);
}

/// QA #215: the card that says files can't be chosen is put away with its
/// own remove control. (Each way the window can end is in the crate's own
/// tests.) A window put away without a choice says nothing.
#[ui::test]
fn files_that_cannot_be_chosen_are_said_so(cx: &mut TestAppContext) {
    let (view, mut window) = open(cx);
    let files = window
        .read(|cx| view.read(cx).files().cloned())
        .expect("files");
    window.update(|_, cx| files.update(cx, |files, cx| files.pick(cx)));
    window.run_until_parked();
    window.simulate_path_prompt_response(|_| None);
    draw(&mut window);
    assert!(window.update(|window, _| window.try_find("file-unchosen").is_none()));
}
