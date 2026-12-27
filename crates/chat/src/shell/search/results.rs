// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What search shows for what was typed, as the list asks for it.

use conversation_host::found::{Found, holds, words};
use ui::assets::IconName;
use ui::component::key_hint::KeyHint;
use ui::component::list::{ListDelegate, ListItem, ListState};
use ui::component::look::TextRole as _;
use ui::component::{ActiveTheme as _, Icon, IndexPath, Sizable as _};
use ui::prelude::*;
use ui::{App, Keystroke, Role, SharedString, Task, TestSupportExt as _, WeakEntity, Window, div};

use super::ChatShell;
use crate::demo::SessionSummary;
use crate::shell::Place;
use crate::{copy, icons, metrics};

/// How many chats typing shows by their title at most; half as many more
/// may only say it.
const CHATS: usize = 20;
/// How many projects, and how many artifacts.
const OTHERS: usize = 5;

/// Where a row leads: a place, and in a chat the turn to show.
#[derive(Clone)]
pub(super) enum Go {
    Place(Place, Option<String>),
}

struct Row {
    /// Names it: a chat's is the chat's own id.
    id: SharedString,
    icon: IconName,
    name: SharedString,
    /// The line where the words were said.
    line: Option<SharedString>,
    /// A note at its end.
    note: Option<SharedString>,
    keys: Option<Keystroke>,
    go: Go,
}

impl Row {
    fn new(id: impl Into<SharedString>, icon: IconName, name: SharedString, place: Place) -> Self {
        Self {
            id: id.into(),
            icon,
            name,
            line: None,
            note: None,
            keys: None,
            go: Go::Place(place, None),
        }
    }
}

/// The rows, by group. A group with none is left out.
pub(super) struct Results {
    shell: WeakEntity<ChatShell>,
    groups: Vec<(&'static str, Vec<Row>)>,
    selected: Option<IndexPath>,
    typed: bool,
}

impl Results {
    pub(super) fn new(shell: &ChatShell, cx: &mut Context<ChatShell>) -> Self {
        Self {
            groups: groups(shell, "", &[], cx),
            shell: cx.entity().downgrade(),
            selected: None,
            typed: false,
        }
    }

    #[cfg(feature = "test-support")]
    pub(super) fn ids(&self) -> Vec<SharedString> {
        let rows = self.groups.iter().flat_map(|(_, rows)| rows);
        rows.map(|row| row.id.clone()).collect()
    }

    /// Whether anything is looked for.
    pub(super) fn typed(&self) -> bool {
        self.typed
    }

    fn row(&self, at: IndexPath) -> Option<&Row> {
        self.groups.get(at.section)?.1.get(at.row)
    }

    /// Whether any row has a second line: then every row has the height.
    fn tall(&self) -> bool {
        let mut rows = self.groups.iter().flat_map(|(_, rows)| rows);
        rows.any(|row| row.line.is_some())
    }

    fn place_of(&self, id: &str) -> Option<IndexPath> {
        let mut groups = self.groups.iter().enumerate();
        groups.find_map(|(section, (_, rows))| {
            let row = rows.iter().position(|row| row.id == id)?;
            Some(IndexPath::new(row).section(section))
        })
    }
}

/// Everything that has the words of `typed`, with the chats where they were
/// said.
fn groups(
    shell: &ChatShell,
    typed: &str,
    said: &[Found],
    cx: &App,
) -> Vec<(&'static str, Vec<Row>)> {
    let words = words(typed);
    let now = crate::clock::shown_ms(cx);
    let chat = |chat: &SessionSummary, archived: bool| {
        let place = Place::Chat(chat.id.clone());
        let mut row = Row::new(chat.id.clone(), icons::chat(), chat.title.clone(), place);
        // How long ago the chat was active, such as "2h".
        row.note = match (archived, chat.active_at) {
            (true, _) => Some(copy::archive::ARCHIVED.into()),
            (false, at) => at.map(|at| copy::short_age(now.saturating_sub(at)).into()),
        };
        row
    };
    if words.is_empty() {
        let chats = shell.sessions().iter().map(|one| chat(one, false));
        let new = Place::New(String::new());
        let mut new = Row::new(
            "action:new-chat",
            icons::new_chat(),
            copy::NEW_CHAT.into(),
            new,
        );
        new.keys = Keystroke::parse(crate::NEW_CHAT_KEY).ok();
        let groups = vec![(copy::RECENTS, chats.collect()), (copy::ACTIONS, vec![new])];
        return some(groups);
    }
    let shown = shell.sessions().iter().map(|one| (one, false));
    let away = shell.archived().iter().map(|one| (one, true));
    let every: Vec<(&SessionSummary, bool)> = shown.chain(away).collect();
    let titled = every.iter().filter(|(one, _)| holds(&one.title, &words));
    let mut chats: Vec<Row> = titled.map(|(one, away)| chat(one, *away)).collect();
    let titled = chats.len();
    for found in said {
        let at = chats.iter().position(|row| row.id == found.root);
        let at = at.or_else(|| {
            let (one, away) = every.iter().find(|(one, _)| one.id == found.root)?;
            chats.push(chat(one, *away));
            Some(chats.len() - 1)
        });
        if let Some(row) = at.and_then(|at| chats.get_mut(at)) {
            // A chat is often titled with its first message.
            row.line = (row.name != found.line).then(|| found.line.clone().into());
            let Go::Place(_, turn) = &mut row.go;
            *turn = Some(found.turn.clone());
        }
    }
    // Those that only say it have room of their own: a title on show stays.
    let mut only_said = chats.split_off(titled);
    chats.truncate(CHATS);
    only_said.truncate((CHATS - chats.len()).max(CHATS / 2));
    chats.extend(only_said);
    let projects = shell.projects().iter().filter(|p| holds(&p.name, &words));
    let projects = projects.take(OTHERS).map(|project| {
        let id = SharedString::from(project.id.clone());
        let name = project.name.clone().into();
        let row = format!("project:{id}");
        Row::new(row, icons::project(), name, Place::Project(id))
    });
    let artifacts = shell.all_artifacts().iter().map(|listed| &listed.artifact);
    let artifacts = artifacts.filter(|one| !one.trashed && holds(&one.title, &words));
    let artifacts = artifacts.take(OTHERS).map(|artifact| {
        let id = SharedString::from(artifact.id.clone());
        let icon = icons::artifact(artifact.kind);
        let row = format!("artifact:{id}");
        let title = artifact.title.clone().into();
        Row::new(row, icon, title, Place::Artifact(id))
    });
    let ask = Row::new(
        "action:ask",
        icons::new_chat(),
        copy::new_chat_about(typed).into(),
        Place::New(typed.to_owned()),
    );
    some(vec![
        (copy::CHATS, chats),
        (copy::PROJECTS, projects.collect()),
        (copy::artifacts::ARTIFACTS, artifacts.collect()),
        (copy::ACTIONS, vec![ask]),
    ])
}

fn some(mut groups: Vec<(&'static str, Vec<Row>)>) -> Vec<(&'static str, Vec<Row>)> {
    groups.retain(|(_, rows)| !rows.is_empty());
    groups
}

impl ListDelegate for Results {
    type Item = ListItem;

    fn perform_search(
        &mut self,
        typed: &str,
        window: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Task<()> {
        let Some(shell) = self.shell.upgrade() else {
            return Task::ready(());
        };
        self.groups = groups(shell.read(cx), typed, &[], cx);
        self.typed = !words(typed).is_empty();
        cx.notify();
        let said = shell.read(cx).find_words(typed.to_owned());
        let typed = typed.to_owned();
        cx.spawn_in(window, async move |list, cx| {
            let said = said.await;
            if said.is_empty() {
                return;
            }
            let _ = list.update_in(cx, |list, window, cx| {
                let found = groups(shell.read(cx), &typed, &said, cx);
                let results = list.delegate_mut();
                let on = results.selected.and_then(|at| results.row(at));
                // The first row stays the first, whatever it is now.
                let first = results.selected == Some(IndexPath::default());
                let on = on.filter(|_| !first).map(|row| row.id.clone());
                results.groups = found;
                let at = on.and_then(|id| results.place_of(&id));
                list.set_selected_index(Some(at.unwrap_or_default()), window, cx);
                cx.notify();
            });
        })
    }

    fn sections_count(&self, _: &App) -> usize {
        self.groups.len()
    }

    fn items_count(&self, section: usize, _: &App) -> usize {
        self.groups.get(section).map_or(0, |(_, rows)| rows.len())
    }

    fn render_section_header(
        &mut self,
        section: usize,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Option<impl IntoElement> {
        let (name, _) = self.groups.get(section)?;
        let quiet = cx.theme().muted_foreground;
        let caps = name.to_uppercase();
        let name = div().px_2().pt_2().pb_1().text_eyebrow().child(caps);
        Some(name.text_color(quiet))
    }

    fn render_item(
        &mut self,
        at: IndexPath,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let height = match self.tall() {
            true => metrics::palette_tall_row(),
            false => metrics::palette_row(),
        };
        let row = self.row(at)?;
        let theme = cx.theme();
        // On the selected row's colour, quiet words would be too faint.
        let quiet = match self.selected == Some(at) {
            true => theme.foreground,
            false => theme.muted_foreground,
        };
        let id = format!("command-{}", row.id);
        let label = match &row.line {
            Some(line) => format!("{}: {line}", row.name),
            None => row.name.to_string(),
        };
        let note = row.note.clone().map(|note| {
            div()
                .id(SharedString::from(format!("{id}-meta")))
                .test_support()
                .role(Role::Label)
                .aria_label(note.clone())
                .flex_none()
                .text_xs()
                .text_color(quiet)
                .child(note)
        });
        // The selected row shows the key that opens it.
        let enter = (self.selected == Some(at)).then(|| KeyHint::text("↵", copy::ENTER_KEY));
        let line = row.line.clone();
        let line = line.map(|line| div().truncate().text_xs().text_color(quiet).child(line));
        Some(
            ListItem::new(SharedString::from(id))
                .accessibility_label(label)
                .h(height)
                .px_2()
                .py_0()
                .rounded(cx.theme().radius)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(Icon::new(row.icon).small().text_color(quiet))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(div().truncate().child(row.name.clone()))
                                .children(line),
                        )
                        .children(note)
                        .children(row.keys.clone().map(KeyHint::new))
                        .children(enter),
                ),
        )
    }

    fn set_selected_index(
        &mut self,
        at: Option<IndexPath>,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) {
        self.selected = at;
        cx.notify();
    }

    fn confirm(&mut self, _: bool, window: &mut Window, cx: &mut Context<ListState<Self>>) {
        let Some(go) = self.selected.and_then(|at| self.row(at)) else {
            return;
        };
        let (go, shell) = (go.go.clone(), self.shell.clone());
        // The list is still being changed.
        window.defer(cx, move |window, cx| {
            let _ = shell.update(cx, |shell, cx| shell.run_found(go, window, cx));
        });
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<ListState<Self>>) {
        let shell = self.shell.clone();
        window.defer(cx, move |window, cx| {
            let _ = shell.update(cx, |shell, cx| shell.close_search(window, cx));
        });
    }
}
