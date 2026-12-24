// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An artifact changed by hand: kept as it is written, next to what the
//! model writes, and nothing lost when both wrote.

use super::faults::Faulty;
use super::{Opened, TEXT, made, part, text};
use conversation_host::ScriptedHost;
use conversation_host::kept::Author;
use conversation_model::ToolUse;
use conversation_ui::EditState;
use isonomic_chat::store::Store as _;
use std::rc::Rc;
use std::time::Duration;
use ui::TestAppContext;
use ui::test::TestWindowExt as _;

struct Writing {
    chat: Opened,
    store: Rc<Faulty>,
    call: ToolUse,
    id: String,
}

impl Writing {
    /// An artifact, opened beside its chat and then in the editor.
    fn new(cx: &mut TestAppContext, kind: &str, content: &str) -> Self {
        cx.update(|cx| {
            ui::init(cx);
            isonomic_chat::init(cx);
        });
        let (host, store) = (ScriptedHost::new(), Rc::new(Faulty::default()));
        let chat = Opened::new(cx, &host, &store);
        let draft = [("title", "Plan"), ("kind", kind), ("content", content)];
        let call = chat.turn(cx, "make_artifact", text(&draft));
        chat.click(cx, conversation_ui::detail_button_id(&call.call));
        let id = made(&call).id;
        let this = Self {
            chat,
            store,
            call,
            id,
        };
        this.chat.click(cx, "artifact-edit");
        assert_eq!(this.state(cx), Some(EditState::Kept));
        this
    }

    fn state(&self, cx: &mut TestAppContext) -> Option<EditState> {
        cx.update(|cx| self.chat.shell.read(cx).shelf()?.read(cx).editing(&self.id))
    }

    fn write(&self, cx: &mut TestAppContext, words: &str) {
        self.chat.act(cx, |window, cx| window.input(words, cx));
    }

    fn wait(&self, cx: &mut TestAppContext) {
        cx.executor().advance_clock(Duration::from_secs(2));
        self.chat.act(cx, |_, _| {});
    }

    /// Who wrote each version, and the newest text.
    fn kept(&self) -> (Vec<Author>, String) {
        futures::executor::block_on(async {
            let store = self.store.artifacts();
            let versions = store.versions(&self.id).await.expect("read");
            let latest = versions.last().expect("one").version;
            let newest = store.read(&self.id, latest).await.expect("read");
            let by = versions.iter().map(|version| version.made_by).collect();
            (by, newest.expect("its text").1)
        })
    }

    /// The person writes a message to the model, not in the artifact.
    fn to_composer(&self, cx: &mut TestAppContext) {
        let thread = self.chat.thread(cx).expect("a chat");
        self.chat.act(cx, |window, cx| {
            thread.update(cx, |view, cx| view.focus_composer(window, cx));
        });
    }

    fn close(&self, cx: &mut TestAppContext) {
        let thread = self.chat.thread(cx).expect("a chat");
        self.chat.act(cx, |_, cx| {
            thread.update(cx, |view, cx| view.close_detail(cx));
        });
    }

    fn change(&self, cx: &mut TestAppContext, find: &str, replace: &str) -> ToolUse {
        use conversation_model::schema::Value;
        let edits = Value::Array(vec![text(&[("find", find), ("replace", replace)])]);
        let input = Value::object([("id", Value::from(self.id.as_str())), ("edits", edits)]);
        self.chat.turn(cx, "change_artifact", input)
    }
}

/// chat.artifacts-by-hand
#[ui::test]
fn what_is_written_by_hand_is_kept_and_outlives_the_models_next_change(cx: &mut TestAppContext) {
    let plan = Writing::new(cx, "document", TEXT);
    // Opening alone writes nothing.
    plan.wait(cx);
    assert_eq!(plan.kept(), (vec![Author::Model], TEXT.into()));

    plan.write(cx, "My ");
    assert_eq!(plan.state(cx), Some(EditState::Keeping));
    plan.wait(cx);
    assert_eq!(plan.state(cx), Some(EditState::Kept));
    plan.write(cx, "own ");
    plan.wait(cx);
    let (by, words) = plan.kept();
    assert_eq!(by, [Author::Model, Author::Person], "one version");
    assert!(words.contains("My own Launch"), "{words}");

    // The model changes another part, and the editor goes on from that.
    plan.to_composer(cx);
    let change = plan.change(cx, "Book the hall", "Book the barn");
    assert_eq!(made(&change).version, 3);
    let (_, words) = plan.kept();
    assert!(
        words.contains("My own Launch") && words.contains("Book the barn"),
        "{words}"
    );
    assert_eq!(plan.state(cx), Some(EditState::Kept));

    // Done keeps the last words at once.
    plan.chat.click(cx, "edit-document");
    plan.write(cx, "Then ");
    plan.chat.click(cx, "edit-done");
    assert_eq!(plan.state(cx), None);
    let (by, words) = plan.kept();
    assert_eq!(by.len(), 4);
    assert!(
        words.contains("catererThen") && words.contains("barn"),
        "{words}"
    );
    assert_eq!(plan.chat.shown(cx, &plan.id), Some((4, Some(words.into()))));
}

/// chat.artifacts-by-hand-both
#[ui::test]
fn when_both_wrote_the_person_chooses(cx: &mut TestAppContext) {
    let costs = Writing::new(cx, "table", "Item,Cost\nHall,30\n");
    for mine in [true, false] {
        costs.write(cx, "x");
        let mut theirs = futures::executor::block_on(costs.store.artifacts().get(&costs.id))
            .expect("read")
            .expect("there");
        (theirs.latest, theirs.writes) = (theirs.latest + 1, theirs.writes + 1);
        let write = conversation_host::kept::ArtifactWrite {
            artifact: costs.id.clone(),
            write: theirs.writes,
            version: conversation_host::kept::KeptVersion {
                version: theirs.latest,
                made_by: Author::Model,
                session: None,
                turn: None,
                note: None,
                made_at: 0,
            },
            over: false,
            body: "Item,Cost\nBarn,40\n".into(),
            call: None,
        };
        futures::executor::block_on(costs.store.artifacts().write(write)).expect("written");
        costs.wait(cx);
        assert_eq!(costs.state(cx), Some(EditState::Changed));
        assert_eq!(costs.kept().1, "Item,Cost\nBarn,40\n", "theirs is there");
        assert!(!costs.chat.sees(cx, "edit-done"), "it asks first");
        costs.chat.click(
            cx,
            if mine {
                "edit-keep-mine"
            } else {
                "edit-take-other"
            },
        );
        costs.wait(cx);
        assert_eq!(costs.state(cx), Some(EditState::Kept));
        let (by, words) = costs.kept();
        assert_eq!(words.contains("Hall"), mine, "{words}");
        assert_eq!(by.last() == Some(&Author::Person), mine);
    }
    // The editor has theirs now, and goes on from it.
    costs.chat.click(cx, "edit-done");
    costs.chat.click(cx, "artifact-edit");
    costs.write(cx, "y");
    costs.wait(cx);
    assert_eq!(costs.kept().1, "yItem,Cost\nBarn,40\n");
}

/// chat.artifacts-by-hand-close
#[ui::test]
fn closing_the_panel_keeps_what_was_written(cx: &mut TestAppContext) {
    let code = Writing::new(cx, "code", "print(1)\n");
    code.write(cx, "# mine ");
    code.close(cx);
    assert_eq!(code.kept().1, "# mine print(1)\n");
    assert_eq!(code.state(cx), None);

    // By keyboard: Mod-S keeps it and goes to Done.
    code.chat
        .click(cx, conversation_ui::detail_button_id(&code.call.call));
    code.chat.click(cx, "artifact-edit");
    code.write(cx, "# and ");
    let key = if cfg!(target_os = "macos") {
        "cmd-s"
    } else {
        "ctrl-s"
    };
    code.chat.act(cx, |window, cx| window.press(key, cx));
    assert_eq!(code.kept().1, "# and # mine print(1)\n");
    code.chat.act(cx, |window, cx| window.press("enter", cx));
    assert_eq!(code.state(cx), None, "Done was pressed");
    code.chat.act(cx, |window, cx| window.press("enter", cx));
    assert_eq!(code.state(cx), Some(EditState::Kept), "and Edit again");
    assert!(!code.chat.sees(cx, part(&code.call.call, "older")));
}

/// chat.artifacts-by-hand-caret
#[ui::test]
fn the_text_is_not_changed_under_the_persons_caret(cx: &mut TestAppContext) {
    let code = Writing::new(cx, "code", "one\ntwo\n");
    code.write(cx, "AB");
    code.wait(cx);
    assert_eq!(code.state(cx), Some(EditState::Kept));
    code.change(cx, "two", "three");
    assert_eq!(code.state(cx), Some(EditState::Changed), "it asks");
    code.write(cx, "CD");
    assert_eq!(code.kept().1, "ABone\nthree\n");
    code.chat.click(cx, "edit-keep-mine");
    code.wait(cx);
    assert_eq!(code.kept().1, "ABCDone\ntwo\n");

    // Nothing new was written: theirs is the newest again all the same.
    code.chat.click(cx, "artifact-editor-text");
    code.change(cx, "two", "three");
    assert_eq!(code.state(cx), Some(EditState::Changed));
    code.chat.click(cx, "edit-keep-mine");
    code.wait(cx);
    assert_eq!(code.kept().1, "ABCDone\ntwo\n");
}

/// chat.artifacts-by-hand-lost
#[ui::test]
fn what_was_taken_back_is_not_kept_after_a_late_or_lost_answer(cx: &mut TestAppContext) {
    let code = Writing::new(cx, "code", "one\n");
    let faults = code.store.faults();
    faults.lose.set(true);
    code.write(cx, "x");
    code.wait(cx);
    assert_eq!(code.state(cx), Some(EditState::Failed));
    assert_eq!(code.kept().1, "xone\n", "it was written");
    code.chat
        .act(cx, |window, cx| window.press("backspace", cx));
    code.wait(cx);
    assert_eq!(code.state(cx), Some(EditState::Kept));
    assert_eq!(code.kept().1, "one\n");

    // Dropped by the person: not the newest version either.
    faults.lose.set(true);
    code.write(cx, "z");
    code.wait(cx);
    assert_eq!(code.kept().1, "zone\n");
    code.chat.click(cx, "edit-discard");
    code.wait(cx);
    assert_eq!(code.state(cx), Some(EditState::Kept));
    assert_eq!(code.kept().1, "one\n");
    code.chat.click(cx, "artifact-editor-text");
    code.chat.act(cx, |window, cx| window.press("home", cx));

    // On its way when the panel closes.
    faults.hold.set(true);
    code.write(cx, "y");
    code.wait(cx);
    code.chat
        .act(cx, |window, cx| window.press("backspace", cx));
    code.close(cx);
    faults.release();
    code.chat.act(cx, |_, _| {});
    assert_eq!(code.kept().1, "one\n");
    assert_eq!(code.state(cx), None);
}

/// chat.artifacts-by-hand-text
#[ui::test]
fn a_document_the_block_editor_cannot_hold_is_changed_as_text(cx: &mut TestAppContext) {
    let linked = "See [the site][1].\n\n[1]: https://a.b\n";
    let plan = Writing::new(cx, "document", linked);
    assert!(!plan.chat.sees(cx, "edit-document"));
    plan.write(cx, "Do ");
    plan.wait(cx);
    assert_eq!(plan.kept().1, format!("Do {linked}"));
}
