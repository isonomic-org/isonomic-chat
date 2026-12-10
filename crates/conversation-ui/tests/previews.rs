// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A view document a turn wrote, drawn live in the thread: its frame shows
//! where the turn wrote it, a new version keeps the view's state, the view
//! reaches nothing outside its frame, a broken one says what is wrong, at
//! most a few draw live at once, and the conversation opened again shows
//! the same view.

extern crate ui as gpui;

use conversation_host::ScriptedTool;
use conversation_host::{ConversationHost, ScriptedArtifact, ScriptedHost, ScriptedReply};
use conversation_model::schema::{ArtifactId, SessionId};
use conversation_ui::{
    ConversationCopy, ConversationView, PreviewFrame, preview_id, show_preview_id,
};
use std::rc::Rc;
use ui::test::{TestQueryExt as _, TestWindowExt as _};
use ui::views::{Host as _, Value};
use ui::{
    AppContext as _, Bounds, ElementId, Entity, TestAppContext, WindowBounds, WindowHandle,
    WindowOptions, base::Root, px, size,
};

const PLAN: &str = r#"<View version="0.1" title="Team plan" local={{ seats: 12 }}>
  <Col class="gap-3 p-4">
    <Heading>Team plan</Heading>
    <Slider bind={local.seats} min={1} max={200} label="Seats" />
    <Button variant="primary" onClick={call("save", {seats: local.seats})}>Save plan</Button>
  </Col>
</View>"#;

struct Harness {
    window: WindowHandle<Root>,
    view: Entity<ConversationView>,
    host: ScriptedHost,
}

fn open(cx: &mut TestAppContext, host: &ScriptedHost, session: Option<SessionId>) -> Harness {
    // Tall enough that every turn of these tests is on screen.
    cx.update(ui::init);
    let (window, view) = cx.update(|cx| {
        let shared: Rc<dyn ConversationHost> = Rc::new(host.clone());
        let bounds = Bounds {
            origin: Default::default(),
            size: size(px(900.), px(4000.)),
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        let (window, view) = ui::open_window(options, cx, move |window, cx| {
            cx.new(|cx| {
                let copy = ConversationCopy::default();
                match session {
                    Some(session) => ConversationView::open(shared, session, copy, window, cx),
                    None => ConversationView::new(shared, "test", copy, window, cx),
                }
            })
        })
        .expect("open the test window");
        (window.downcast::<Root>().expect("a root view"), view)
    });
    let harness = Harness {
        window,
        view,
        host: host.clone(),
    };
    harness.settle(cx);
    harness
}

fn writes(artifact: ScriptedArtifact) -> ScriptedTool {
    let input = serde_json::json!({ "title": artifact.title });
    ScriptedTool::new(
        "view_create",
        serde_json::from_value(input).unwrap(),
        "Done.",
    )
    .writes(artifact)
}

impl Harness {
    fn settle(&self, cx: &mut TestAppContext) {
        for _ in 0..3 {
            cx.run_until_parked();
            self.host.finish();
            cx.run_until_parked();
            cx.update_window(self.window.into(), |_, window, cx| window.render_frame(cx))
                .expect("the window is open");
        }
        cx.run_until_parked();
    }

    fn send(&self, cx: &mut TestAppContext, prompt: &str, tool: ScriptedTool) {
        self.host
            .script(ScriptedReply::text("Here it is.").with_tool(tool));
        cx.update(|cx| {
            self.view
                .update(cx, |view, cx| view.send(prompt.into(), cx))
        });
        self.settle(cx);
    }

    fn shows(&self, cx: &mut TestAppContext, id: ElementId) -> bool {
        self.settle(cx);
        cx.update_window(self.window.into(), |_, window, _| {
            window.try_find(id).is_some()
        })
        .expect("the window is open")
    }

    fn frame(&self, cx: &mut TestAppContext, artifact: &str) -> Option<Entity<PreviewFrame>> {
        let id = ArtifactId::new(artifact);
        cx.update(|cx| self.view.read(cx).preview(&id))
    }
}

fn id(artifact: &str) -> ArtifactId {
    ArtifactId::new(artifact)
}

#[ui::test]
fn a_view_a_turn_wrote_draws_live_in_its_frame(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let h = open(cx, &host, None);
    h.send(
        cx,
        "Make a plan form",
        writes(ScriptedArtifact::view("Team plan", PLAN)),
    );

    let turn = cx.update(|cx| h.view.read(cx).thread().turns()[0].clone());
    let [artifact] = turn.artifacts.as_slice() else {
        panic!("one artifact: {:?}", turn.artifacts);
    };
    assert!(artifact.is_view());
    assert_eq!(artifact.call, Some(turn.tools[0].call.clone()));
    assert!(h.shows(cx, preview_id(&artifact.id)));
    let frame = h.frame(cx, "art_0001").expect("the view is drawn");
    let (title, version) = cx.update(|cx| {
        let frame = frame.read(cx);
        (frame.title().to_string(), frame.version())
    });
    assert_eq!((title.as_str(), version), ("Team plan", 1));
    for part in ["preview", "preview-header", "preview-view"] {
        assert!(h.shows(cx, part.into()), "{part} is not drawn");
    }
    assert!(cx.update(|cx| frame.read(cx).diagnostics(cx).is_empty()));
    assert!(!h.shows(cx, "preview-status".into()));
}

#[ui::test]
fn a_new_version_keeps_the_views_state(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let h = open(cx, &host, None);
    h.send(
        cx,
        "Make a plan form",
        writes(ScriptedArtifact::view("Team plan", PLAN)),
    );
    let frame = h.frame(cx, "art_0001").expect("the view is drawn");
    let pane = cx.update(|cx| frame.read(cx).pane().clone());
    let slider = cx
        .update(|cx| pane.read(cx).find("Slider"))
        .expect("a slider");
    pane.update(cx, |pane, cx| {
        pane.set_state("local.seats", Value::Num(80.0), cx).unwrap()
    });

    let larger = PLAN.replace("max={200}", "max={500}");
    let update = ScriptedArtifact::view("Team plan, larger", larger).of("art_0001");
    h.send(cx, "Allow more seats", writes(update));

    // The same frame and pane, at version 2, drawn under the newer turn.
    assert_eq!(h.frame(cx, "art_0001"), Some(frame.clone()));
    assert_eq!(cx.update(|cx| frame.read(cx).version()), 2);
    assert_eq!(cx.update(|cx| pane.read(cx).find("Slider")), Some(slider));
    assert_eq!(
        cx.update(|cx| pane.read(cx).state("local.seats")),
        Value::Num(80.0)
    );
    assert!(cx.update(|cx| pane.read(cx).source().contains("max={500}")));
    let turns = cx.update(|cx| h.view.read(cx).thread().turns().to_vec());
    assert_eq!(turns[0].artifacts[0].version, 1);
    assert_eq!(turns[1].artifacts[0].version, 2);
    assert!(h.shows(cx, preview_id(&id("art_0001"))));
}

#[ui::test]
fn the_view_reaches_nothing_outside_its_frame(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let h = open(cx, &host, None);
    h.send(
        cx,
        "Make a plan form",
        writes(ScriptedArtifact::view("Team plan", PLAN)),
    );
    let frame = h.frame(cx, "art_0001").expect("the view is drawn");
    let preview_host = cx.update(|cx| frame.read(cx).host().clone());
    assert!(preview_host.data("orders").is_err());
    assert!(preview_host.query("orders", &Value::Null).is_err());
    assert!(preview_host.open("https://example.com").is_err());
    assert!(preview_host.image("logo").is_err());
    assert!(preview_host.slot("map").is_err());
    assert!(preview_host.notify("hello").is_err());
    assert!(preview_host.confirm("sure?").is_err());
    assert!(preview_host.dialog("Settings").is_err());
    assert!(preview_host.contain_overlays());
    assert!(preview_host.time().is_some());
    preview_host.forget();

    // The view's own button asks the host to save, and is refused.
    let target = cx
        .update_window(h.window.into(), |_, window, _| {
            window
                .find_all_by_label("Save plan")
                .first()
                .and_then(|e| e.path().last().cloned())
        })
        .unwrap()
        .expect("the view's button is on screen");
    cx.update_window(h.window.into(), |_, window, cx| window.click(target, cx))
        .unwrap();
    h.settle(cx);
    assert_eq!(preview_host.last_refused().as_deref(), Some("functions"));
    assert!(cx.opened_url().is_none());
    let status = cx.update(|cx| frame.read(cx).status(cx)).expect("a line");
    // The line names the kind of request, never the view's own words.
    assert_eq!(status, "Previews don't allow functions.");
    assert!(h.shows(cx, "preview-status".into()));
}

#[ui::test]
fn a_broken_view_says_what_is_wrong(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let h = open(cx, &host, None);
    let broken = "<View version=\"0.1\"><Col><Sliderr min={1} /><Text>Still drawn</Text>";
    h.send(
        cx,
        "Make it",
        writes(ScriptedArtifact::view("Broken", broken)),
    );
    let frame = h.frame(cx, "art_0001").expect("still drawn");
    assert!(!cx.update(|cx| frame.read(cx).diagnostics(cx)).is_empty());
    let status = cx.update(|cx| frame.read(cx).status(cx)).expect("a line");
    assert!(status.contains("in this view."), "{status}");
}

#[ui::test]
fn only_the_newest_few_draw_live_and_the_others_offer_to(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let h = open(cx, &host, None);
    for n in 1..=5 {
        let title = format!("Plan {n}");
        h.send(cx, &title, writes(ScriptedArtifact::view(&title, PLAN)));
    }
    assert!(h.frame(cx, "art_0001").is_none(), "the oldest is put away");
    for n in 2..=5 {
        assert!(h.frame(cx, &format!("art_{n:04}")).is_some(), "plan {n}");
    }
    assert!(h.shows(cx, show_preview_id(&id("art_0001"))));

    // Asking for the oldest draws it and puts away the least recent.
    let button = show_preview_id(&id("art_0001"));
    cx.update_window(h.window.into(), |_, window, cx| window.click(button, cx))
        .unwrap();
    h.settle(cx);
    assert!(h.frame(cx, "art_0001").is_some());
    assert!(h.frame(cx, "art_0002").is_none());
    assert!(h.shows(cx, show_preview_id(&id("art_0002"))));
}

#[ui::test]
fn the_conversation_opened_again_shows_the_same_view(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let h = open(cx, &host, None);
    h.send(
        cx,
        "Make a plan form",
        writes(ScriptedArtifact::view("Team plan", PLAN)),
    );
    let update = ScriptedArtifact::view("Team plan", PLAN.replace("12", "20")).of("art_0001");
    h.send(cx, "Start at twenty", writes(update));
    let reads = host.artifact_reads();

    let session = host.sessions()[0].clone();
    let again = open(cx, &host, Some(session));
    let frame = again.frame(cx, "art_0001").expect("drawn again");
    assert_eq!(cx.update(|cx| frame.read(cx).version()), 2);
    // Only the newest version is read.
    assert_eq!(host.artifact_reads(), reads + 1);
    let pane = cx.update(|cx| frame.read(cx).pane().clone());
    assert_eq!(
        cx.update(|cx| pane.read(cx).state("local.seats")),
        Value::Num(20.0)
    );
}

#[ui::test]
fn a_read_that_failed_says_so_and_is_tried_again_when_asked(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let h = open(cx, &host, None);
    host.refuse_artifact_reads(1);
    h.send(
        cx,
        "Make a plan form",
        writes(ScriptedArtifact::view("Team plan", PLAN)),
    );
    assert!(h.frame(cx, "art_0001").is_none());
    let reads = host.artifact_reads();
    // Not read again on its own.
    h.settle(cx);
    assert_eq!(host.artifact_reads(), reads);
    let button = show_preview_id(&id("art_0001"));
    assert!(h.shows(cx, button.clone()));

    cx.update_window(h.window.into(), |_, window, cx| window.click(button, cx))
        .unwrap();
    h.settle(cx);
    assert!(
        h.frame(cx, "art_0001").is_some(),
        "drawn on the second read"
    );
}
