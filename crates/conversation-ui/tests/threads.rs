// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A workspace's coordinator thread from the workers view: one that names
//! its thread asks the owner to open it; one without asks for nothing and
//! shows no error; a thread named by a later read opens.

extern crate ui as gpui;

use conversation_host::MemoryWorkers;
use conversation_host::workers::{Repository, Worker, Workspace};
use conversation_model::schema::SessionId;
use conversation_ui::{WorkersCopy, WorkersEvent, WorkersView};
use std::cell::RefCell;
use std::rc::Rc;
use ui::TestAppContext;

fn workspace(id: &str, thread: Option<&str>) -> Workspace {
    Workspace {
        id: id.into(),
        name: format!("Workspace {id}"),
        repositories: vec![Repository {
            name: "engine".into(),
            branch: None,
        }],
        workers: vec![Worker::new(format!("{id}-w"), "Fix a test", "engine")],
        thread: thread.map(SessionId::new),
    }
}

#[ui::test]
fn a_workspace_opens_its_coordinator_thread(cx: &mut TestAppContext) {
    cx.update(ui::init);
    let source = MemoryWorkers::new(vec![
        workspace("a", Some("ses_coord")),
        workspace("b", None),
    ]);
    let shared = Rc::new(source.clone());
    let (view, vcx) =
        cx.add_window_view(|_, cx| WorkersView::new(shared, WorkersCopy::default(), cx));
    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = events.clone();
    vcx.update(|_, cx| {
        cx.subscribe(&view, move |_, event: &WorkersEvent, _| {
            seen.borrow_mut().push(event.clone())
        })
        .detach()
    });
    vcx.run_until_parked();

    vcx.update(|_, cx| view.update(cx, |view, cx| view.open_thread("a", cx)));
    assert_eq!(
        events.borrow().as_slice(),
        [WorkersEvent::OpenThread {
            workspace: "a".into(),
            session: SessionId::new("ses_coord"),
        }]
    );

    // No thread, or no such workspace: nothing is asked and nothing shows.
    vcx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.open_thread("b", cx);
            view.open_thread("gone", cx);
        })
    });
    assert_eq!(events.borrow().len(), 1);
    vcx.update(|_, cx| assert_eq!(view.read(cx).error(), None));

    // A thread the coordinator opened later shows on the next read.
    source.set(vec![
        workspace("a", Some("ses_coord")),
        workspace("b", Some("ses_b")),
    ]);
    vcx.update(|_, cx| view.update(cx, |view, cx| view.reload(cx)));
    vcx.run_until_parked();
    vcx.update(|_, cx| view.update(cx, |view, cx| view.open_thread("b", cx)));
    assert_eq!(
        events.borrow().last(),
        Some(&WorkersEvent::OpenThread {
            workspace: "b".into(),
            session: SessionId::new("ses_b"),
        })
    );
}
