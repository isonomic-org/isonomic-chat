// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Artifacts screen: found by kind and by title, opened beside the
//! list, renamed, copied, put in the trash and deleted; back to the chat
//! one was made in, and there from a link.

use super::{Opened, TEXT, made, text};
use conversation_host::kept::{ArtifactKind, ArtifactWrite, Author, KeptArtifact, KeptVersion};
use conversation_host::{HostError, ScriptedHost};
use conversation_model::schema::SessionId;
use isonomic_chat::store::{MemoryStore, Store as _};
use isonomic_chat::{ArtifactTab, ChatShell, Route};
use std::rc::Rc;
use ui::component::WindowExt as _;
use ui::test::TestWindowExt as _;
use ui::{Context, SharedString, TestAppContext, Window};

impl Opened {
    pub(super) fn on_shell<R>(
        &self,
        cx: &mut TestAppContext,
        act: impl FnOnce(&mut ChatShell, &mut Window, &mut Context<ChatShell>) -> R,
    ) -> R {
        let shell = self.shell.clone();
        self.act(cx, |window, cx| {
            shell.update(cx, |shell, cx| act(shell, window, cx))
        })
    }

    pub(super) fn titles(&self, cx: &mut TestAppContext) -> Vec<String> {
        cx.update(|cx| {
            let shown = self.shell.read(cx).shown_artifacts(cx);
            shown.iter().map(|l| l.artifact.title.clone()).collect()
        })
    }

    pub(super) fn route(&self, cx: &mut TestAppContext) -> Route {
        cx.update(|cx| self.shell.read(cx).route().clone())
    }

    /// Pick an item of a tile's menu.
    pub(super) fn menu(&self, cx: &mut TestAppContext, id: &str, item: &'static str) {
        self.click(cx, SharedString::from(format!("artifact-menu-{id}")));
        self.click(cx, item);
    }
}

pub(super) fn start(cx: &mut TestAppContext) -> (ScriptedHost, Rc<MemoryStore>) {
    cx.update(|cx| {
        ui::init(cx);
        isonomic_chat::init(cx);
    });
    (ScriptedHost::new(), Rc::new(MemoryStore::default()))
}

/// One kept without a chat's help.
pub(super) fn keep(store: &MemoryStore, id: &str, kind: ArtifactKind, title: &str, session: &str) {
    let session = Some(SessionId::new(session));
    let artifact = KeptArtifact {
        id: id.into(),
        session: session.clone(),
        kind,
        title: title.into(),
        language: None,
        latest: 1,
        writes: 1,
        trashed: false,
    };
    let write = ArtifactWrite {
        artifact: id.into(),
        write: 1,
        version: KeptVersion {
            version: 1,
            made_by: Author::Model,
            session,
            turn: None,
            note: None,
            made_at: 0,
        },
        over: false,
        body: TEXT.into(),
        call: None,
    };
    futures::executor::block_on(store.artifacts().make(artifact, write)).expect("kept");
}

/// chat.artifacts-page
#[ui::test]
fn artifacts_are_found_opened_and_lead_back_to_their_chat(cx: &mut TestAppContext) {
    let (host, store) = start(cx);
    let chat = Opened::new(cx, &host, &store);
    let draft = [
        ("title", "Launch plan"),
        ("kind", "document"),
        ("content", TEXT),
    ];
    let plan = made(&chat.turn(cx, "make_artifact", text(&draft))).id;
    let draft = [
        ("title", "Costs"),
        ("kind", "table"),
        ("content", "a,b\n1,2"),
    ];
    let costs = made(&chat.turn(cx, "make_artifact", text(&draft))).id;
    let session = chat.route(cx);
    keep(
        &store,
        "lost",
        ArtifactKind::Code,
        "Script",
        "a chat that is gone",
    );

    chat.click(cx, "chat-artifacts");
    assert_eq!(chat.route(cx), Route::Artifacts);
    assert_eq!(chat.titles(cx), ["Script", "Costs", "Launch plan"]);
    chat.on_shell(cx, |shell, _, cx| {
        shell.show_artifacts(ArtifactTab::Kind(ArtifactKind::Table), cx)
    });
    assert_eq!(chat.titles(cx), ["Costs"]);
    chat.on_shell(cx, |shell, _, cx| {
        shell.show_artifacts(ArtifactTab::All, cx)
    });
    chat.on_shell(cx, |shell, window, cx| {
        let field = shell.artifacts_search().expect("drawn").clone();
        field.update(cx, |field, cx| field.set_value(" PLAN ", window, cx));
    });
    assert_eq!(chat.titles(cx), ["Launch plan"]);

    // Beside the list, in the panel its chat has too.
    chat.click(cx, SharedString::from(format!("artifact-tile-{plan}")));
    assert!(chat.sees(cx, "second_pane_detail"));
    // The artifact's panel brings its own header; Chat adds none. It
    // shares the width with the conversation.
    assert!(!chat.sees(cx, "second_pane_header"));
    let (conversation, detail) = chat.act(cx, |window, _| {
        let width = |id: &'static str| window.find(id).bounds().size.width;
        (width("conversation_pane"), width("second_pane_detail"))
    });
    assert!(
        (conversation - detail).abs() <= ui::px(1.),
        "{conversation:?} {detail:?}"
    );
    assert_eq!(chat.shown(cx, &plan), Some((1, Some(TEXT.into()))));
    assert!(chat.sees(cx, "artifact-edit"));

    // A chat that is gone has nothing to go back to.
    let gone = cx.update(|cx| chat.shell.read(cx).chat_of_artifact("lost").cloned());
    assert_eq!(gone, None);
    chat.menu(cx, &plan, "artifact-chat");
    assert_eq!(chat.route(cx), session);
    assert!(!chat.sees(cx, "second_pane_detail"), "closed with the list");

    // From a link, in a window that has not read them.
    let later = Opened::new(cx, &host, &store);
    let link = format!("isonomic://chat/a/{costs}");
    later.on_shell(cx, |shell, window, cx| shell.open_place(&link, window, cx));
    assert_eq!(later.route(cx), Route::Artifacts);
    let open = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let open = later.shell.read(cx).open_artifact_id();
            open.map(str::to_owned)
        })
    };
    assert_eq!(open(cx), Some(costs));
    // One nobody has: they stay where they are.
    let link = "isonomic://chat/a/none";
    later.on_shell(cx, |shell, window, cx| {
        shell.new_chat(window, cx);
        shell.open_place(link, window, cx)
    });
    assert_eq!(later.route(cx), Route::Home);
    let said = later.act(cx, |window, cx| window.notifications(cx).len());
    assert_eq!(said, 1, "and are told");
}

/// chat.artifacts-trash
#[ui::test]
fn one_is_renamed_copied_trashed_and_deleted_for_good(cx: &mut TestAppContext) {
    let (host, store) = start(cx);
    keep(&store, "plan", ArtifactKind::Document, "Plan", "s1");
    let chat = Opened::new(cx, &host, &store);
    chat.on_shell(cx, |shell, _, cx| shell.open_artifacts(cx));

    chat.menu(cx, "plan", "artifact-rename");
    chat.act(cx, |window, cx| window.press("end", cx));
    cx.simulate_input(chat.window.into(), " B");
    chat.act(cx, |window, cx| window.press("enter", cx));
    assert_eq!(chat.titles(cx), ["Plan B"]);
    chat.menu(cx, "plan", "artifact-duplicate");
    assert_eq!(chat.titles(cx), ["Plan B copy", "Plan B"]);

    // Into the trash with it open: its panel closes.
    chat.on_shell(cx, |shell, _, cx| shell.open_artifact("plan", cx));
    chat.menu(cx, "plan", "artifact-trash");
    assert_eq!(chat.titles(cx), ["Plan B copy"]);
    assert!(!chat.sees(cx, "second_pane_detail"));
    chat.on_shell(cx, |shell, _, cx| {
        shell.show_artifacts(ArtifactTab::Trash, cx)
    });
    assert_eq!(chat.titles(cx), ["Plan B"]);
    // There it is only read, and its panel takes it out as well.
    chat.on_shell(cx, |shell, _, cx| shell.open_artifact("plan", cx));
    assert!(!chat.sees(cx, "artifact-edit"));
    chat.click(cx, "artifact-untrash");
    assert_eq!(chat.titles(cx), Vec::<String>::new());
    chat.on_shell(cx, |shell, _, cx| shell.trash_artifact("plan", true, cx));

    // Deleted only once the person said so, and then it is nowhere.
    chat.menu(cx, "plan", "artifact-delete");
    chat.act(cx, |window, cx| window.press("escape", cx));
    assert_eq!(chat.titles(cx), ["Plan B"]);
    chat.menu(cx, "plan", "artifact-delete");
    chat.act(cx, |window, cx| window.press("enter", cx));
    assert_eq!(chat.titles(cx), Vec::<String>::new());
    let kept = store.artifacts();
    let read = |id: &str| futures::executor::block_on(kept.get(id)).expect("read");
    assert_eq!(read("plan"), None);
    let all = futures::executor::block_on(kept.all()).expect("read");
    assert_eq!(all.len(), 1);
}

/// chat.artifacts-refused
#[ui::test]
fn a_change_that_was_refused_is_not_left_on_screen(cx: &mut TestAppContext) {
    let (host, store) = start(cx);
    keep(&store, "plan", ArtifactKind::Document, "Plan", "s1");
    let chat = Opened::new(cx, &host, &store);
    chat.on_shell(cx, |shell, _, cx| shell.open_artifacts(cx));
    let kept = store.memory_artifacts();
    kept.fail(Some(HostError::new("sql.refused", "No.")));
    chat.on_shell(cx, |shell, _, cx| shell.trash_artifact("plan", true, cx));
    let again = (ui::ElementId::from("artifacts-failed"), "primary");
    assert!(chat.sees(cx, again.clone()));
    kept.fail(None);
    chat.click(cx, again);
    assert_eq!(chat.titles(cx), ["Plan"]);
}

/// chat.artifacts-many
#[ui::test]
fn five_hundred_are_drawn_a_part_at_a_time(cx: &mut TestAppContext) {
    let (host, store) = start(cx);
    for at in 0..500 {
        let (id, title) = (format!("a{at}"), format!("Plan {at}"));
        keep(&store, &id, ArtifactKind::Document, &title, "s1");
    }
    let chat = Opened::new(cx, &host, &store);
    chat.on_shell(cx, |shell, _, cx| shell.open_artifacts(cx));
    assert_eq!(chat.titles(cx).len(), 500);
    assert!(chat.sees(cx, "artifact-tile-a499"));
    assert!(!chat.sees(cx, "artifact-tile-a451"));
    chat.act(cx, |window, cx| {
        let down = ui::point(ui::px(0.), ui::px(-9_000.));
        window.scroll("artifact-tile-a499", ui::ScrollDelta::Pixels(down), cx);
    });
    chat.click(cx, "artifacts-more");
    assert!(chat.sees(cx, "artifact-tile-a451"));
}

#[ui::test]
fn artifact_tiles_share_the_library_width_as_the_pane_changes(cx: &mut TestAppContext) {
    use ui::{px, size};

    let (host, store) = start(cx);
    for id in ["a", "b", "c", "d", "e"] {
        keep(&store, id, ArtifactKind::Document, "Launch plan", "s1");
    }
    let chat = Opened::new(cx, &host, &store);
    chat.on_shell(cx, |shell, _, cx| shell.open_artifacts(cx));
    let check = |cx: &mut TestAppContext, open: bool, columns: usize| {
        chat.act(cx, |window, _| {
            assert_eq!(window.try_find("second_pane_detail").is_some(), open);
            let left = window.find("artifacts-search-field").bounds().origin.x;
            let right = window.find("artifact-new").bounds().right();
            let mut tiles = ["a", "b", "c", "d", "e"].map(|id| {
                window
                    .find(SharedString::from(format!("artifact-tile-{id}")))
                    .bounds()
            });
            tiles.sort_by_key(|tile| (tile.origin.y, tile.origin.x));
            let width = tiles[0].size.width;
            let row = tiles
                .iter()
                .take_while(|tile| tile.origin.y == tiles[0].origin.y)
                .count();
            println!(
                "panel={open} library={:?} columns={row} tile={width:?}",
                right - left
            );
            assert_eq!(row, columns);
            assert!((tiles[row - 1].right() - right).abs() <= px(1.));
            for (i, tile) in tiles.iter().enumerate() {
                assert!((tile.size.width - width).abs() <= px(1.));
                assert!((tile.origin.x - tiles[i % row].origin.x).abs() <= px(1.));
                if i % row == 0 {
                    assert!((tile.origin.x - left).abs() <= px(1.));
                } else {
                    assert!((tile.origin.x - tiles[i - 1].right() - px(14.)).abs() <= px(1.));
                }
            }
        });
    };
    check(cx, false, 4);
    chat.click(cx, "artifact-tile-a");
    check(cx, true, 2);
    cx.simulate_window_resize(chat.window.into(), size(px(1320.), px(900.)));
    check(cx, true, 1);
    cx.simulate_window_resize(chat.window.into(), size(px(1440.), px(900.)));
    check(cx, true, 2);
    chat.on_shell(cx, |shell, _, cx| shell.set_second_pane_open(false, cx));
    check(cx, false, 4);
    cx.simulate_window_resize(chat.window.into(), size(px(1100.), px(900.)));
    check(cx, false, 3);
}
