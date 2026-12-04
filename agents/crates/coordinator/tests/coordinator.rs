// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Coordinators over scripted workers on the fake cell driver: no machine,
//! no network, no model.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use cell::{CellDriver, CellId, CellSpec, FakeDriver, Image, Resources};
use coordinator::{
    Coordinator, Coordinators, Deps, Limits, MemoryStore, Note, Outcome, Placement, Project,
    ProjectId, Store, Task, TaskState, Turns, Wake, Workers,
};
use tokio::sync::Notify;

/// Workers that boot a fake cell and finish when the test says so.
#[derive(Default)]
struct Scripted {
    driver: FakeDriver,
    started: Mutex<Vec<String>>,
    outcomes: Mutex<BTreeMap<String, Outcome>>,
    messages: Mutex<Vec<(String, String)>>,
    notify: Notify,
}

impl Scripted {
    fn release(&self, task: &str, outcome: Outcome) {
        self.outcomes.lock().unwrap().insert(task.into(), outcome);
        self.notify.notify_waiters();
    }

    fn started(&self) -> Vec<String> {
        self.started.lock().unwrap().clone()
    }
}

#[async_trait]
impl Workers for Scripted {
    async fn start(&self, task: &Task) -> Result<CellId, String> {
        let spec = CellSpec {
            image: Image {
                name: "worker-base".into(),
                digest: "sha256:0".into(),
            },
            resources: Resources::default(),
            volumes: vec![],
            mounts: vec![],
            install: vec![],
            env: Default::default(),
        };
        let id = self.driver.create(spec).await.map_err(|e| e.to_string())?;
        self.driver.start(&id).await.map_err(|e| e.to_string())?;
        self.started.lock().unwrap().push(task.id.clone());
        Ok(id)
    }

    async fn finished(&self, task: &Task) -> Outcome {
        loop {
            let wait = self.notify.notified();
            tokio::pin!(wait);
            wait.as_mut().enable();
            if let Some(o) = self.outcomes.lock().unwrap().remove(&task.id) {
                return o;
            }
            wait.await;
        }
    }

    async fn message(&self, task: &str, text: &str) -> Result<(), String> {
        self.messages
            .lock()
            .unwrap()
            .push((task.into(), text.into()));
        Ok(())
    }
}

#[derive(Default)]
struct Recorded(Mutex<Vec<Wake>>);

#[async_trait]
impl Turns for Recorded {
    async fn wake(&self, _: &ProjectId, why: Wake) {
        self.0.lock().unwrap().push(why);
    }
}

impl Recorded {
    fn wakes(&self) -> Vec<Wake> {
        self.0.lock().unwrap().clone()
    }
}

struct Rig {
    workers: Arc<Scripted>,
    turns: Arc<Recorded>,
    coordinators: Coordinators,
}

fn rig(store: Arc<MemoryStore>) -> Rig {
    let workers = Arc::new(Scripted::default());
    let turns = Arc::new(Recorded::default());
    let coordinators = Coordinators::new(Deps {
        workers: workers.clone(),
        turns: turns.clone(),
        store,
    });
    Rig {
        workers,
        turns,
        coordinators,
    }
}

fn project(max_workers: usize) -> Project {
    Project {
        id: ProjectId("p".into()),
        name: "Project".into(),
        repositories: vec![],
        limits: Limits { max_workers },
    }
}

fn task(id: &str, after: &[&str]) -> Task {
    Task {
        id: id.into(),
        project: ProjectId("p".into()),
        brief: format!("do {id}"),
        repositories: vec![],
        placement: Placement::Local,
        after: after.iter().map(|s| s.to_string()).collect(),
    }
}

fn done(id: &str) -> Outcome {
    Outcome::Done {
        summary: format!("{id} done"),
    }
}

/// The state of each task by id.
async fn states(c: &Coordinator) -> BTreeMap<String, TaskState> {
    c.status()
        .await
        .unwrap()
        .into_iter()
        .map(|(t, s)| (t.id, s))
        .collect()
}

fn short(s: &TaskState) -> &'static str {
    match s {
        TaskState::Queued => "queued",
        TaskState::Starting => "starting",
        TaskState::Running { .. } => "running",
        TaskState::Waiting { .. } => "waiting",
        TaskState::Done { .. } => "done",
        TaskState::Failed { .. } => "failed",
    }
}

/// Wait until every listed task is in the named state.
async fn until(c: &Coordinator, want: &[(&str, &str)]) -> BTreeMap<String, TaskState> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let now = states(c).await;
        if want
            .iter()
            .all(|(id, s)| now.get(*id).map(short) == Some(*s))
        {
            return now;
        }
        assert!(tokio::time::Instant::now() < deadline, "stuck at {now:?}");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

async fn until_wake(turns: &Recorded, want: &Wake) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while !turns.wakes().contains(want) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "no {want:?} in {:?}",
            turns.wakes()
        );
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[tokio::test]
async fn independent_tasks_run_in_parallel_and_dependents_wait() {
    let r = rig(Arc::default());
    let c = r.coordinators.open(project(4)).await.unwrap();
    c.add_task(task("a", &[])).unwrap();
    c.add_task(task("b", &[])).unwrap();
    c.add_task(task("c", &["a"])).unwrap();

    let now = until(&c, &[("a", "running"), ("b", "running")]).await;
    assert_eq!(short(&now["c"]), "queued");
    let started: BTreeSet<_> = r.workers.started().into_iter().collect();
    assert_eq!(started, BTreeSet::from(["a".into(), "b".into()]));
    assert!(matches!(&now["a"], TaskState::Running { cell } if cell.starts_with("cell-")));

    c.message(Some("a"), "use the main branch").unwrap();
    c.message(None, "wrap up").unwrap();
    r.workers.release("a", done("a"));
    until(&c, &[("a", "done"), ("c", "running")]).await;
    r.workers.release("b", done("b"));
    r.workers.release("c", done("c"));
    until(&c, &[("a", "done"), ("b", "done"), ("c", "done")]).await;
    until_wake(&r.turns, &Wake::AllSettled).await;

    let messages = r.workers.messages.lock().unwrap().clone();
    assert!(messages.contains(&("a".into(), "use the main branch".into())));
    assert!(!messages.contains(&("b".into(), "use the main branch".into())));
    assert!(messages.contains(&("b".into(), "wrap up".into())));
    let settled = r
        .turns
        .wakes()
        .iter()
        .filter(|w| matches!(w, Wake::Settled { .. }))
        .count();
    assert_eq!(settled, 3);
    r.coordinators.shutdown().await;
}

#[tokio::test]
async fn a_failed_dependency_fails_its_dependents() {
    let r = rig(Arc::default());
    let c = r.coordinators.open(project(4)).await.unwrap();
    c.add_task(task("a", &[])).unwrap();
    c.add_task(task("b", &[])).unwrap();
    c.add_task(task("c", &["a"])).unwrap();
    c.add_task(task("d", &["c"])).unwrap();
    until(&c, &[("a", "running"), ("b", "running")]).await;

    r.workers.release(
        "a",
        Outcome::Failed {
            reason: "tests fail".into(),
        },
    );
    let now = until(&c, &[("a", "failed"), ("c", "failed"), ("d", "failed")]).await;
    assert_eq!(
        now["d"],
        TaskState::Failed {
            reason: "dependency c failed".into()
        }
    );
    assert_eq!(short(&now["b"]), "running");
    assert_eq!(r.workers.started().len(), 2, "c and d never started");
    until_wake(
        &r.turns,
        &Wake::Settled {
            task: "d".into(),
            state: now["d"].clone(),
        },
    )
    .await;
    r.coordinators.shutdown().await;
}

#[tokio::test]
async fn the_worker_limit_holds() {
    let r = rig(Arc::default());
    let c = r.coordinators.open(project(1)).await.unwrap();
    c.add_task(task("a", &[])).unwrap();
    c.add_task(task("b", &[])).unwrap();
    let now = until(&c, &[("a", "running")]).await;
    assert_eq!(short(&now["b"]), "queued");
    r.workers.release("a", done("a"));
    until(&c, &[("a", "done"), ("b", "running")]).await;
    r.coordinators.shutdown().await;
}

#[tokio::test]
async fn a_coordinator_resumes_after_a_restart() {
    let store = Arc::new(MemoryStore::default());
    let first = rig(store.clone());
    let c = first.coordinators.open(project(4)).await.unwrap();
    c.add_task(task("a", &[])).unwrap();
    c.add_task(task("b", &[])).unwrap();
    c.remember("the release branch is frozen").unwrap();
    until(&c, &[("a", "running"), ("b", "running")]).await;
    first.workers.release("a", done("a"));
    until(&c, &[("a", "done"), ("b", "running")]).await;
    first.coordinators.shutdown().await;
    assert!(c.status().await.is_err(), "the old handle is closed");

    // The engine comes back with new workers and new turns, same database.
    let second = rig(store.clone());
    let resumed = second.coordinators.resume_all().await.unwrap();
    assert_eq!(resumed.len(), 1);
    let c = &resumed[0];
    until(&c.clone(), &[("a", "done"), ("b", "running")]).await;
    assert_eq!(
        second.workers.started(),
        ["b"],
        "done tasks never run again"
    );
    until_wake(
        &second.turns,
        &Wake::Resumed {
            requeued: vec!["b".into()],
        },
    )
    .await;
    assert_eq!(
        store.notes(&ProjectId("p".into())).await.unwrap(),
        [Note {
            text: "the release branch is frozen".into()
        }]
    );
    second.workers.release("b", done("b"));
    until(c, &[("b", "done")]).await;
    second.coordinators.shutdown().await;
}
