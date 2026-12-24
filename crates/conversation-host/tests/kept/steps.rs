// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What every store of artifacts must do, driven through the model's own
//! tools: the store in memory here, an app's database in the app's tests.

use conversation_host::kept::{ArtifactStore, Artifacts, Author, KeptArtifact, KeptVersion, Made};
use conversation_model::ToolUse;
use conversation_model::schema::{Block, CallId, SessionId, ToolKind, ToolOutcome, TurnId, Value};
use futures::FutureExt as _;
use std::rc::Rc;

/// A session's calls, in a turn.
pub struct Calls {
    pub artifacts: Artifacts,
    pub session: SessionId,
    pub turn: Option<TurnId>,
}

impl Calls {
    /// Those of `session` on `store`; it reaches no other's.
    pub fn new(store: Rc<dyn ArtifactStore>, session: &str) -> Self {
        let none = |_, _| futures::future::ready(Ok(false)).boxed_local();
        Self {
            artifacts: Artifacts::new(store, Rc::new(none)),
            session: SessionId::new(session),
            turn: None,
        }
    }

    pub fn in_turn(&mut self, turn: &str) {
        self.turn = Some(TurnId::new(turn));
    }

    /// Run a call, and give it back as the thread has it once it ended.
    pub async fn call(&self, id: &str, name: &str, input: Value) -> ToolUse {
        let mut call = ToolUse {
            call: CallId::new(id),
            tool: name.into(),
            kind: ToolKind::Client,
            input,
            input_raw: None,
            effects: Vec::new(),
            outcome: None,
            output: String::new(),
            started_at: 0,
            duration_ms: None,
            display: None,
            meta: None,
        };
        let tools = self.artifacts.tools();
        let tool = tools.iter().find(|tool| tool.spec().name == name);
        let tool = tool.expect("a tool of that name");
        let ran = tool.run_in_turn(&self.session, self.turn.as_ref(), &call);
        (call.outcome, call.output) = match ran.await {
            Ok(blocks) => match &blocks[0] {
                Block::Text { text } => (Some(ToolOutcome::Ok), text.clone()),
                other => panic!("not text: {other:?}"),
            },
            Err(error) => {
                let said = format!("{}: {}", error.code, error.message);
                (Some(ToolOutcome::Error), said)
            }
        };
        call
    }

    pub async fn make(&self, id: &str, title: &str, content: &str) -> ToolUse {
        let input = input(&[("title", title), ("kind", "document"), ("content", content)]);
        self.call(id, "make_artifact", input).await
    }

    pub async fn change(&self, id: &str, artifact: &str, how: (&str, &str)) -> ToolUse {
        self.call(id, "change_artifact", input(&[("id", artifact), how]))
            .await
    }

    pub async fn edit(&self, id: &str, artifact: &str, edits: &[(&str, &str)]) -> ToolUse {
        let edits = edits
            .iter()
            .map(|(find, replace)| input(&[("find", find), ("replace", replace)]));
        let input = Value::object([
            ("id", Value::from(artifact)),
            ("edits", Value::Array(edits.collect())),
        ]);
        self.call(id, "change_artifact", input).await
    }

    /// The newest text.
    pub async fn text(&self, artifact: &str) -> String {
        let kept = self.artifacts.get(artifact).await.expect("read");
        let latest = kept.expect("kept").latest;
        let text = self.artifacts.body(artifact, latest).await;
        text.expect("its text")
    }
}

pub fn input(fields: &[(&str, &str)]) -> Value {
    Value::object(
        fields
            .iter()
            .map(|(name, value)| (*name, Value::from(*value))),
    )
}

/// What a call made. Fails with its answer when it made nothing.
pub fn made(call: &ToolUse) -> Made {
    Made::read(call).unwrap_or_else(|| panic!("{}: {}", call.tool, call.output))
}

/// Made, changed, restored, and there again for `later`, another opening of
/// the same store.
pub async fn keeps_every_version(store: Rc<dyn ArtifactStore>, later: Rc<dyn ArtifactStore>) {
    // Ids that are this run's own, for a database that stays.
    let run = format!("{:?}", std::time::UNIX_EPOCH.elapsed().expect("now"));
    let mut calls = Calls::new(store, &format!("session-{run}"));
    calls.in_turn("t1");
    let text = "# Launch\n\n- it's \"booked\" \u{2713}\n- pay\n";
    let first = made(&calls.make("c1", "Launch checklist", text).await);
    let id = first.id.as_str();
    assert_eq!((first.version, id.len()), (1, 32));
    // The same call again, as after an app that stopped: one artifact.
    let again = made(&calls.make("c1", "Launch checklist", text).await);
    assert_eq!(again, first);

    // Two changes in a later turn are one version.
    calls.in_turn("t2");
    let edited = calls.edit("c2", id, &[("- pay", "- pay the hall")]).await;
    assert_eq!(made(&edited).version, 2);
    let added = calls.change("c3", id, ("append", "- invite\n")).await;
    assert_eq!(made(&added).version, 2);
    // Either call again changes nothing, though the text it left is gone.
    let edited = calls.edit("c2", id, &[("- pay", "- pay the hall")]).await;
    assert_eq!(made(&edited).version, 2);
    let added = calls.change("c3", id, ("append", "- invite\n")).await;
    assert_eq!(made(&added).version, 2);
    let second = "# Launch\n\n- it's \"booked\" \u{2713}\n- pay the hall\n- invite\n";
    assert_eq!(calls.text(id).await, second);

    calls.in_turn("t3");
    let whole = calls.change("c4", id, ("content", "Nothing left.")).await;
    assert_eq!(made(&whole).version, 3);

    // The person brings the first one back, and the model goes on from it
    // in the same turn without writing over theirs.
    let restored = calls.artifacts.restore(id, 1, "Restored from 1").await;
    assert_eq!(restored, Ok(4));
    let after = calls.change("c5", id, ("append", "- done")).await;
    assert_eq!(made(&after).version, 5);

    let later = Calls::new(later, calls.session.as_str());
    assert_eq!(later.text(id).await, format!("{text}- done"));
    let kept = later.artifacts.get(id).await.expect("read").expect("kept");
    let want = KeptArtifact {
        id: id.into(),
        session: Some(calls.session.clone()),
        kind: first.kind,
        title: "Launch checklist".into(),
        language: None,
        latest: 5,
        writes: 6,
    };
    assert_eq!(kept, want);
    let versions = later.artifacts.versions(id).await.expect("read");
    let about = |v: &KeptVersion| (v.version, v.made_by, v.note.clone(), v.turn.clone());
    let about: Vec<_> = versions.iter().map(about).collect();
    let by_model = |version, turn: &str| (version, Author::Model, None, Some(turn.to_owned()));
    let by_person = (4, Author::Person, Some("Restored from 1".to_owned()), None);
    let want = [
        by_model(1, "t1"),
        by_model(2, "t2"),
        by_model(3, "t3"),
        by_person,
    ];
    assert_eq!(about[..4], want);
    assert_eq!(about[4], by_model(5, "t3"));
    assert_eq!(later.artifacts.body(id, 2).await, Ok(second.into()));
    assert_eq!(later.artifacts.get("no such").await, Ok(None));
}

/// A write numbered like one that is there, or for a call that wrote, is
/// refused as a whole.
pub async fn refuses_a_second_write(store: Rc<dyn ArtifactStore>) {
    use conversation_host::kept::ArtifactWrite;
    let run = format!("{:?}", std::time::UNIX_EPOCH.elapsed().expect("now"));
    let calls = Calls::new(store.clone(), &format!("session-{run}"));
    let id = made(&calls.make("c1", "Plan", "One").await).id;
    let write = |write, version, call: &str| ArtifactWrite {
        artifact: id.clone(),
        write,
        version: KeptVersion {
            version,
            made_by: Author::Model,
            session: Some(calls.session.clone()),
            turn: None,
            note: None,
            made_at: 0,
        },
        over: false,
        body: "Two".into(),
        call: Some(format!("{run}/{call}")),
    };
    assert!(store.write(write(1, 2, "a")).await.is_err(), "that number");
    store.write(write(2, 2, "b")).await.expect("the next");
    assert!(store.write(write(3, 3, "b")).await.is_err(), "that call");
    let kept = store.get(&id).await.expect("read").expect("kept");
    assert_eq!((kept.latest, kept.writes), (2, 2));
    assert_eq!(store.versions(&id).await.map(|v| v.len()), Ok(2));
}
