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
mod wheel;

use crate::ConversationCopy;
use crate::metrics;
use std::rc::Rc;
use ui::component::label::Label;
use ui::component::{ActiveTheme as _, h_flex, v_flex};
use ui::maps::{Camera, Controls, Corner, GeoJson, LngLat, LngLatBounds, Map, MapEvent};
use ui::maps::{MapOptions, MapView, PLACES_SOURCE, Place, PointerEvent, Popup, SourceConfig};
use ui::prelude::*;
use ui::{Entity, SharedString, Subscription, TestSupportExt as _, Window, div};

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
        let mut positions = data
            .shapes()
            .into_iter()
            .flat_map(|shape| shape.parts)
            .flatten();
        let bounds = positions.next().map(|first| {
            positions.fold(LngLatBounds::new(first, first), |bounds, at| {
                bounds.extend(at)
            })
        });
        Some(Self {
            count: data.len(),
            data,
            bounds,
        })
    }
}

// Keep the themed GeoJSON layers so a route and its stops can share a map.
// The engine returns all hits, including any line behind the clicked dot.
fn clicked_place(click: &PointerEvent) -> Option<Place> {
    let hit = click.features.iter().find(|hit| {
        hit.source == PLACES_SOURCE && matches!(hit.layer.as_str(), "points" | "names")
    })?;
    let text = |keys: &[&str]| {
        keys.iter()
            .find_map(|key| hit.property(key)?.as_str().filter(|s| !s.trim().is_empty()))
    };
    let place = Place::new(text(&["name", "title"])?, click.lnglat);
    Some(match text(&["detail", "address", "description"]) {
        Some(detail) => place.detail(detail),
        None => place,
    })
}

/// A places document in its frame: a header with the word Map and the
/// document's title, the live map, and a line when the document could not
/// be read.
pub struct MapFrame {
    title: SharedString,
    version: u32,
    places: Option<Places>,
    map: Entity<Map>,
    selected: Option<Place>,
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
                    .interactive_layers(["points", "names"])
                    .source(PLACES_SOURCE, SourceConfig::geojson(data))
                    .camera(Camera::at(LngLat::new(0.0, 0.0)).zoom(0.0)),
                cx,
            )
        });
        // The map has its size only once its view is laid out: the
        // camera is fitted on the first event after that.
        let events = cx.subscribe(&map, |this, _, event: &MapEvent, cx| {
            this.fit(cx);
            if let MapEvent::Click(click) = event {
                this.selected = clicked_place(click);
                cx.notify();
            }
        });
        Self {
            title: title.into(),
            version,
            places,
            map,
            selected: None,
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
        self.selected = None;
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
        let mut view = MapView::new(&self.map)
            .cooperative(true)
            .label(self.title.clone())
            .controls(Controls::none().zoom(Corner::TopRight))
            .w_full()
            .h(metrics::map_height());
        if let Some(place) = &self.selected {
            let frame = cx.entity();
            let popup = Popup::new(place.at)
                .offset(metrics::MAP_PLACE_RADIUS)
                .child(
                    div()
                        .id("map-selection")
                        .test_support()
                        .font_weight(ui::FontWeight::SEMIBOLD)
                        .child(Label::new(place.name.clone())),
                )
                .children(place.detail.clone().map(Label::new))
                .on_close(move |_, cx| {
                    frame.update(cx, |frame, cx| {
                        frame.selected = None;
                        cx.notify();
                    });
                });
            view = view.popup(popup);
        }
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
            .child(
                div()
                    .id("map-view")
                    .test_support()
                    .relative()
                    .w_full()
                    .child(wheel::capture(self.map.clone()))
                    .child(view),
            )
            .children(status)
    }
}
