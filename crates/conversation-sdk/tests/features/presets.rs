// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An app's own presets: new sessions run the newest, older ones keep the
//! version they began on, also after the engine restarts, and one the
//! engine refuses is offered once and never stops a session.

use crate::backend::{Rig, connected, env, setting};
use crate::steps::*;
use conversation_host::{ConversationHost, HostError, HostFuture, NewSession};
use conversation_model::Thread;
use conversation_model::schema::SessionId;
use conversation_sdk::{CONFLICT, KeptPreset, KeptPresets, PresetDraft, PresetStore};
use futures::FutureExt as _;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// What an app keeps, with what each scenario counts or breaks.
#[derive(Default)]
struct Kept {
    presets: RefCell<Vec<KeptPreset>>,
    holder: RefCell<Option<String>>,
    /// Why nothing can be read, while it cannot.
    down: RefCell<Option<HostError>>,
    /// How often another window held the lease.
    waited: Cell<usize>,
}

fn now<T: 'static>(answer: Result<T, HostError>) -> HostFuture<T> {
    async move {
        // As a database: never at once.
        tokio::task::yield_now().await;
        answer
    }
    .boxed_local()
}

impl PresetStore for Kept {
    fn kept(&self) -> HostFuture<Vec<KeptPreset>> {
        let down = self.down.borrow().clone();
        now(down.map_or(Ok(self.presets.borrow().clone()), Err))
    }

    fn keep(&self, preset: KeptPreset) -> HostFuture<()> {
        let mut kept = self.presets.borrow_mut();
        if (kept.iter()).any(|p| p.id == preset.id && p.version == preset.version) {
            return now(Err(HostError::new(CONFLICT, "kept already")));
        }
        kept.push(preset);
        now(Ok(()))
    }

    fn lease(&self, holder: &str) -> HostFuture<bool> {
        let mut has = self.holder.borrow_mut();
        let ours = has.as_deref().is_none_or(|has| has == holder);
        match ours {
            true => *has = Some(holder.to_owned()),
            false => self.waited.set(self.waited.get() + 1),
        }
        now(Ok(ours))
    }

    fn release(&self, holder: &str) -> HostFuture<()> {
        let mut has = self.holder.borrow_mut();
        if has.as_deref() == Some(holder) {
            *has = None;
        }
        now(Ok(()))
    }
}

fn engine_models(rig: &Rig) {
    let Some(host) = rig.memory() else { return };
    for id in ["local:default", "local:smallest"] {
        host.engine()
            .models()
            .add(isonomic_proto::models::ModelInfo {
                id: id.into(),
                name: id.into(),
                context_length: Some(8_192),
                capabilities: vec!["chat".into()],
                remote: false,
                recommended: false,
            });
    }
}

/// The app: its store, the word its instructions name, and its preset's id,
/// new in each run, since a real engine may keep them.
struct App {
    store: Rc<Kept>,
    word: Rc<RefCell<String>>,
    id: String,
    /// Those sessions ask for by a name of the app's own, and their words.
    others: Rc<RefCell<Vec<(String, String)>>>,
}

impl App {
    /// On the in-memory engine, `rig` also gets the two models `chat`
    /// names: it checks that an app's preset names models that it has.
    fn new(name: &str, rig: &Rig) -> Self {
        engine_models(rig);
        let at = std::time::UNIX_EPOCH
            .elapsed()
            .expect("a clock")
            .as_millis();
        Self {
            store: Rc::default(),
            word: Rc::default(),
            id: format!("features-{name}-{at}"),
            others: Rc::default(),
        }
    }

    /// The app's presets on one window: `chat` with the word, if any. The
    /// word `BROKEN` makes one that no engine takes.
    fn presets(&self, rig: &Rig) -> KeptPresets {
        let (word, id) = (self.word.clone(), self.id.clone());
        let others = self.others.clone();
        let drafts = move |base: String| {
            let draft = |id: &str, word: &str, asked_as: Option<&str>| PresetDraft {
                id: id.to_owned(),
                text: told(&base, id, word),
                hosted: false,
                asked_as: asked_as.map(str::to_owned),
            };
            let mut drafts = vec![draft(&id, &word.borrow(), None)];
            for (id, word) in others.borrow().iter() {
                drafts.push(draft(id, word, Some(id)));
            }
            now(Ok(drafts))
        };
        let wait = |time| tokio::time::sleep(time).boxed_local();
        let store = self.store.clone();
        KeptPresets::new(&rig.app, "chat", Rc::new(drafts), store, Rc::new(wait))
    }

    fn versions(&self) -> Vec<u32> {
        self.store
            .presets
            .borrow()
            .iter()
            .filter(|p| p.id == self.id)
            .map(|p| p.version)
            .collect()
    }
}

/// `chat` under another id, with the word.
fn told(base: &str, id: &str, word: &str) -> String {
    let mut text = base.replacen("id = \"chat\"", &format!("id = \"{id}\""), 1);
    // A small model asks the name back even when it was told it.
    text = text.replacen("\"ask_user\", ", "", 1);
    if !word.is_empty() {
        let told = format!("The person has a dog. Their dog is called {word}.");
        text += &format!("\n[[prompt]]\nid = \"person\"\ntext = \"{told}\"\n");
    }
    if word == "BROKEN" {
        text = text.replacen("class = \"interactive\"", "class = \"no such class\"", 1);
    }
    text
}

/// A session begun on the app's presets, and how many turns it has had.
struct Begun(SessionId, usize);

async fn begin(rig: &Rig) -> Begun {
    begin_as(rig, "chat").await
}

async fn begin_as(rig: &Rig, preset: &str) -> Begun {
    let request = NewSession {
        preset: preset.into(),
        ..NewSession::default()
    };
    let created = within(rig.wait(), rig.sdk.create(request)).await;
    Begun(created.expect("create"), 0)
}

/// Have the dog named, and check which name the session was told: in the
/// request the scripted model got, or in a real model's reply.
async fn knows(rig: &Rig, begun: &mut Begun, word: Option<&str>) {
    let (mut thread, mut updates) = rig.follow(&begun.0, 0).await;
    if begun.1 > 0 {
        let last = begun.1 - 1;
        rig.until(&mut thread, &mut updates, |t| over(t, last))
            .await;
    }
    let ask = "What is my dog called? Answer with its name only.";
    let (session, turn) = (&begun.0, begun.1);
    let sent = within(rig.wait(), rig.sdk.send(session, text(ask))).await;
    sent.expect("send");
    let asks = |t: &Thread| t.turns().get(turn).is_some_and(|t| t.open_ask().is_some());
    rig.until(&mut thread, &mut updates, |t| over(t, turn) || asks(t))
        .await;
    if asks(&thread) {
        // A real model that was told no name may ask for it.
        let stopped = within(rig.wait(), rig.sdk.cancel(session)).await;
        stopped.expect("cancel");
        rig.until(&mut thread, &mut updates, |t| over(t, turn))
            .await;
    }
    begun.1 += 1;
    let said = match last_system_prompt(rig) {
        Some(system) => system,
        None => thread.turns().last().expect("a turn").reply(),
    };
    for name in ["BANANA", "CHERRY"] {
        let told = said.to_uppercase().contains(name);
        let stands = where_it_stands(&thread);
        assert_eq!(told, word == Some(name), "{name} in {said:?}: {stands}");
    }
}

/// The system prompt of the last reply the scripted model was asked for.
fn last_system_prompt(rig: &Rig) -> Option<String> {
    let requests = |memory: &harness_host::MemoryHost| {
        let requests = memory.model.requests.lock();
        let requests = requests.unwrap_or_else(|e| e.into_inner());
        let mut replies = requests.iter().rev();
        let reply = replies.find(|r| r.system.contains("You are Isonomic"));
        reply.expect("a request").system.clone()
    };
    Some(rig.agents()?.with(requests))
}

/// presets.own, presets.new-version, presets.keeps-its-version,
/// presets.given-back
#[test]
fn a_session_keeps_the_instructions_it_began_with_also_after_a_restart() {
    let mut rig = Rig::new();
    let app = App::new("kept", &rig);
    let presets = app.presets(&rig);
    rig.sdk = rig.sdk.clone().with_presets(presets.clone());
    let tell = |word: &str| {
        *app.word.borrow_mut() = word.to_owned();
        presets.refresh();
    };
    rig.run(async {
        tell("BANANA");
        let mut first = begin(&rig).await;
        let mut unasked = begin(&rig).await;
        knows(&rig, &mut first, Some("BANANA")).await;
        assert_eq!(app.versions(), [1]);

        tell("CHERRY");
        let mut second = begin(&rig).await;
        knows(&rig, &mut second, Some("CHERRY")).await;
        knows(&rig, &mut first, Some("BANANA")).await;
        // One that has a turn, with nothing in it of what it was told.
        let mut greeted = begin(&rig).await;
        let (mut thread, mut updates) = rig.follow(&greeted.0, 0).await;
        rig.turn(&greeted.0, &mut thread, &mut updates, "Say hello.")
            .await;
        greeted.1 = 1;
        drop(updates);

        tell("");
        let mut cleared = begin(&rig).await;
        knows(&rig, &mut cleared, None).await;
        assert_eq!(app.versions(), [1, 2, 3], "one version a change");
        assert!(!presets.refused());
        let other = format!("{}-other", app.id);
        (app.others.borrow_mut()).push((other.clone(), "MANGO".to_owned()));
        knows(&rig, &mut begin_as(&rig, &other).await, Some("MANGO")).await;

        let Some(restart) = setting(env::RESTART).filter(|_| !rig.in_memory()) else {
            return;
        };
        let status = std::process::Command::new("sh")
            .args(["-c", &restart])
            .status();
        assert!(status.expect("run the restart command").success());
        connected(rig.shell().expect("a real engine"), rig.wait()).await;
        let listed = within(rig.wait(), rig.app.agents().presets()).await;
        let mut listed = listed.expect("presets").into_iter();
        let stored = listed.any(|p| p.reference.id.as_str() == app.id);
        let mut cleared = begin(&rig).await;
        knows(&rig, &mut cleared, None).await;
        knows(&rig, &mut begin_as(&rig, &other).await, Some("MANGO")).await;
        knows(&rig, &mut unasked, Some("BANANA")).await;
        knows(&rig, &mut greeted, Some("CHERRY")).await;
        assert_eq!(app.versions(), [1, 2, 3], "nothing new was kept");

        // Offering tools writes a session's system prompt again.
        if !stored {
            println!(
                "feature: skipped: this engine forgets presets and opens stored \
                 sessions before they are back: with tools offered, one falls \
                 to the engine's own"
            );
            return;
        }
        for (begun, word) in [(&mut unasked, "BANANA"), (&mut greeted, "CHERRY")] {
            rig.offer(&begun.0, "take_note", false).await;
            knows(&rig, begun, Some(word)).await;
        }
    });
}

/// presets.given-back: an engine that has none of them gets every version,
/// the lowest first, and the newest is the one that runs.
#[test]
fn an_engine_that_forgot_them_gets_every_version_back() {
    let before = Rig::new();
    let app = App::new("back", &before);
    if !before.in_memory() {
        crate::skip!("a real engine is restarted by the scenario before this one");
    }
    let presets = app.presets(&before);
    before.run(async {
        for word in ["BANANA", "CHERRY"] {
            *app.word.borrow_mut() = word.to_owned();
            presets.refresh();
            presets.ready().await.expect("ready");
        }
    });
    let mut after = Rig::new();
    engine_models(&after);
    let presets = app.presets(&after);
    after.sdk = after.sdk.clone().with_presets(presets);
    after.run(async {
        knows(&after, &mut begin(&after).await, Some("CHERRY")).await;
        let given = after.app.agents().presets().await.expect("presets");
        let given = given.iter().find(|p| p.reference.id.as_str() == app.id);
        assert_eq!(given.expect("given back").reference.version, 2);
    });
    let engine = after.memory().expect("in memory").engine();
    let puts = engine
        .calls()
        .into_iter()
        .filter(|c| c.method == "presets.put");
    assert_eq!(puts.count(), 2);
    assert_eq!(app.versions(), [1, 2]);
}

/// presets.refused: offered once, said, and sessions run without it; the
/// next text the engine takes gets past it.
#[test]
fn a_preset_the_engine_refuses_is_offered_once_and_stops_no_session() {
    let mut rig = Rig::new();
    let app = App::new("refused", &rig);
    let presets = app.presets(&rig);
    rig.sdk = rig.sdk.clone().with_presets(presets.clone());
    rig.run(async {
        *app.word.borrow_mut() = "BROKEN".to_owned();
        knows(&rig, &mut begin(&rig).await, None).await;
        assert!(presets.refused());
        presets.refresh();
        knows(&rig, &mut begin(&rig).await, None).await;
        assert_eq!(app.versions(), [1], "the same text is not offered again");

        *app.word.borrow_mut() = "BANANA".to_owned();
        presets.refresh();
        knows(&rig, &mut begin(&rig).await, Some("BANANA")).await;
        assert!(!presets.refused());
        assert_eq!(app.versions(), [1, 2]);
    });
}

/// presets.asked-as: a session gets the preset it asks for by a name of the
/// app's own, also one another window just made, and the app's usual one
/// when the engine refused it.
#[test]
fn a_session_runs_the_preset_it_asks_for() {
    let mut rig = Rig::new();
    let app = App::new("asked", &rig);
    let presets = app.presets(&rig);
    rig.sdk = rig.sdk.clone().with_presets(presets.clone());
    let [cherry, broken] = ["cherry", "broken"].map(|name| format!("{}-{name}", app.id));
    rig.run(async {
        *app.word.borrow_mut() = "BANANA".to_owned();
        presets.ready().await.expect("ready");
        // Nothing here was told that there is another.
        (app.others.borrow_mut()).push((cherry.clone(), "CHERRY".to_owned()));
        knows(&rig, &mut begin_as(&rig, &cherry).await, Some("CHERRY")).await;
        knows(&rig, &mut begin(&rig).await, Some("BANANA")).await;

        (app.others.borrow_mut()).push((broken.clone(), "BROKEN".to_owned()));
        knows(&rig, &mut begin_as(&rig, &broken).await, Some("BANANA")).await;
        assert!(presets.refused_as(&broken));
        assert!(!presets.refused_as(&cherry) && !presets.refused());

        // One the app has no more, which the engine still has.
        app.others.borrow_mut().clear();
        knows(&rig, &mut begin_as(&rig, &cherry).await, Some("BANANA")).await;
    });
}

/// presets.one-window: two windows starting together keep one version.
#[test]
fn two_windows_starting_together_keep_and_give_one_version() {
    let rig = Rig::new();
    let app = App::new("windows", &rig);
    *app.word.borrow_mut() = "BANANA".to_owned();
    let (one, other) = (app.presets(&rig), app.presets(&rig));
    rig.run(async {
        let (a, b, c) = futures::join!(one.ready(), other.ready(), one.ready());
        assert_eq!((a, b, c), (Ok(()), Ok(()), Ok(())));
    });
    assert_eq!(app.versions(), [1]);
    assert!(app.store.waited.get() > 0, "one waited for the other");
    assert!(!one.refused() && !other.refused());
}

/// presets.unread: with the app's store out of reach, sessions run the
/// engine's own preset, and the app's once it answers.
#[test]
fn a_store_out_of_reach_holds_no_session_up() {
    let mut rig = Rig::new();
    let app = App::new("unread", &rig);
    *app.word.borrow_mut() = "BANANA".to_owned();
    *app.store.down.borrow_mut() = Some(HostError::new("sql_error", "The disk is full."));
    rig.sdk = rig.sdk.clone().with_presets(app.presets(&rig));
    rig.run(async {
        knows(&rig, &mut begin(&rig).await, None).await;
        *app.store.down.borrow_mut() = None;
        knows(&rig, &mut begin(&rig).await, Some("BANANA")).await;
    });
}

/// presets.unread: when the engine can no longer run them and the store
/// cannot be read, new sessions run the engine's own. A broken version
/// stands in for a restart that lost them, which this engine cannot do.
#[test]
fn presets_lost_with_the_store_out_of_reach_are_not_asked_for() {
    let mut rig = Rig::new();
    let app = App::new("lost", &rig);
    *app.word.borrow_mut() = "BANANA".to_owned();
    let presets = app.presets(&rig);
    rig.sdk = rig.sdk.clone().with_presets(presets.clone());
    rig.run(async {
        knows(&rig, &mut begin(&rig).await, Some("BANANA")).await;
        let broken = format!("id = \"{}\"\nversion = 2\nclass = \"none\"\n", app.id);
        let put = rig.app.agents().put_preset(&broken).await;
        assert!(put.is_err(), "no engine takes it");
        for code in ["sql_error", "timed_out"] {
            *app.store.down.borrow_mut() = Some(HostError::new(code, "No answer."));
            presets.refresh();
            knows(&rig, &mut begin(&rig).await, None).await;
        }
        // Read again, a higher version gets past the broken one.
        *app.store.down.borrow_mut() = None;
        knows(&rig, &mut begin(&rig).await, Some("BANANA")).await;
        assert!(matches!(app.versions()[..], [1, next] if next > 1));
    });
}

/// presets.stop: a stop stays behind the message it stops while that
/// waits for the presets, also when they change meanwhile, and one in
/// another session waits for nothing.
#[test]
fn a_stop_made_while_a_message_waits_for_the_presets_comes_after_it() {
    let mut rig = Rig::new();
    let app = App::new("stop", &rig);
    let presets = app.presets(&rig);
    rig.sdk = rig.sdk.clone().with_presets(presets.clone());
    rig.run(async {
        let (begun, other) = (begin(&rig).await, begin(&rig).await);
        presets.refresh();
        let sent = rig.sdk.send(&begun.0, text("Write a long story."));
        let changes = async {
            tokio::task::yield_now().await;
            *app.word.borrow_mut() = "BANANA".to_owned();
            presets.refresh();
        };
        let stop = rig.sdk.cancel(&begun.0);
        let (sent, stopped, elsewhere, ()) =
            futures::join!(sent, stop, rig.sdk.cancel(&other.0), changes);
        assert_eq!((sent, stopped, elsewhere), (Ok(()), Ok(()), Ok(())));
    });
    let Some(host) = rig.memory() else { return };
    let calls = host.engine().calls().into_iter().map(|call| call.method);
    let turn: Vec<_> = calls
        .filter(|m| m == "sessions.send" || m == "sessions.cancel")
        .collect();
    assert_eq!(
        turn,
        ["sessions.cancel", "sessions.send", "sessions.cancel"]
    );
}
