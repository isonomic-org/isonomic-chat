// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Artifacts an app keeps: documents, code, tables and pages the model
//! makes with the app's own tools, each with every version it has had.
//!
//! [`Artifacts`] is the one way to them, for the tools
//! ([`Artifacts::tools`]) and for the person's own actions. Where they are
//! kept is an [`ArtifactStore`]: the app's database, or memory.
//!
//! Nothing is lost and nothing is done twice. Every write has a number of
//! its own in its artifact, so one made from an older reading is refused
//! and made again from the new one, and it carries the call it answers, so
//! a call that runs again is answered with what it wrote the first time.
//!
//! They are not the engine's artifacts
//! ([`ArtifactRef`](conversation_model::ArtifactRef)), which live in a
//! session's log.

mod all;
mod edit;
mod memory;
mod person;
mod tools;

pub use all::{ListedArtifact, PREVIEW};
pub use edit::Edit;
pub use memory::MemoryArtifacts;
pub use person::CHANGED;
pub use tools::{CHANGE_ARTIFACT, MADE, MAKE_ARTIFACT, Made, READ_ARTIFACT, READ_LIMIT};
pub(crate) use tools::{kind as tool_type, number, object as tool_object};

use crate::{ConversationHost, HostError, HostFuture, SessionEntry, SessionQuery};
use conversation_model::schema::SessionId;
use futures::FutureExt as _;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures::lock::Mutex;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{BuildHasher as _, RandomState};
use std::rc::Rc;

/// The most bytes one version may have.
pub const ARTIFACT_LIMIT: usize = 200 * 1024;
/// The most characters a title may have; a longer one is cut.
pub const TITLE_LIMIT: usize = 120;

/// The error code of a text over [`ARTIFACT_LIMIT`].
pub const TOO_LONG: &str = "too_long";
/// The error code of an artifact or version that is not there, or not the
/// session's.
pub const NOT_FOUND: &str = "not_found";
/// The error code of a change that does not fit the text.
pub const NO_MATCH: &str = "no_match";
/// The error code of a call the tool cannot read.
pub const BAD_INPUT: &str = "tool.bad_input";

/// What kind of thing an artifact is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtifactKind {
    /// Markdown.
    Document,
    /// Source code.
    Code,
    /// Comma-separated values.
    Table,
    /// HTML. Shown as text: nothing the model writes is run.
    Page,
}

impl ArtifactKind {
    /// Every kind.
    pub const ALL: [ArtifactKind; 4] = [Self::Document, Self::Code, Self::Table, Self::Page];

    /// Its name, as the model and the store have it.
    pub fn id(self) -> &'static str {
        match self {
            Self::Document => "document",
            Self::Code => "code",
            Self::Table => "table",
            Self::Page => "page",
        }
    }

    /// The kind of that name.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.id() == id)
    }
}

/// An artifact, without its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptArtifact {
    /// Its id.
    pub id: String,
    /// The session it was made in.
    pub session: Option<SessionId>,
    /// What it is.
    pub kind: ArtifactKind,
    /// Its title.
    pub title: String,
    /// The language of its code.
    pub language: Option<String>,
    /// Its newest version, from 1.
    pub latest: u32,
    /// How many writes it has had.
    pub writes: u32,
    /// Whether the person put it in the trash.
    pub trashed: bool,
}

/// Who made a version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Author {
    /// The model, with a tool.
    Model,
    /// The person.
    Person,
}

/// One version, without its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptVersion {
    /// Its number, from 1.
    pub version: u32,
    /// Who made it.
    pub made_by: Author,
    /// The session it was made in, if the model made it.
    pub session: Option<SessionId>,
    /// The turn it was made in, likewise.
    pub turn: Option<String>,
    /// What to say about it, such as which version it restores.
    pub note: Option<String>,
    /// When it was made, in milliseconds since the epoch.
    pub made_at: u64,
}

/// One write: a new version, or a new text for the newest one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArtifactWrite {
    /// The artifact's id.
    pub artifact: String,
    /// Its number, one above the writes the artifact had when it was read.
    pub write: u32,
    /// The version it writes. Its `made_at` is the store's to set.
    pub version: KeptVersion,
    /// Whether that version is there already and gets this text instead.
    pub over: bool,
    /// The whole text.
    pub body: String,
    /// The call it answers, unique to it.
    pub call: Option<String>,
}

/// Where artifacts are kept. A write is all or nothing.
pub trait ArtifactStore {
    /// An artifact.
    fn get(&self, id: &str) -> HostFuture<Option<KeptArtifact>>;
    /// One version and its text.
    fn read(&self, id: &str, version: u32) -> HostFuture<Option<(KeptVersion, String)>>;
    /// Every version, oldest first.
    fn versions(&self, id: &str) -> HostFuture<Vec<KeptVersion>>;
    /// The artifact and the version a call wrote, if it wrote.
    fn written(&self, call: &str) -> HostFuture<Option<(KeptArtifact, u32)>>;
    /// Keep a new artifact with its first write.
    fn make(&self, artifact: KeptArtifact, write: ArtifactWrite) -> HostFuture<()>;
    /// Keep a write. Refused when the artifact has a write of that number
    /// already, or any artifact one of that call.
    fn write(&self, write: ArtifactWrite) -> HostFuture<()>;
    /// All of them, those in the trash too, the last changed first.
    fn all(&self) -> HostFuture<Vec<ListedArtifact>>;
    /// Give one another title.
    fn rename(&self, id: &str, title: &str) -> HostFuture<()>;
    /// Put one in the trash, or take it out. Its text and its age stay;
    /// it counts as a write, so that one from before is refused.
    fn trash(&self, id: &str, trashed: bool) -> HostFuture<()>;
    /// Delete one that is in the trash, with all it has. One that is not
    /// there stays.
    fn delete(&self, id: &str) -> HostFuture<()>;
}

/// Whether a session (the first) may read and change what another made.
/// Asked at each call, and never for a session's own.
pub type Reach = Rc<dyn Fn(SessionId, SessionId) -> HostFuture<bool>>;

/// Lets a session reach what the sessions it was forked from made: an
/// edited message goes on in a fork, with the same artifacts before it.
pub fn forks_reach(host: Rc<dyn ConversationHost>) -> Reach {
    Rc::new(move |session, made_in| {
        let host = host.clone();
        async move {
            let sessions = every_session(&*host).await?;
            Ok(origins(&sessions, &session).contains(&made_in))
        }
        .boxed_local()
    })
}

/// Every session the host has, the archived ones too.
pub async fn every_session(host: &dyn ConversationHost) -> Result<Vec<SessionEntry>, HostError> {
    let mut listed = host.list(SessionQuery::default()).await?;
    let archived = SessionQuery {
        archived: true,
        ..Default::default()
    };
    listed.extend(host.list(archived).await?);
    Ok(listed)
}

/// A session, then the one it was forked from, and so on to the first.
pub fn origins(sessions: &[SessionEntry], session: &SessionId) -> Vec<SessionId> {
    let mut found = vec![session.clone()];
    let mut at = session;
    // One step a session at most, whatever the list says.
    for _ in 0..sessions.len() {
        let entry = sessions.iter().find(|entry| entry.id == *at);
        let Some((parent, _)) = entry.and_then(|entry| entry.forked_from.as_ref()) else {
            break;
        };
        found.push(parent.clone());
        at = parent;
    }
    found
}

/// Where a call to a tool comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caller {
    /// The session.
    pub session: SessionId,
    /// The turn it belongs to, when known.
    pub turn: Option<String>,
    /// A key for the call, unique among all calls.
    pub call: String,
}

/// What to make.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    /// What it is.
    pub kind: ArtifactKind,
    /// Its title.
    pub title: String,
    /// The language of its code.
    pub language: Option<String>,
    /// Its text.
    pub body: String,
}

/// How to change a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// Replace pieces of it, in order; all of them or none.
    Edits(Vec<Edit>),
    /// Add to its end.
    Append(String),
    /// Replace all of it.
    Content(String),
}

struct Inner {
    store: Rc<dyn ArtifactStore>,
    reach: Reach,
    /// One write at a time: the calls of one step run together, and each
    /// must read what the one before it wrote.
    writing: Mutex<()>,
    listeners: RefCell<Vec<UnboundedSender<String>>>,
    /// What each session read of an artifact.
    seen: RefCell<HashMap<(SessionId, String), person::Seen>>,
    /// The last write by the person, by artifact.
    by_hand: RefCell<HashMap<String, u32>>,
    /// The person's writes whose answer was lost, by artifact: which each
    /// would be, and its text.
    unheard: RefCell<HashMap<String, Vec<(u32, String)>>>,
}

/// The artifacts an app keeps. A clone is the same ones.
#[derive(Clone)]
pub struct Artifacts(Rc<Inner>);

impl Artifacts {
    /// Those in `store`. A session changes its own, and those `reach`
    /// lets it.
    pub fn new(store: Rc<dyn ArtifactStore>, reach: Reach) -> Self {
        Self(Rc::new(Inner {
            store,
            reach,
            writing: Mutex::new(()),
            listeners: RefCell::default(),
            seen: RefCell::default(),
            by_hand: RefCell::default(),
            unheard: RefCell::default(),
        }))
    }

    /// The id of each artifact written from now on, here.
    pub fn changes(&self) -> UnboundedReceiver<String> {
        let (sender, changes) = unbounded();
        self.0.listeners.borrow_mut().push(sender);
        changes
    }

    /// An artifact, for the person.
    pub fn get(&self, id: &str) -> HostFuture<Option<KeptArtifact>> {
        self.0.store.get(id)
    }

    /// Its versions, oldest first.
    pub fn versions(&self, id: &str) -> HostFuture<Vec<KeptVersion>> {
        self.0.store.versions(id)
    }

    /// The text of one version, for the person.
    pub async fn body(&self, id: &str, version: u32) -> Result<String, HostError> {
        let read = self.0.store.read(id, version).await?;
        read.map(|(_, body)| body).ok_or_else(no_version)
    }

    /// An artifact, if it is there and `session` may reach it.
    async fn reached(&self, session: &SessionId, id: &str) -> Result<KeptArtifact, HostError> {
        let Some(artifact) = self.0.store.get(id).await? else {
            return Err(missing());
        };
        let made_in = artifact.session.clone().ok_or_else(missing)?;
        if made_in != *session && !(self.0.reach)(session.clone(), made_in).await? {
            return Err(missing());
        }
        if artifact.trashed {
            return Err(HostError::new(NOT_FOUND, all::TRASHED));
        }
        Ok(artifact)
    }

    /// What a call wrote, if it did: it runs again after a restart, in
    /// another window, or when its answer was lost.
    async fn written(&self, by: &Caller) -> Result<Option<Made>, HostError> {
        let written = self.0.store.written(&by.call).await?;
        Ok(written.map(|(artifact, version)| {
            // Perhaps not written here, so nothing here was told.
            self.tell(&artifact.id);
            Made::of(&artifact, version)
        }))
    }

    async fn make(&self, by: &Caller, draft: Draft) -> Result<Made, HostError> {
        let title: String = draft.title.trim().chars().take(TITLE_LIMIT).collect();
        if title.is_empty() || draft.body.trim().is_empty() {
            return Err(HostError::new(BAD_INPUT, "It needs a title and content."));
        }
        fits(&draft.body)?;
        let _writing = self.0.writing.lock().await;
        if let Some(made) = self.written(by).await? {
            return Ok(made);
        }
        let artifact = KeptArtifact {
            id: new_id(),
            session: Some(by.session.clone()),
            kind: draft.kind,
            title,
            language: draft.language.filter(|l| !l.trim().is_empty()),
            latest: 1,
            writes: 1,
            trashed: false,
        };
        let write = by.write(&artifact, 1, 1, false, draft.body);
        if let Err(error) = self.0.store.make(artifact.clone(), write).await {
            // An answer that never came, or another window with this call.
            return self.written(by).await?.ok_or(error);
        }
        self.tell(&artifact.id);
        Ok(Made::of(&artifact, 1))
    }

    async fn change(&self, by: &Caller, id: &str, change: &Change) -> Result<Made, HostError> {
        let _writing = self.0.writing.lock().await;
        let mut refused = None;
        for _ in 0..3 {
            if let Some(made) = self.written(by).await? {
                return Ok(made);
            }
            let artifact = self.reached(&by.session, id).await?;
            // Only a write made meanwhile is a reason to try again.
            if refused
                .as_ref()
                .is_some_and(|(_, writes)| *writes == artifact.writes)
            {
                break;
            }
            let read = self.0.store.read(id, artifact.latest).await?;
            let (newest, body) = read.ok_or_else(missing)?;
            // A whole new text would undo what the person did unseen.
            let whole = matches!(change, Change::Content(_));
            if whole && !self.has_seen(&by.session, &artifact).await? {
                return Err(HostError::new(CHANGED, person::UNSEEN));
            }
            let changed = edit::apply(&body, change)?;
            fits(&changed)?;
            if changed.trim().is_empty() {
                return Err(HostError::new(BAD_INPUT, "Nothing would be left of it."));
            }
            if changed == body {
                return Ok(Made::of(&artifact, artifact.latest));
            }
            // One version a turn, however many calls it took.
            let over = newest.made_by == Author::Model
                && newest.session.as_ref() == Some(&by.session)
                && newest.turn.is_some()
                && newest.turn == by.turn;
            let version = artifact.latest + u32::from(!over);
            let write = by.write(&artifact, artifact.writes + 1, version, over, changed);
            match self.0.store.write(write).await {
                Ok(()) => {
                    self.tell(id);
                    return Ok(Made::of(&artifact, version));
                }
                Err(error) => refused = Some((error, artifact.writes)),
            }
        }
        Err(refused.map_or_else(missing, |(error, _)| error))
    }

    fn tell(&self, id: &str) {
        let mut listeners = self.0.listeners.borrow_mut();
        listeners.retain(|listener| listener.unbounded_send(id.to_owned()).is_ok());
    }
}

impl Caller {
    fn write(
        &self,
        artifact: &KeptArtifact,
        write: u32,
        version: u32,
        over: bool,
        body: String,
    ) -> ArtifactWrite {
        ArtifactWrite {
            artifact: artifact.id.clone(),
            write,
            version: KeptVersion {
                version,
                made_by: Author::Model,
                session: Some(self.session.clone()),
                turn: self.turn.clone(),
                note: None,
                made_at: 0,
            },
            over,
            body,
            call: Some(self.call.clone()),
        }
    }
}

/// A new id: 16 random bytes, as hex.
pub fn new_id() -> String {
    let random = || RandomState::new().hash_one(std::time::Instant::now());
    format!("{:016x}{:016x}", random(), random())
}

fn fits(body: &str) -> Result<(), HostError> {
    if body.len() <= ARTIFACT_LIMIT {
        return Ok(());
    }
    let limit = ARTIFACT_LIMIT / 1024;
    let message = format!("It would be over {limit} KB. Make it shorter, or split it in two.");
    Err(HostError::new(TOO_LONG, message))
}

fn missing() -> HostError {
    HostError::new(NOT_FOUND, "No artifact here has that id.")
}

fn no_version() -> HostError {
    HostError::new(NOT_FOUND, "It has no such version.")
}
