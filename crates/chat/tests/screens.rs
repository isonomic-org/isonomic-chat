// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Settings and Projects: the sidebar opens them, they mount the kit's
//! views on the example sources until the platform's are set, and a
//! worker's transcript opens in the kit's conversation view.

extern crate ui as gpui;

use conversation_host::workers::{Worker, WorkerState, Workspace};
use conversation_host::{ConversationHost, MemoryWorkers, NewSession, ScriptedHost};
use conversation_model::schema::SessionId;
use isonomic_chat::{ChatShell, Route};
use std::rc::Rc;
use ui::{Entity, TestAppContext, VisualTestContext};

fn open(
    cx: &mut TestAppContext,
    host: Option<ScriptedHost>,
) -> (Entity<ChatShell>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        isonomic_chat::init(cx);
    });
    let backend = host.map(|host| isonomic_chat::Backend {
        host: Rc::new(host),
        store: Rc::new(isonomic_chat::store::MemoryStore::default()),
        install_model: None,
    });
    let (shell, vcx) = cx.add_window_view(|window, cx| ChatShell::new(backend, window, cx));
    vcx.run_until_parked();
    (shell, vcx)
}

#[ui::test]
fn settings_and_projects_open_on_the_example_sources(cx: &mut TestAppContext) {
    let (shell, vcx) = open(cx, None);
    vcx.update(|_, cx| shell.update(cx, |shell, cx| shell.open_settings(cx)));
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let shell = shell.read(cx);
        assert_eq!(shell.route(), &Route::Settings);
        let inference = shell.inference().read(cx);
        assert!(inference.is_loaded());
        assert_eq!(inference.platforms().len(), 3);
        assert_eq!(inference.endpoints().len(), 1);
    });
    vcx.update(|_, cx| shell.update(cx, |shell, cx| shell.open_projects(cx)));
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let shell = shell.read(cx);
        assert_eq!(shell.route(), &Route::Projects);
        let workers = shell.workers().read(cx);
        assert_eq!(workers.workspaces().len(), 2);
        let states: Vec<WorkerState> = workers
            .workspaces()
            .iter()
            .flat_map(|w| w.workers.iter().map(|w| w.state))
            .collect();
        for state in [
            WorkerState::Queued,
            WorkerState::Running,
            WorkerState::Done,
            WorkerState::Failed,
        ] {
            assert!(states.contains(&state), "no example worker is {state:?}");
        }
    });
    // New chat leaves the screen for home.
    vcx.update(|window, cx| shell.update(cx, |shell, cx| shell.new_chat(window, cx)));
    vcx.update(|_, cx| assert_eq!(shell.read(cx).route(), &Route::Home));
}

#[ui::test]
fn a_workers_transcript_opens_on_the_sources_host(cx: &mut TestAppContext) {
    let (shell, vcx) = open(cx, None);
    let transcripts = ScriptedHost::new();
    let session = futures::executor::block_on(transcripts.create(NewSession {
        preset: "worker".into(),
        ..Default::default()
    }))
    .expect("the scripted host creates a session");
    let source = MemoryWorkers::new(vec![Workspace {
        id: "ws".into(),
        name: "Release".into(),
        repositories: Vec::new(),
        workers: vec![Worker {
            state: WorkerState::Running,
            session: Some(session.clone()),
            ..Worker::new("w1", "Fix a test", "engine")
        }],
    }])
    .with_transcripts(Rc::new(transcripts));
    vcx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.set_worker_source(Rc::new(source), window, cx);
            shell.open_projects(cx);
        })
    });
    vcx.run_until_parked();
    let workers = vcx.update(|_, cx| shell.read(cx).workers().clone());
    vcx.update(|_, cx| workers.update(cx, |view, cx| view.open("w1", cx)));
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let shell = shell.read(cx);
        assert_eq!(
            shell.route(),
            &Route::Transcript(session.as_str().to_string().into())
        );
        let transcript = shell.transcript().expect("the transcript is open");
        assert_eq!(transcript.read(cx).session(), Some(session.clone()));
    });
}

#[ui::test]
fn without_a_host_a_transcript_stays_closed(cx: &mut TestAppContext) {
    let (shell, vcx) = open(cx, None);
    vcx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_projects(cx);
            shell.open_transcript(SessionId::new("ses_0001"), window, cx);
        })
    });
    vcx.update(|_, cx| {
        let shell = shell.read(cx);
        assert_eq!(shell.route(), &Route::Projects);
        assert!(shell.transcript().is_none());
    });
}

#[ui::test]
fn on_a_backend_the_transcript_opens_on_chats_host(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let session = futures::executor::block_on(host.create(NewSession::default())).unwrap();
    let (shell, vcx) = open(cx, Some(host));
    vcx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_transcript(session.clone(), window, cx)
        })
    });
    vcx.update(|_, cx| {
        assert!(matches!(shell.read(cx).route(), Route::Transcript(_)));
        assert!(shell.read(cx).transcript().is_some());
    });
}
