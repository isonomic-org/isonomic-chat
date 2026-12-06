// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A project's coordinator thread: Projects opens it in the kit's
//! conversation view on the workers' host, written in, and the demo's
//! coordinator answers; a new worker source closes it.

extern crate ui as gpui;

use conversation_host::MemoryWorkers;
use isonomic_chat::demo::{COORDINATOR_NOTED, COORDINATOR_REPLY};
use isonomic_chat::{ChatShell, Route};
use std::rc::Rc;
use ui::{Entity, TestAppContext, VisualTestContext};

fn open(cx: &mut TestAppContext) -> (Entity<ChatShell>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        isonomic_chat::init(cx);
    });
    let (shell, vcx) = cx.add_window_view(|window, cx| ChatShell::new(None, window, cx));
    vcx.run_until_parked();
    vcx.update(|_, cx| shell.update(cx, |shell, cx| shell.open_projects(cx)));
    vcx.run_until_parked();
    (shell, vcx)
}

#[ui::test]
fn the_coordinators_thread_opens_written_in(cx: &mut TestAppContext) {
    let (shell, vcx) = open(cx);
    let workers = vcx.update(|_, cx| shell.read(cx).workers().unwrap().clone());
    // The engine project has a thread; the docs site has none yet.
    let threads = vcx.update(|_, cx| {
        let view = workers.read(cx);
        let ws = view.workspaces();
        (ws[0].thread.clone(), ws[1].thread.clone())
    });
    let session = threads.0.expect("the engine project has a thread");
    assert_eq!(threads.1, None);

    vcx.update(|_, cx| workers.update(cx, |view, cx| view.open_thread("engine", cx)));
    vcx.run_until_parked();
    let id = session.as_str().to_string();
    let thread = vcx.update(|_, cx| {
        let shell = shell.read(cx);
        assert_eq!(shell.route(), &Route::Thread(id.into()));
        assert!(shell.transcript().is_none(), "a thread is not a transcript");
        shell.coordinator_thread().unwrap().clone()
    });
    vcx.update(|_, cx| {
        let view = thread.read(cx);
        assert!(!view.is_read_only(), "the person writes to the coordinator");
        assert_eq!(view.session(), Some(session.clone()));
        assert!(view.thread().turns()[0].reply().contains(COORDINATOR_REPLY));
    });

    vcx.update(|_, cx| {
        thread.update(cx, |view, cx| {
            view.send("Hold the pin until Monday.".into(), cx)
        })
    });
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let view = thread.read(cx);
        let turns = view.thread().turns().to_vec();
        assert_eq!(turns.len(), 2);
        assert_eq!(turns[1].prompt, "Hold the pin until Monday.");
        assert_eq!(turns[1].reply(), COORDINATOR_NOTED);
    });

    // Back to Projects, the thread stays open for the next visit.
    vcx.update(|_, cx| shell.update(cx, |shell, cx| shell.open_projects(cx)));
    vcx.update(|_, cx| assert_eq!(shell.read(cx).route(), &Route::Projects));
}

#[ui::test]
fn a_new_worker_source_closes_the_thread(cx: &mut TestAppContext) {
    let (shell, vcx) = open(cx);
    let workers = vcx.update(|_, cx| shell.read(cx).workers().unwrap().clone());
    vcx.update(|_, cx| workers.update(cx, |view, cx| view.open_thread("engine", cx)));
    vcx.run_until_parked();
    vcx.update(|_, cx| assert!(matches!(shell.read(cx).route(), Route::Thread(_))));
    vcx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.set_worker_source(Rc::new(MemoryWorkers::new(Vec::new())), window, cx)
        })
    });
    vcx.update(|_, cx| {
        let shell = shell.read(cx);
        assert_eq!(shell.route(), &Route::Projects);
        assert!(shell.coordinator_thread().is_none());
    });
}
