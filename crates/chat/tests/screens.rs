// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Settings and Projects: the sidebar opens them, they mount the kit's
//! views on the example sources in demo mode only, and a worker's
//! transcript opens in the kit's conversation view, the demo's on its own
//! host.

extern crate ui as gpui;

use conversation_host::workers::{Worker, WorkerState, Workspace};
use conversation_host::{
    ConversationHost, MemoryInference, MemoryWorkers, NewSession, ScriptedHost,
};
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
        let inference = shell.inference().expect("demo mode mounts one").read(cx);
        assert!(inference.is_loaded());
        assert_eq!(inference.platforms().len(), 3);
        assert_eq!(inference.endpoints().len(), 1);
    });
    vcx.update(|_, cx| shell.update(cx, |shell, cx| shell.open_projects(cx)));
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let shell = shell.read(cx);
        assert_eq!(shell.route(), &Route::Projects);
        let workers = shell.workers().expect("demo mode mounts one").read(cx);
        assert_eq!(workers.workspaces().len(), 2);
        let states: Vec<WorkerState> = workers
            .workspaces()
            .iter()
            .flat_map(|w| w.workers.iter().map(|w| w.state))
            .collect();
        for state in [
            WorkerState::Queued,
            WorkerState::Running,
            WorkerState::Paused,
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
        thread: None,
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
    let workers = vcx.update(|_, cx| shell.read(cx).workers().unwrap().clone());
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
        // The worker owns the session: the person reads it, nothing more.
        assert!(transcript.read(cx).is_read_only());
    });
}

#[ui::test]
fn without_a_host_a_transcript_stays_closed(cx: &mut TestAppContext) {
    let (shell, vcx) = open(cx, None);
    vcx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.set_worker_source(Rc::new(MemoryWorkers::new(Vec::new())), window, cx);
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

#[ui::test]
fn a_demo_workers_transcript_opens_on_the_demos_own_host(cx: &mut TestAppContext) {
    let (shell, vcx) = open(cx, None);
    vcx.update(|_, cx| shell.update(cx, |shell, cx| shell.open_projects(cx)));
    vcx.run_until_parked();
    let workers = vcx.update(|_, cx| shell.read(cx).workers().unwrap().clone());
    vcx.update(|_, cx| workers.update(cx, |view, cx| view.open("w1", cx)));
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let shell = shell.read(cx);
        assert!(matches!(shell.route(), Route::Transcript(_)));
        let transcript = shell.transcript().expect("the transcript is open").read(cx);
        let thread = transcript.thread();
        assert_eq!(thread.title(), Some("Fix the flaky gateway test"));
        assert_eq!(thread.turns().len(), 1);
    });
}

#[ui::test]
fn on_a_backend_no_example_source_is_mounted(cx: &mut TestAppContext) {
    let (shell, vcx) = open(cx, Some(ScriptedHost::new()));
    vcx.update(|_, cx| shell.update(cx, |shell, cx| shell.open_settings(cx)));
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let shell = shell.read(cx);
        assert_eq!(shell.route(), &Route::Settings);
        assert!(shell.inference().is_none());
        assert!(shell.workers().is_none());
    });
    vcx.update(|_, cx| shell.update(cx, |shell, cx| shell.open_projects(cx)));
    vcx.run_until_parked();
    vcx.update(|_, cx| assert_eq!(shell.read(cx).route(), &Route::Projects));
    // A source set later is mounted.
    vcx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.set_inference_source(Rc::new(MemoryInference::new(Vec::new())), cx);
            shell.set_worker_source(Rc::new(MemoryWorkers::new(Vec::new())), window, cx);
        })
    });
    vcx.update(|_, cx| {
        assert!(shell.read(cx).inference().is_some());
        assert!(shell.read(cx).workers().is_some());
    });
}

#[ui::test]
fn a_new_worker_source_closes_the_old_ones_transcript(cx: &mut TestAppContext) {
    let (shell, vcx) = open(cx, None);
    vcx.update(|_, cx| shell.update(cx, |shell, cx| shell.open_projects(cx)));
    vcx.run_until_parked();
    let workers = vcx.update(|_, cx| shell.read(cx).workers().unwrap().clone());
    vcx.update(|_, cx| workers.update(cx, |view, cx| view.open("w1", cx)));
    vcx.run_until_parked();
    vcx.update(|_, cx| assert!(shell.read(cx).transcript().is_some()));
    vcx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.set_worker_source(Rc::new(MemoryWorkers::new(Vec::new())), window, cx)
        })
    });
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let shell = shell.read(cx);
        assert_eq!(shell.route(), &Route::Projects);
        assert!(shell.transcript().is_none());
        assert!(shell.workers().unwrap().read(cx).workspaces().is_empty());
    });
}

#[ui::test]
fn a_worker_starts_from_a_project_and_follows_live(cx: &mut TestAppContext) {
    use conversation_host::workers::{Placement, Repository};
    let source = MemoryWorkers::new(vec![Workspace {
        thread: None,
        id: "ws".into(),
        name: "Release".into(),
        repositories: vec![Repository {
            name: "engine".into(),
            branch: None,
        }],
        workers: Vec::new(),
    }]);
    let (shell, vcx) = open(cx, Some(ScriptedHost::new()));
    let shared = source.clone();
    vcx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.set_worker_source(Rc::new(shared), window, cx);
            shell.open_projects(cx);
        })
    });
    vcx.run_until_parked();
    let workers = vcx.update(|_, cx| shell.read(cx).workers().unwrap().clone());
    vcx.update(|window, cx| {
        workers.update(cx, |view, cx| {
            view.new_worker("ws", window, cx);
            view.pick_placement(Placement::Remote, cx);
            view.fill_brief("Bump the harness pin", window, cx);
            view.start_worker(cx);
        })
    });
    vcx.run_until_parked();
    let id = vcx.update(|_, cx| {
        let view = workers.read(cx);
        assert_eq!(view.new_worker_in(), None);
        let started = &view.workspaces()[0].workers[0];
        assert_eq!(started.task, "Bump the harness pin");
        assert_eq!(started.state, WorkerState::Queued);
        started.id.clone()
    });
    // The coordinator's report shows without a read.
    assert!(source.report(&id, |w| w.state = WorkerState::Running));
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        assert_eq!(
            workers.read(cx).workspaces()[0].workers[0].state,
            WorkerState::Running
        );
        assert_eq!(shell.read(cx).route(), &Route::Projects);
    });
}

#[ui::test]
fn a_workers_question_is_answered_from_its_transcript(cx: &mut TestAppContext) {
    use conversation_model::Reply;
    use isonomic_chat::demo::{WORKER_ANSWERED, WORKER_QUESTION};
    let (shell, vcx) = open(cx, None);
    vcx.update(|_, cx| shell.update(cx, |shell, cx| shell.open_projects(cx)));
    vcx.run_until_parked();
    let workers = vcx.update(|_, cx| shell.read(cx).workers().unwrap().clone());
    let question = |vcx: &mut VisualTestContext| {
        vcx.update(|_, cx| {
            let view = workers.read(cx);
            let w2 = view.workspaces()[0].workers.iter().find(|w| w.id == "w2");
            w2.and_then(|w| w.question.clone())
        })
    };
    assert_eq!(question(vcx).as_deref(), Some(WORKER_QUESTION));

    vcx.update(|_, cx| workers.update(cx, |view, cx| view.open("w2", cx)));
    vcx.run_until_parked();
    let transcript = vcx.update(|_, cx| shell.read(cx).transcript().unwrap().clone());
    vcx.update(|_, cx| {
        let view = transcript.read(cx);
        assert!(view.is_read_only(), "nothing else is the person's");
        assert!(view.may_answer());
        let ask = view.open_ask().expect("the question waits");
        assert_eq!(ask.prompt, WORKER_QUESTION);
    });
    let reply = Reply::Answered {
        selected: vec!["release".into()],
        text: None,
    };
    vcx.update(|_, cx| transcript.update(cx, |view, cx| view.answer(reply, cx)));
    vcx.run_until_parked();
    vcx.update(|_, cx| {
        let view = transcript.read(cx);
        assert!(view.open_ask().is_none());
        let thread = view.thread();
        assert!(thread.turns()[0].reply().contains(WORKER_ANSWERED));
    });
    // The worker no longer waits on the person.
    assert_eq!(question(vcx), None);
}
