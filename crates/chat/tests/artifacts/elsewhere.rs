// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Artifacts screen when another window trashes or deletes what is open
//! here, and leaving the screen with one open.

use super::Opened;
use super::page::{keep, start};
use conversation_host::kept::ArtifactKind;
use conversation_ui::EditState;
use isonomic_chat::store::{MemoryStore, Store as _};
use isonomic_chat::{ArtifactTab, Route};
use std::rc::Rc;
use std::time::Duration;
use ui::TestAppContext;
use ui::test::TestWindowExt as _;

fn state(chat: &Opened, cx: &mut TestAppContext) -> Option<EditState> {
    cx.update(|cx| chat.shell.read(cx).shelf()?.read(cx).editing("plan"))
}

fn wait(chat: &Opened, cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_secs(2));
    chat.act(cx, |_, _| {});
}

/// The screen with a script open in the editor.
fn writing(cx: &mut TestAppContext) -> (Opened, Rc<MemoryStore>) {
    let (host, store) = start(cx);
    keep(&store, "plan", ArtifactKind::Code, "Plan", "s1");
    keep(&store, "other", ArtifactKind::Code, "Other", "s1");
    let chat = Opened::new(cx, &host, &store);
    chat.on_shell(cx, |shell, _, cx| shell.open_artifacts(cx));
    chat.click(cx, "artifact-tile-plan");
    chat.click(cx, "artifact-edit");
    assert_eq!(state(&chat, cx), Some(EditState::Kept));
    (chat, store)
}

/// chat.artifacts-elsewhere
#[ui::test]
fn what_is_being_written_stays_when_it_is_deleted_elsewhere(cx: &mut TestAppContext) {
    let (chat, store) = writing(cx);
    let kept = store.artifacts();
    futures::executor::block_on(async {
        kept.trash("plan", true).await.expect("trashed");
        kept.delete("plan").await.expect("deleted");
    });
    chat.act(cx, |window, cx| window.input("mine", cx));
    wait(&chat, cx);
    assert_eq!(state(&chat, cx), Some(EditState::Failed));
    // The list is read again, without it.
    chat.menu(cx, "other", "artifact-duplicate");
    assert_eq!(chat.titles(cx), ["Other copy", "Other"]);
    assert!(
        chat.sees(cx, "artifact-editor-text"),
        "their words are in sight"
    );
}

/// chat.artifacts-elsewhere
#[ui::test]
fn words_not_saved_when_it_is_trashed_elsewhere_are_told_of_and_come_back(cx: &mut TestAppContext) {
    let (chat, store) = writing(cx);
    let kept = store.artifacts();
    futures::executor::block_on(kept.trash("plan", true)).expect("trashed");
    chat.act(cx, |window, cx| window.input("mine", cx));
    wait(&chat, cx);
    assert_eq!(state(&chat, cx), Some(EditState::Changed));
    assert!(chat.sees(cx, "artifact-unsaved"));
    // Then it is deleted there, and the list is read again.
    futures::executor::block_on(kept.delete("plan")).expect("deleted");
    chat.menu(cx, "other", "artifact-duplicate");
    assert!(chat.sees(cx, "artifact-editor-text"), "they are in sight");
}

/// chat.artifacts-elsewhere
#[ui::test]
fn an_editor_with_nothing_unsaved_closes_when_it_is_deleted_elsewhere(cx: &mut TestAppContext) {
    let (chat, store) = writing(cx);
    let kept = store.artifacts();
    futures::executor::block_on(async {
        kept.trash("plan", true).await.expect("trashed");
        kept.delete("plan").await.expect("deleted");
    });
    chat.menu(cx, "other", "artifact-duplicate");
    assert!(!chat.sees(cx, "artifact-editor-text"));
    assert!(chat.sees(cx, "artifact-says"), "it isn't here any more");
}

/// chat.artifacts-elsewhere
#[ui::test]
fn one_in_the_trash_is_not_written_in(cx: &mut TestAppContext) {
    let (chat, store) = writing(cx);
    // Nothing is left of it, which cannot be kept.
    chat.act(cx, |window, cx| {
        window.press("secondary-a", cx);
        window.press("backspace", cx);
    });
    wait(&chat, cx);
    assert_eq!(state(&chat, cx), Some(EditState::Failed));
    chat.menu(cx, "plan", "artifact-trash");
    chat.on_shell(cx, |shell, _, cx| {
        shell.show_artifacts(ArtifactTab::Trash, cx)
    });
    chat.click(cx, "artifact-tile-plan");
    assert!(!chat.sees(cx, "artifact-editor-text"));
    chat.click(cx, "artifact-untrash");
    let kept = futures::executor::block_on(store.artifacts().get("plan"));
    let kept = kept.expect("read").expect("kept");
    assert_eq!((kept.trashed, kept.latest), (false, 1));
    assert!(
        chat.sees(cx, "artifact-editor-text"),
        "they go on where they were"
    );
}

/// chat.artifacts-elsewhere
#[ui::test]
fn a_link_to_one_deleted_elsewhere_says_so(cx: &mut TestAppContext) {
    let (host, store) = start(cx);
    keep(&store, "plan", ArtifactKind::Document, "Plan", "s1");
    let chat = Opened::new(cx, &host, &store);
    chat.on_shell(cx, |shell, _, cx| shell.open_artifacts(cx));
    let kept = store.artifacts();
    futures::executor::block_on(async {
        kept.trash("plan", true).await.expect("trashed");
        kept.delete("plan").await.expect("deleted");
    });
    let link = "isonomic://chat/a/plan";
    chat.on_shell(cx, |shell, window, cx| shell.open_place(link, window, cx));
    assert!(chat.sees(cx, "artifact-says"));
    assert_eq!(chat.titles(cx), Vec::<String>::new());
}

/// chat.artifacts-new
#[ui::test]
fn new_begins_a_chat_and_sends_nothing(cx: &mut TestAppContext) {
    let (host, store) = start(cx);
    keep(&store, "plan", ArtifactKind::Document, "Plan", "s1");
    let chat = Opened::new(cx, &host, &store);
    chat.on_shell(cx, |shell, _, cx| shell.open_artifacts(cx));
    chat.click(cx, "artifact-tile-plan");
    chat.click(cx, "artifact-new");
    assert_eq!(chat.route(cx), Route::Home);
    let (draft, pane, chats) = cx.update(|cx| {
        let shell = chat.shell.read(cx);
        let chats = shell.sessions().len();
        (shell.draft(cx).to_string(), shell.second_pane_open(), chats)
    });
    assert_eq!(draft, "Make a document about ");
    assert!(!pane, "nothing is open beside it");
    assert_eq!(chats, 0);
}
