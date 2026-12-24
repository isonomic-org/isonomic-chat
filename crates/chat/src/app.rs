// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chat as an Isonomic app: the manifest the window shows and grants, and
//! the root view it mounts.

use conversation_host::files::FILE_LIMIT;
use conversation_host::found::{FOUND, holds, words};
use conversation_host::{
    ActionTarget, HostError, UserActionToken, UserActions, missing_user_action,
};
use conversation_model::schema::CallId;
use conversation_sdk::{KeptPresets, SdkFiles, SdkHost};
use futures::FutureExt as _;
use isonomic_app::settings::{AnySetting, Page};
use isonomic_app::{
    AppContext, Attention, Capabilities, Manifest, ModelAccess, Schema, SearchHit, SqlAccess,
    UserActionError,
};
use isonomic_proto::agents::CallTarget;
use isonomic_proto::manifest::{AgentsAccess, BlobAccess};
use isonomic_proto::permissions::FILES_KIT;
use std::rc::Rc;
use ui::{AnyView, App, AppContext as _, Context, Entity, Global, IntoElement, Render, Window};

use crate::{ChatShell, Place, copy, settings};

/// Chat's app id. Settings and data are keyed by it.
pub const APP_ID: &str = "com.isonomic.chat";

/// Chat's icon on the window's rail: a name in Isonomic UI's icon catalog,
/// which the window loads as `icons/<name>.svg`.
pub const APP_ICON: &str = "chat";

/// The prefix of Chat's deep links.
pub const LINK_PREFIX: &str = "isonomic://chat/";

/// Isonomic Chat, as the window mounts it: `isonomic_app::register::<Chat>()`.
pub struct Chat {
    app: AppContext,
    shell: Entity<ChatShell>,
    /// Links handed over since Chat was last drawn: only then is there a
    /// window to open them in.
    links: Vec<String>,
    /// The chats' ids and titles as they are now, for the window's search.
    titles: Vec<[ui::SharedString; 2]>,
    _titles: ui::Subscription,
}

/// Marks Chat's key bindings as registered, so a second build skips them.
struct KeysBound;

impl Global for KeysBound {}

impl Chat {
    /// What the window gave Chat.
    pub fn context(&self) -> &AppContext {
        &self.app
    }

    /// The shell: sidebar, header, panel and context panel.
    pub fn shell(&self) -> &Entity<ChatShell> {
        &self.shell
    }
}

impl isonomic_app::App for Chat {
    fn manifest() -> Manifest {
        Manifest {
            id: APP_ID.into(),
            name: "Chat".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            icon: APP_ICON.into(),
            // Chat's own sessions, presets and artifacts, and its own schema
            // for what only Chat stores (pins). Of the tool kits, only files:
            // its sessions may work in folders the person links for Chat.
            capabilities: Capabilities {
                agents: Some(AgentsAccess {
                    kits: vec![FILES_KIT.into()],
                    // Chat reads no skills yet, so its chats are offered none.
                    skills: None,
                }),
                // Any model the person has: those on this computer, and the
                // hosted ones of a provider they connected in the window.
                // Connecting one is their opt-in; the window's "Only this
                // device" still turns every hosted model off.
                models: Some(ModelAccess {
                    any: true,
                    remote: true,
                    ..Default::default()
                }),
                sql: Some(SqlAccess::default()),
                // The files the person attaches to a message.
                blobs: Some(BlobAccess {
                    max_bytes: Some(FILE_LIMIT),
                }),
                ..Default::default()
            },
            schemas: vec![Schema {
                name: crate::store::SCHEMA.into(),
            }],
        }
    }

    fn hosts_shell_header() -> bool {
        true
    }

    fn build(cx: AppContext, window: &mut Window, app: &mut App) -> AnyView {
        if !app.has_global::<KeysBound>() {
            crate::init(app);
            app.set_global(KeysBound);
        }
        settings::start(cx.settings(), app);
        let told = settings::Told::default();
        let store = Rc::new(crate::store::SqlStore::new(cx.client().sql()));
        let timer = app.background_executor().clone();
        let presets = KeptPresets::new(
            cx.client(),
            crate::preset::BASE,
            crate::preset::drafts(store.clone(), told.clone()),
            store.clone(),
            Rc::new(move |time| timer.timer(time).boxed_local()),
        );
        let backend = crate::Backend {
            host: Rc::new(
                SdkHost::new(cx.client().agents())
                    .with_presets(presets.clone())
                    .with_models(cx.client().models())
                    .with_user_actions(user_actions(cx.clone()))
                    .with_turn_context(settings::turn_context()),
            ),
            store,
            install_model: Some({
                let app = cx.clone();
                Rc::new(move |model: &str| {
                    app.request(isonomic_app::WindowRequest::InstallModel {
                        model: model.to_owned(),
                    })
                })
            }),
        };
        let shell = app.new(|shell_cx| {
            let mut shell = ChatShell::new(Some(backend), window, shell_cx);
            shell.set_presets(presets, told, shell_cx);
            shell.set_files(Rc::new(SdkFiles::new(cx.client().blobs())), shell_cx);
            shell.on_waiting(attention(cx.clone()), shell_cx);
            shell
        });
        // The window's header sits on Chat's rail; its own rail goes.
        shell.update(app, |shell, shell_cx| {
            shell.host_shell_header(cx.clone(), shell_cx)
        });
        // Open on the composer, so the first key typed is the prompt.
        shell.update(app, |shell, cx| shell.new_chat(window, cx));
        app.new(|chat_cx| Chat {
            app: cx,
            links: Vec::new(),
            titles: Vec::new(),
            _titles: chat_cx.observe(&shell, |chat: &mut Self, shell, cx| {
                let chats = shell.read(cx).sessions().iter();
                chat.titles = chats.map(|c| [c.id.clone(), c.title.clone()]).collect();
            }),
            shell,
        })
        .into()
    }

    fn open_link(&mut self, url: &str) -> bool {
        let known = Place::of(url).is_some();
        if known {
            self.links.push(url.to_owned());
        }
        known
    }

    fn settings() -> Option<Page> {
        Some(settings::page())
    }

    fn all_settings() -> &'static [&'static dyn AnySetting] {
        settings::ALL
    }

    fn run_act(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if id == settings::DELETE_ALL {
            self.shell
                .update(cx, |shell, cx| shell.delete_all_asked(window, cx));
        }
    }

    fn row_note(&self, id: &str, cx: &App) -> Option<String> {
        let (act, ask) = id
            .split_once('/')
            .map_or((id, false), |(act, _)| (act, true));
        let words =
            (act == settings::DELETE_ALL).then(|| self.shell.read(cx).delete_all_words())?;
        // Under the row, only that there is nothing to delete is news.
        words.filter(|words| ask || words == copy::DELETE_ALL_NONE)
    }

    fn search(&mut self, q: &str) -> Vec<SearchHit> {
        let words = words(q);
        if words.is_empty() {
            return Vec::new();
        }
        let titled = self.titles.iter().filter(|[_, title]| holds(title, &words));
        let hits = titled.take(FOUND).map(|[id, title]| SearchHit {
            title: title.to_string(),
            detail: None,
            link: format!("{LINK_PREFIX}s/{id}"),
        });
        hits.collect()
    }
}

impl Render for Chat {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for link in std::mem::take(&mut self.links) {
            let shell = self.shell.clone();
            window.defer(cx, move |window, cx| {
                shell.update(cx, |shell, cx| shell.open_place(&link, window, cx));
            });
        }
        self.shell.clone()
    }
}

/// The mark on the window's rail: on while any chat waits for the person.
fn attention(cx: AppContext) -> crate::OnWaiting {
    Rc::new(move |waiting| {
        cx.set_attention(match u32::try_from(waiting) {
            Ok(0) => Attention::None,
            Ok(waiting) => Attention::Count(waiting),
            Err(_) => Attention::Dot,
        })
    })
}

/// The window's user-action tokens, for the person's decisions, answers and
/// actions. The window gives one only while the person is clicking or
/// pressing a key in Chat; otherwise what they did is not taken, and they
/// are asked to do it again.
fn user_actions(cx: AppContext) -> UserActions {
    Rc::new(move |session, target| {
        // The window's ids are the SDK's revision of the schema's.
        let session = isonomic_proto::agents::SessionId::new(session.as_str());
        let call = |call: &CallId, target| {
            let call = isonomic_proto::agents::CallId::new(call.as_str());
            cx.call_user_action(&session, &call, target)
        };
        let token = match target {
            ActionTarget::Approval(approval) => {
                let approval = isonomic_proto::agents::ApprovalId::new(approval.as_str());
                cx.user_action(&session, &approval)
            }
            ActionTarget::Question(question) => {
                let question = isonomic_proto::agents::QuestionId::new(question.as_str());
                cx.question_user_action(&session, &question)
            }
            ActionTarget::Result(id) => call(id, CallTarget::Result),
            ActionTarget::Action(id) => call(id, CallTarget::Action),
            // A later kind of target has no way to be minted here yet.
            _ => return async { Err(missing_user_action()) }.boxed_local(),
        };
        let again = match target {
            ActionTarget::Approval(_) => "Allow again from this window.",
            _ => "Try again from this window.",
        };
        async move {
            let token = token.await.map_err(|error| {
                let message = match &error {
                    UserActionError::NoUserInput => again.to_owned(),
                    UserActionError::Engine { message, .. } => message.clone(),
                    other => other.to_string(),
                };
                HostError::new(error.code(), message)
            })?;
            Ok(UserActionToken::new(token.as_str()))
        }
        .boxed_local()
    })
}
