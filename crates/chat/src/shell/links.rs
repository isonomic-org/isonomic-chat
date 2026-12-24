// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Links that open a place in Chat: a chat, a project, an artifact, or a new
//! chat with words in its composer. A link names a place and does nothing: it never
//! sends. A place not known yet is asked for once, and opens when the
//! answer comes, unless the person went somewhere else meanwhile.

use ui::base::Root;
use ui::component::WindowExt as _;
use ui::component::input::AnyInputState;
use ui::component::notification::Notification;
use ui::{App, Context, Entity, SharedString, Window};

use super::{ChatShell, Route};
use crate::app::LINK_PREFIX;
use crate::composer::Composer;
use crate::copy;

/// A place a link opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// `s/<session>`: a chat.
    Chat(SharedString),
    /// `p/<project>`: a project's page.
    Project(SharedString),
    /// `a/<artifact>`: an artifact, beside the others.
    Artifact(SharedString),
    /// `new?text=<text>`: home, with the text in the composer.
    New(String),
}

impl Place {
    /// The place `link` names. `None` for a link that is not Chat's, or
    /// that names no place Chat has.
    pub fn of(link: &str) -> Option<Self> {
        let rest = link.strip_prefix(LINK_PREFIX)?;
        // Nothing has a part to go to yet.
        let rest = rest.split_once('#').map_or(rest, |(place, _)| place);
        let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
        let path = path.strip_suffix('/').unwrap_or(path);
        if path == "new" {
            let mut fields = form_urlencoded::parse(query.as_bytes());
            let text = fields.find(|(name, _)| name == "text");
            return Some(Self::New(text.map_or_else(String::new, |(_, text)| {
                text.replace('\0', "").trim().to_owned()
            })));
        }
        let (kind, id) = path.split_once('/')?;
        let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':');
        if id.is_empty() || !id.chars().all(plain) {
            return None;
        }
        let id = SharedString::from(id.to_owned());
        match kind {
            "s" => Some(Self::Chat(id)),
            "p" => Some(Self::Project(id)),
            "a" => Some(Self::Artifact(id)),
            _ => None,
        }
    }

    /// The list it is in.
    fn listing(&self) -> Listing {
        match self {
            Self::Project(_) => Listing::Projects,
            Self::Artifact(_) => Listing::Artifacts,
            _ => Listing::Chats,
        }
    }
}

/// A list a place may be in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Listing {
    Chats,
    Projects,
    Artifacts,
}

fn say_gone(place: &Place, window: &mut Window, cx: &mut Context<ChatShell>) {
    let gone = match place.listing() {
        Listing::Projects => copy::projects::GONE,
        Listing::Artifacts => copy::artifacts::GONE,
        Listing::Chats => copy::CHAT_GONE,
    };
    window.push_notification(Notification::info(gone), cx);
}

/// Whether the window can hold dialogs and fields of Isonomic UI's. One a
/// host opens only to test an app in cannot.
pub(super) fn has_layers(window: &Window) -> bool {
    window.root::<Root>().flatten().is_some()
}

/// The field that has the keyboard, and what is in it.
fn field_now(window: &mut Window, cx: &mut App) -> Option<(AnyInputState, SharedString)> {
    if !has_layers(window) {
        return None;
    }
    let field = window.focused_input(cx)?;
    let text = field.value(cx);
    Some((field, text))
}

/// A place that was not known when its link was opened.
pub(super) struct Awaited {
    place: Place,
    /// Where the person was.
    from: Route,
    /// What was typed there.
    typed: SharedString,
    /// The field that had the keyboard, and what was in it.
    field: Option<(AnyInputState, SharedString)>,
    /// How many answers there were before the one it waits for.
    answers: u64,
}

impl ChatShell {
    /// Open the place a link names. `false` when it names none of Chat's.
    pub fn open_place(&mut self, link: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(place) = Place::of(link) else {
            return false;
        };
        self.awaited = None;
        let busy = self.is_busy(window, cx);
        // What is open over the screen would hide the place. Closing a
        // dialog answers it with no.
        if has_layers(window) && window.has_active_dialog(cx) {
            window.close_all_dialogs(cx);
            (self.confirming, self.confirming_all) = (None, false);
        }
        self.close_search(window, cx);
        let there = self.go_to(&place, window, cx);
        if busy {
            self.rest_keyboard(window, cx);
        }
        if there {
            return true;
        }
        if self.backend.is_none() {
            say_gone(&place, window, cx);
            return true;
        }
        // It may have been made elsewhere since the last answer, and since
        // the one on its way was written.
        match place.listing() {
            Listing::Projects => self.load_projects(cx),
            Listing::Artifacts => self.load_artifacts(cx),
            Listing::Chats => self.reload(cx),
        }
        self.awaited = Some(Awaited {
            answers: self.answers(&place),
            from: self.route.clone(),
            typed: self.typed(window, cx).0,
            field: field_now(window, cx),
            place,
        });
        cx.notify();
        true
    }

    /// Open the place a link waits for, once the answer is there. Called
    /// as Chat is drawn, which every answer makes it do.
    pub(super) fn open_awaited(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_due(window, cx) {
            return;
        }
        let shell = cx.entity().downgrade();
        window.defer(cx, move |window, cx| {
            let _ = shell.update(cx, |shell, cx| {
                // A newer link may have taken its place since the draw.
                if !shell.is_due(window, cx) {
                    return;
                }
                let Some(awaited) = shell.awaited.take() else {
                    return;
                };
                if !shell.is_where(&awaited, window, cx) {
                    return;
                }
                let busy = shell.is_busy(window, cx);
                if !shell.go_to(&awaited.place, window, cx) {
                    say_gone(&awaited.place, window, cx);
                } else if busy {
                    shell.rest_keyboard(window, cx);
                }
            });
        });
    }

    /// Whether the wait is over: the answer came, or the person moved on.
    fn is_due(&self, window: &mut Window, cx: &mut App) -> bool {
        self.awaited.as_ref().is_some_and(|awaited| {
            let answered = self.answered(&awaited.place);
            let new = self.answers(&awaited.place) > awaited.answers;
            (answered && new) || !self.is_where(awaited, window, cx)
        })
    }

    /// Whether the person is still where the link was opened, and has not
    /// typed there, opened a dialog or gone to another field since: a late
    /// answer takes nobody from their words.
    fn is_where(&self, awaited: &Awaited, window: &mut Window, cx: &mut App) -> bool {
        let (typed, in_composer) = self.typed(window, cx);
        if self.route != awaited.from || typed != awaited.typed {
            return false;
        }
        if self.is_searching() || (has_layers(window) && window.has_active_dialog(cx)) {
            return false;
        }
        // The composer on screen may take the keyboard on its own, as Chat
        // starts; what is typed in it was looked at above.
        let field = field_now(window, cx);
        in_composer || field.is_none() || field == awaited.field
    }

    /// What is typed in the composer on screen, and whether it has the
    /// keyboard.
    fn typed(&self, window: &Window, cx: &App) -> (SharedString, bool) {
        let own = |composer: &Entity<Composer>| {
            let composer = composer.read(cx);
            (composer.text(cx), composer.is_focused(window, cx))
        };
        let there = match &self.route {
            Route::Session(id) => self.threads.get(id).map(|thread| {
                let thread = thread.read(cx);
                (
                    thread.composer_text(cx),
                    thread.composer_is_focused(window, cx),
                )
            }),
            Route::Project(id) => self.projects.composer(id).map(own),
            _ => Some(own(&self.composer)),
        };
        there.unwrap_or_default()
    }

    /// The host named a chat a link was opened from.
    pub(super) fn link_from_named(&mut self, was: &SharedString, named: &SharedString) {
        if let Some(awaited) = &mut self.awaited
            && awaited.from == Route::Session(was.clone())
        {
            awaited.from = Route::Session(named.clone());
        }
    }

    /// The list a link waits for was refused for good: whoever asks again
    /// later is not taken to an old link.
    pub(super) fn link_refused(&mut self, listing: Listing) {
        if (self.awaited.as_ref()).is_some_and(|awaited| awaited.place.listing() == listing) {
            self.awaited = None;
        }
    }

    /// Whether the person is in the middle of something: a dialog, the
    /// search, or a field with words in it.
    fn is_busy(&self, window: &mut Window, cx: &mut App) -> bool {
        // What one link left without a field stays so for the next.
        (self.rested && self.focus_handle.is_focused(window))
            || self.is_searching()
            || (has_layers(window) && window.has_active_dialog(cx))
            || field_now(window, cx).is_some_and(|(_, text)| !text.trim().is_empty())
    }

    /// Give the keyboard to no field. The Enter a busy person was about to
    /// press would otherwise send what a link just put in the composer.
    fn rest_keyboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.rested = true;
        self.projects.leave_keyboard();
        window.focus(&self.focus_handle, cx);
    }

    /// Go to a place that is known, ready to type there.
    pub(super) fn go_to(
        &mut self,
        place: &Place,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match place {
            Place::Chat(id) => {
                if self.archived().iter().any(|chat| chat.id == *id) {
                    // It is read once it is restored.
                    self.open_archived(cx);
                    return true;
                }
                if !self.is_listed(id) {
                    return false;
                }
                self.open_session(id.clone(), window, cx);
                if let Some(thread) = self.threads.get(id).cloned() {
                    thread.update(cx, |thread, cx| thread.focus_composer(window, cx));
                }
            }
            Place::Project(id) => {
                if !self.projects().iter().any(|project| project.id == **id) {
                    return false;
                }
                self.open_project(id, cx);
            }
            Place::Artifact(id) => return self.go_to_artifact(id, cx),
            Place::New(text) => {
                self.new_chat(window, cx);
                // What the person typed there stays.
                let draft = self.draft(cx);
                let text = match (draft.trim().is_empty(), text.is_empty()) {
                    (_, true) => return true,
                    (true, false) => text.clone(),
                    (false, false) => format!("{draft}\n{text}"),
                };
                self.set_draft(&text, window, cx);
            }
        }
        true
    }

    fn is_listed(&self, id: &SharedString) -> bool {
        self.sessions.iter().any(|session| session.id == *id)
    }

    /// Whether nothing of the list a place is in is still to come.
    fn answered(&self, place: &Place) -> bool {
        match place {
            Place::Project(_) | Place::Artifact(_) => true,
            // One that is not listed may be archived.
            Place::Chat(id) if !self.archive_read() && !self.is_listed(id) => false,
            _ => self.loaded && !self.reloading && self.load_error.is_none(),
        }
    }

    /// How often the list a place is in has come.
    fn answers(&self, place: &Place) -> u64 {
        match place.listing() {
            Listing::Projects => self.projects.answers(),
            Listing::Artifacts => self.artifacts.answers(),
            Listing::Chats => self.loads,
        }
    }
}
