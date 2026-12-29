// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Places a turn returned, drawn as a map in the thread: the map shows
//! where the turn returned them with every place in sight, a new version
//! moves the same map to the new places, a document that is not GeoJSON
//! says so, maps share the live cap with view documents, and the
//! conversation opened again shows the same map.

extern crate ui as gpui;

use conversation_host::ScriptedTool;
use conversation_host::{ConversationHost, ScriptedArtifact, ScriptedHost, ScriptedReply};
use conversation_model::PLACES_MEDIA_TYPE;
use conversation_model::schema::{ArtifactId, SessionId};
use conversation_ui::{ConversationCopy, ConversationView, MapFrame, preview_id, show_preview_id};
use std::rc::Rc;
use std::time::Duration;
use ui::maps::LngLat;
use ui::test::TestWindowExt as _;
use ui::{
    AppContext as _, Bounds, ElementId, Entity, TestAppContext, WindowBounds, WindowHandle,
    WindowOptions, base::Root, px, size,
};

/// Three cafés along a river, as a search would return them.
const CAFES: &str = r#"{"type": "FeatureCollection", "features": [
  {"type": "Feature", "properties": {"name": "Harbour Café"},
   "geometry": {"type": "Point", "coordinates": [13.3889, 52.5170]}},
  {"type": "Feature", "properties": {"name": "Bridge Roasters"},
   "geometry": {"type": "Point", "coordinates": [13.4105, 52.5200]}},
  {"type": "Feature", "properties": {"title": "Lock Kitchen", "address": "Quay 3"},
   "geometry": {"type": "Point", "coordinates": [13.4300, 52.5050]}}
]}"#;

/// The same search further down the river, with the walk between.
const DOWNSTREAM: &str = r#"{"type": "FeatureCollection", "features": [
  {"type": "Feature", "properties": {"name": "Mill Bakery"},
   "geometry": {"type": "Point", "coordinates": [13.5000, 52.4800]}},
  {"type": "Feature", "properties": {"name": "Weir Tea House"},
   "geometry": {"type": "Point", "coordinates": [13.5400, 52.4600]}},
  {"type": "Feature", "properties": {},
   "geometry": {"type": "LineString", "coordinates": [[13.5000, 52.4800], [13.5400, 52.4600]]}}
]}"#;

struct Harness {
    window: WindowHandle<Root>,
    view: Entity<ConversationView>,
    host: ScriptedHost,
}

fn open(cx: &mut TestAppContext, host: &ScriptedHost, session: Option<SessionId>) -> Harness {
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

fn returns(artifact: ScriptedArtifact) -> ScriptedTool {
    let input = serde_json::json!({ "query": artifact.title });
    ScriptedTool::new(
        "places_search",
        serde_json::from_value(input).unwrap(),
        "Found them.",
    )
    .writes(artifact)
}

impl Harness {
    fn draw(&self, cx: &mut TestAppContext) {
        cx.run_until_parked();
        cx.update_window(self.window.into(), |_, window, cx| window.render_frame(cx))
            .expect("the window is open");
        cx.run_until_parked();
    }

    fn settle(&self, cx: &mut TestAppContext) {
        for _ in 0..3 {
            cx.run_until_parked();
            self.host.finish();
            self.draw(cx);
        }
    }

    /// Draw until every map has drawn its places and shows them.
    fn settle_maps(&self, cx: &mut TestAppContext, artifacts: &[&str]) {
        self.settle(cx);
        for _ in 0..2000 {
            self.draw(cx);
            let ready = artifacts.iter().all(|a| match self.map(cx, a) {
                Some(frame) => cx.update(|cx| {
                    let frame = frame.read(cx);
                    frame.fitted() && frame.map().read(cx).is_idle()
                }),
                None => false,
            });
            if ready {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("the maps never settled");
    }

    fn send(&self, cx: &mut TestAppContext, prompt: &str, tool: ScriptedTool) {
        self.host
            .script(ScriptedReply::text("Here they are.").with_tool(tool));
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

    fn map(&self, cx: &mut TestAppContext, artifact: &str) -> Option<Entity<MapFrame>> {
        let id = ArtifactId::new(artifact);
        cx.update(|cx| self.view.read(cx).map_preview(&id))
    }
}

fn id(artifact: &str) -> ArtifactId {
    ArtifactId::new(artifact)
}

/// Whether the map shows `at` inside its view.
fn in_sight(frame: &Entity<MapFrame>, at: LngLat, cx: &mut TestAppContext) -> bool {
    cx.update(|cx| {
        let map = frame.read(cx).map().read(cx);
        let p = map.project(at);
        let b = map.bounds();
        let (w, h) = {
            let ne = map.project(b.ne);
            let sw = map.project(b.sw);
            (ne.x.max(sw.x), ne.y.max(sw.y))
        };
        p.x >= 0.0 && p.y >= 0.0 && p.x <= w && p.y <= h
    })
}

#[ui::test]
fn places_a_turn_returned_draw_as_a_map_with_every_place_in_sight(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let h = open(cx, &host, None);
    h.send(
        cx,
        "Cafés by the river",
        returns(ScriptedArtifact::places("Cafés by the river", CAFES)),
    );

    let turn = cx.update(|cx| h.view.read(cx).thread().turns()[0].clone());
    let [artifact] = turn.artifacts.as_slice() else {
        panic!("one artifact: {:?}", turn.artifacts);
    };
    assert_eq!(artifact.media_type, PLACES_MEDIA_TYPE);
    assert!(artifact.is_places() && artifact.is_drawn() && !artifact.is_view());
    assert_eq!(artifact.call, Some(turn.tools[0].call.clone()));

    h.settle_maps(cx, &["art_0001"]);
    assert!(h.shows(cx, preview_id(&artifact.id)));
    for part in ["map", "map-header", "map-view"] {
        assert!(h.shows(cx, part.into()), "{part} is not drawn");
    }
    assert!(!h.shows(cx, "map-status".into()));
    // Not a view document: no view frame.
    assert!(
        cx.update(|cx| h.view.read(cx).preview(&id("art_0001")))
            .is_none()
    );

    let frame = h.map(cx, "art_0001").expect("the map is drawn");
    let (title, version, count) = cx.update(|cx| {
        let frame = frame.read(cx);
        let places = frame.places().expect("read as GeoJSON");
        (frame.title().to_string(), frame.version(), places.count)
    });
    assert_eq!(
        (title.as_str(), version, count),
        ("Cafés by the river", 1, 3)
    );
    for at in [(13.3889, 52.5170), (13.4105, 52.5200), (13.4300, 52.5050)] {
        let at = LngLat::new(at.0, at.1);
        assert!(in_sight(&frame, at, cx), "{at:?} is out of sight");
    }
    // Zoomed in on them, not the whole world.
    let zoom = cx.update(|cx| frame.read(cx).map().read(cx).camera().zoom);
    assert!(zoom > 10.0, "zoom {zoom}");
    // The points were drawn from the document.
    let drawn = cx.update(|cx| {
        frame
            .read(cx)
            .map()
            .read(cx)
            .query_source_features("places", &Default::default())
            .len()
    });
    assert!(drawn >= 3, "{drawn} features drawn");
    // Each place is named, by its name or else its title.
    let labels: Vec<String> = cx.update(|cx| {
        let shown = frame.read(cx).map().read(cx).shown_frame();
        let shown = shown.expect("a frame is shown");
        shown
            .labels
            .iter()
            .map(|l| l.text.as_str().to_owned())
            .collect()
    });
    for name in ["Harbour Café", "Bridge Roasters", "Lock Kitchen"] {
        assert!(labels.iter().any(|l| l == name), "{name} in {labels:?}");
    }
}

#[ui::test]
fn a_new_version_moves_the_same_map_to_the_new_places(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let h = open(cx, &host, None);
    h.send(
        cx,
        "Cafés by the river",
        returns(ScriptedArtifact::places("Cafés by the river", CAFES)),
    );
    h.settle_maps(cx, &["art_0001"]);
    let frame = h.map(cx, "art_0001").expect("the map is drawn");
    let map = cx.update(|cx| frame.read(cx).map().clone());
    let position = cx
        .update_window(h.window.into(), |_, window, cx| {
            let origin = window.find("map-view").bounds().origin;
            let at = map.read(cx).project(LngLat::new(13.4300, 52.5050));
            origin + ui::point(px(at.x as f32), px(at.y as f32))
        })
        .unwrap();
    ui::VisualTestContext::from_window(h.window.into(), cx)
        .simulate_click(position, ui::Modifiers::default());
    assert!(h.shows(cx, "map-selection".into()));
    cx.update_window(h.window.into(), |_, window, _| {
        let texts = ui::base::test_support::texts(window);
        for label in ["Lock Kitchen", "Quay 3"] {
            assert!(
                texts.iter().any(|text| text.text().contains(label)),
                "{label}"
            );
        }
    })
    .unwrap();

    let update = ScriptedArtifact::places("Further down", DOWNSTREAM).of("art_0001");
    h.send(cx, "Further down the river", returns(update));
    h.settle_maps(cx, &["art_0001"]);

    assert!(!h.shows(cx, "map-selection".into()));
    // The same frame and map, at version 2, drawn under the newer turn.
    assert_eq!(h.map(cx, "art_0001"), Some(frame.clone()));
    assert_eq!(cx.update(|cx| frame.read(cx).map().clone()), map);
    let (title, version, count) = cx.update(|cx| {
        let frame = frame.read(cx);
        (
            frame.title().to_string(),
            frame.version(),
            frame.places().unwrap().count,
        )
    });
    assert_eq!((title.as_str(), version, count), ("Further down", 2, 3));
    assert!(in_sight(&frame, LngLat::new(13.54, 52.46), cx));
    assert!(!in_sight(&frame, LngLat::new(13.3889, 52.5170), cx));
    let turns = cx.update(|cx| h.view.read(cx).thread().turns().to_vec());
    assert_eq!(turns[0].artifacts[0].version, 1);
    assert_eq!(turns[1].artifacts[0].version, 2);
    assert!(h.shows(cx, preview_id(&id("art_0001"))));
}

#[ui::test]
fn places_that_are_not_geojson_say_so(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let h = open(cx, &host, None);
    let broken = r#"{"type": "FeatureCollection", "features": [{"type": "Place"}]}"#;
    h.send(
        cx,
        "Somewhere",
        returns(ScriptedArtifact::places("Somewhere", broken)),
    );
    h.settle_maps(cx, &["art_0001"]);
    let frame = h.map(cx, "art_0001").expect("still drawn");
    assert!(cx.update(|cx| frame.read(cx).places().is_none()));
    let status = cx.update(|cx| frame.read(cx).status()).expect("a line");
    assert_eq!(status.as_ref(), "These places couldn't be read.");
    assert!(h.shows(cx, "map-status".into()));
}

#[ui::test]
fn maps_share_the_live_cap_and_the_others_offer_to_draw(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let h = open(cx, &host, None);
    for n in 1..=5 {
        let title = format!("Search {n}");
        h.send(cx, &title, returns(ScriptedArtifact::places(&title, CAFES)));
    }
    assert!(h.map(cx, "art_0001").is_none(), "the oldest is put away");
    for n in 2..=5 {
        assert!(h.map(cx, &format!("art_{n:04}")).is_some(), "search {n}");
    }
    assert!(h.shows(cx, show_preview_id(&id("art_0001"))));

    // Asking for the oldest draws it and puts away the least recent.
    let button = show_preview_id(&id("art_0001"));
    cx.update_window(h.window.into(), |_, window, cx| window.click(button, cx))
        .unwrap();
    h.settle(cx);
    assert!(h.map(cx, "art_0001").is_some());
    assert!(h.map(cx, "art_0002").is_none());
    assert!(h.shows(cx, show_preview_id(&id("art_0002"))));
}

#[ui::test]
fn the_conversation_opened_again_shows_the_same_map(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let h = open(cx, &host, None);
    h.send(
        cx,
        "Cafés by the river",
        returns(ScriptedArtifact::places("Cafés by the river", CAFES)),
    );
    let update = ScriptedArtifact::places("Further down", DOWNSTREAM).of("art_0001");
    h.send(cx, "Further down the river", returns(update));
    let reads = host.artifact_reads();

    let session = host.sessions()[0].clone();
    let again = open(cx, &host, Some(session));
    again.settle_maps(cx, &["art_0001"]);
    let frame = again.map(cx, "art_0001").expect("drawn again");
    assert_eq!(cx.update(|cx| frame.read(cx).version()), 2);
    // Only the newest version is read.
    assert_eq!(host.artifact_reads(), reads + 1);
    assert!(in_sight(&frame, LngLat::new(13.50, 52.48), cx));
}

#[ui::test]
fn a_read_that_failed_is_tried_again_when_asked(cx: &mut TestAppContext) {
    let host = ScriptedHost::new();
    let h = open(cx, &host, None);
    host.refuse_artifact_reads(1);
    h.send(
        cx,
        "Cafés by the river",
        returns(ScriptedArtifact::places("Cafés by the river", CAFES)),
    );
    assert!(h.map(cx, "art_0001").is_none());
    let button = show_preview_id(&id("art_0001"));
    assert!(h.shows(cx, button.clone()));
    cx.update_window(h.window.into(), |_, window, cx| window.click(button, cx))
        .unwrap();
    h.settle_maps(cx, &["art_0001"]);
    assert!(h.map(cx, "art_0001").is_some(), "drawn on the second read");
}

#[ui::test]
fn the_map_takes_the_light_or_dark_theme(cx: &mut TestAppContext) {
    use ui::component::{Theme, ThemeMode};
    let host = ScriptedHost::new();
    let h = open(cx, &host, None);
    h.send(
        cx,
        "Cafés by the river",
        returns(ScriptedArtifact::places("Cafés by the river", CAFES)),
    );
    h.settle_maps(cx, &["art_0001"]);
    let frame = h.map(cx, "art_0001").expect("the map is drawn");
    let ground = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let style = frame.read(cx).map().read(cx).style().clone();
            format!("{:?}", style.layer("ground").expect("the ground").kind)
        })
    };
    cx.update(|cx| Theme::change(ThemeMode::Light, None, cx));
    h.settle(cx);
    let light = ground(cx);
    cx.update(|cx| Theme::change(ThemeMode::Dark, None, cx));
    h.settle(cx);
    let dark = ground(cx);
    assert_ne!(light, dark, "the ground follows the theme");
    // The places stay drawn under the new style.
    h.settle_maps(cx, &["art_0001"]);
    assert!(cx.update(|cx| frame.read(cx).places().is_some()));
}

#[ui::test]
fn plain_wheel_scrolls_the_thread_and_modified_wheel_zooms_the_map(cx: &mut TestAppContext) {
    use ui::{Modifiers, ScrollDelta, ScrollEvent, VisualTestContext, point};

    let host = ScriptedHost::new();
    let h = open(cx, &host, None);
    host.script(ScriptedReply::text("A line of the reply.\n\n".repeat(160)));
    cx.update(|cx| {
        h.view
            .update(cx, |view, cx| view.send("Earlier".into(), cx))
    });
    h.settle(cx);
    h.send(
        cx,
        "Cafés",
        returns(ScriptedArtifact::places("Cafés", CAFES)),
    );
    h.settle_maps(cx, &["art_0001"]);
    let frame = h.map(cx, "art_0001").unwrap();
    let zoom =
        |cx: &mut TestAppContext| cx.update(|cx| frame.read(cx).map().read(cx).camera().zoom);
    let bounds = |cx: &mut TestAppContext| {
        cx.update_window(h.window.into(), |_, window, _| {
            window.find("map-view").bounds()
        })
        .unwrap()
    };
    let before = bounds(cx);
    let initial = zoom(cx);
    let delta = ScrollDelta::Pixels(point(px(0.), px(100.)));
    // Zoom before moving the thread so the pointer stays over the visible map.
    let mut visual = VisualTestContext::from_window(h.window.into(), cx);
    let wheel = |modifiers| ScrollEvent {
        position: before.center(),
        delta,
        modifiers,
        ..Default::default()
    };
    visual.simulate_mouse_move(before.center(), None, Modifiers::default());
    visual.simulate_event(wheel(Modifiers {
        control: true,
        ..Default::default()
    }));
    h.settle(cx);
    let step = ui::wheel_zoom_delta(100., false);
    assert_eq!(zoom(cx), initial + step, "Control-wheel zooms once");
    assert_eq!(bounds(cx).origin.y, before.origin.y);
    visual.simulate_event(wheel(Modifiers {
        platform: true,
        ..Default::default()
    }));
    h.settle(cx);
    let zoomed = zoom(cx);
    assert_eq!(zoomed, initial + 2. * step, "Command-wheel zooms once");
    assert_eq!(bounds(cx).origin.y, before.origin.y);

    visual.simulate_event(wheel(Modifiers::default()));
    h.settle(cx);
    assert!(
        bounds(cx).origin.y > before.origin.y,
        "the thread moved toward older turns"
    );
    assert_eq!(zoom(cx), zoomed);
}
