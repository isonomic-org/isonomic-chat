// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Places a turn returned, drawn as a map in the thread.
//!
//! The document is GeoJSON. Its points are drawn as dots with their names
//! (`name`, else `title`), its lines and areas in the same colour, on the
//! theme's muted ground: the map reads no tiles and nothing off the
//! machine. The camera shows every place once the map has its size, and a
//! new version replaces the data and shows its places again.
//!
//! The map is the map engine's; the frame around it is the same as a view
//! document's, with the word Map before the title.

mod style;

use crate::ConversationCopy;
use crate::metrics;
use std::rc::Rc;
use ui::component::{ActiveTheme as _, h_flex, v_flex};
use ui::maps::{Camera, Controls, Corner, GeoJson, LngLat, LngLatBounds, Map, MapEvent};
use ui::maps::{MapOptions, MapView, SourceConfig};
use ui::prelude::*;
use ui::{Entity, SharedString, Subscription, TestSupportExt as _, Window, div};

/// The name of the map's one source, which holds the places.
pub(crate) const PLACES_SOURCE: &str = "places";

/// What a places document holds once read.
#[derive(Clone, Debug, PartialEq)]
pub struct Places {
    /// The data, checked by the map engine.
    pub data: GeoJson,
    /// How many features it has.
    pub count: usize,
    /// The area holding every position, when it has any.
    pub bounds: Option<LngLatBounds>,
}

impl Places {
    /// Read a GeoJSON document; `None` when it is not one.
    pub fn read(text: &str) -> Option<Self> {
        let data = GeoJson::parse(text).ok()?;
        let json: serde_json::Value = serde_json::from_str(text).ok()?;
        let mut bounds = None;
        extend(&json, &mut bounds);
        Some(Self {
            count: data.len(),
            data,
            bounds,
        })
    }
}

/// Every position in `json`, read wherever `coordinates` holds them.
fn extend(json: &serde_json::Value, bounds: &mut Option<LngLatBounds>) {
    match json {
        serde_json::Value::Object(map) => {
            for (key, value) in map {
                if key == "coordinates" {
                    positions(value, bounds);
                } else {
                    extend(value, bounds);
                }
            }
        }
        serde_json::Value::Array(items) => items.iter().for_each(|item| extend(item, bounds)),
        _ => {}
    }
}

fn positions(json: &serde_json::Value, bounds: &mut Option<LngLatBounds>) {
    let Some(items) = json.as_array() else {
        return;
    };
    match (
        items.first().and_then(|v| v.as_f64()),
        items.get(1).and_then(|v| v.as_f64()),
    ) {
        (Some(lng), Some(lat)) if lng.is_finite() && lat.is_finite() => {
            let at = LngLat::new(lng, lat);
            *bounds = Some(match bounds.take() {
                Some(b) => b.extend(at),
                None => LngLatBounds::new(at, at),
            });
        }
        _ => items.iter().for_each(|item| positions(item, bounds)),
    }
}

/// A places document in its frame: a header with the word Map and the
/// document's title, the live map, and a line when the document could not
/// be read.
pub struct MapFrame {
    title: SharedString,
    version: u32,
    places: Option<Places>,
    map: Entity<Map>,
    /// The theme the map's style was built for.
    styled: style::Tokens,
    /// Whether the camera shows this version's places yet.
    fitted: bool,
    copy: Rc<ConversationCopy>,
    _events: Subscription,
}

impl MapFrame {
    /// A frame for `version` of a document.
    pub fn new(
        title: impl Into<SharedString>,
        version: u32,
        source: &str,
        copy: Rc<ConversationCopy>,
        cx: &mut Context<Self>,
    ) -> Self {
        let places = Places::read(source);
        let styled = style::Tokens::of(cx);
        let data = places.as_ref().map(|p| p.data.clone()).unwrap_or_default();
        let map = cx.new(|cx| {
            Map::new(
                MapOptions::new()
                    .style(style::build(&styled))
                    .source(PLACES_SOURCE, SourceConfig::geojson(data))
                    .camera(Camera::at(LngLat::new(0.0, 0.0)).zoom(0.0)),
                cx,
            )
        });
        // The map has its size only once its view is laid out: the
        // camera is fitted on the first event after that.
        let events = cx.subscribe(&map, |this, _, _: &MapEvent, cx| this.fit(cx));
        Self {
            title: title.into(),
            version,
            places,
            map,
            styled,
            fitted: false,
            copy,
            _events: events,
        }
    }

    /// The document's title.
    pub fn title(&self) -> &SharedString {
        &self.title
    }

    /// The version shown.
    pub fn version(&self) -> u32 {
        self.version
    }

    /// The places, when the document could be read.
    pub fn places(&self) -> Option<&Places> {
        self.places.as_ref()
    }

    /// The map.
    pub fn map(&self) -> &Entity<Map> {
        &self.map
    }

    /// Whether the camera shows this version's places.
    pub fn fitted(&self) -> bool {
        self.fitted
    }

    /// Show `version` of the document, under `title`, and its places.
    pub fn set_source(
        &mut self,
        title: impl Into<SharedString>,
        version: u32,
        source: &str,
        cx: &mut Context<Self>,
    ) {
        self.title = title.into();
        self.version = version;
        self.places = Places::read(source);
        let data = self.places.as_ref().map(|p| p.data.clone());
        self.map.update(cx, |map, cx| {
            map.set_source(
                PLACES_SOURCE,
                SourceConfig::geojson(data.unwrap_or_default()),
                cx,
            )
        });
        self.fitted = false;
        self.fit(cx);
        cx.notify();
    }

    /// Show every place, once the map has its size.
    fn fit(&mut self, cx: &mut Context<Self>) {
        if self.fitted {
            return;
        }
        let Some(bounds) = self.places.as_ref().and_then(|p| p.bounds) else {
            self.fitted = true;
            return;
        };
        self.map.update(cx, |map, cx| {
            let core = map.core();
            if core.snapshot().width <= 0.0 {
                return;
            }
            let mut camera = core.camera_for_bounds(bounds, metrics::MAP_FIT_PADDING);
            camera.zoom = camera.zoom.min(metrics::MAP_FIT_MAX_ZOOM);
            map.jump_to(camera, cx);
            self.fitted = true;
        });
    }

    /// The line under the map, when the document could not be read.
    pub fn status(&self) -> Option<SharedString> {
        self.places
            .is_none()
            .then(|| self.copy.map_unreadable.clone())
    }
}

impl Render for MapFrame {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Light and dark: a theme change builds the style again.
        let tokens = style::Tokens::of(cx);
        if tokens != self.styled {
            self.styled = tokens;
            let built = style::build(&self.styled);
            self.map.update(cx, |map, cx| map.set_style(built, cx));
        }
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let header = h_flex()
            .id("map-header")
            .test_support()
            .gap_2()
            .px_4()
            .py_2()
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .text_sm()
                    .text_color(muted)
                    .child(self.copy.map.clone()),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(ui::FontWeight::SEMIBOLD)
                    .child(self.title.clone()),
            );
        let status = self.status().map(|line| {
            div()
                .id("map-status")
                .test_support()
                .px_4()
                .py_2()
                .border_t_1()
                .border_color(theme.border)
                .text_sm()
                .text_color(muted)
                .child(line)
        });
        let view = MapView::new(&self.map)
            .label(self.title.clone())
            .controls(Controls::none().zoom(Corner::TopRight))
            .w_full()
            .h(metrics::map_height());
        v_flex()
            .id("map")
            .test_support()
            .w_full()
            .overflow_hidden()
            .border_1()
            .border_color(theme.border)
            .rounded(theme.radius)
            .bg(theme.background)
            .child(header)
            .child(div().id("map-view").test_support().w_full().child(view))
            .children(status)
    }
}
