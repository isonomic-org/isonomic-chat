// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The map's style, built from the theme's tokens: the muted ground, the
//! places in the primary colour, their names in the foreground colour with
//! a halo of the background.

use super::PLACES_SOURCE;
use crate::metrics;
use serde_json::json;
use ui::component::ActiveTheme as _;
use ui::maps::{Color, Expression, Layer, LayerPosition, PropertyValue, Style};
use ui::{App, Hsla, Rgba};

/// The theme colours the style is built from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Tokens {
    ground: Hsla,
    place: Hsla,
    text: Hsla,
    halo: Hsla,
}

impl Tokens {
    pub(super) fn of(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            ground: theme.muted,
            place: theme.primary,
            text: theme.foreground,
            halo: theme.background,
        }
    }
}

fn color(c: Hsla) -> Color {
    let c = Rgba::from(c);
    Color::rgba(c.r, c.g, c.b, c.a)
}

fn of_type(kind: &str) -> Expression {
    Expression::parse_filter(&json!(["==", ["geometry-type"], kind]))
        .expect("a geometry type filter")
}

/// The style: ground, areas, lines, points and names, bottom to top.
pub(super) fn build(tokens: &Tokens) -> Style {
    let (place, halo) = (color(tokens.place), color(tokens.halo));
    let mut style = Style::new();
    style.add_source(ui::maps::SourceSpec::geojson(PLACES_SOURCE));
    let mut layers = vec![Layer::background("ground", color(tokens.ground))];

    let mut areas = Layer::fill("areas", PLACES_SOURCE, "", place).filter(of_type("Polygon"));
    set(areas.set_paint("fill-opacity", metrics::MAP_AREA_OPACITY));
    layers.push(areas);

    let routes = Layer::line("routes", PLACES_SOURCE, "", place, metrics::MAP_LINE_WIDTH)
        .filter(of_type("LineString"));
    layers.push(routes);

    let mut points = Layer::circle(
        "points",
        PLACES_SOURCE,
        "",
        place,
        metrics::MAP_PLACE_RADIUS,
    )
    .filter(of_type("Point"));
    set(points.set_paint("circle-stroke-color", halo));
    set(points.set_paint("circle-stroke-width", metrics::MAP_PLACE_STROKE));
    layers.push(points);

    let mut names = Layer::label("names", PLACES_SOURCE, "", "name").filter(of_type("Point"));
    set(names.set_layout(
        "text-field",
        PropertyValue::from_value(json!(["coalesce", ["get", "name"], ["get", "title"], ""])),
    ));
    set(names.set_layout("text-size", metrics::MAP_LABEL_SIZE));
    set(names.set_layout("text-anchor", "top"));
    set(names.set_layout("text-offset", [0.0, metrics::MAP_LABEL_OFFSET]));
    set(names.set_paint("text-color", color(tokens.text)));
    set(names.set_paint("text-halo-color", halo));
    set(names.set_paint("text-halo-width", metrics::MAP_PLACE_STROKE));
    layers.push(names);

    for layer in layers {
        set(style.add_layer(layer, LayerPosition::Top));
    }
    style
}

/// A property the style sets is always one the engine reads.
fn set<E: std::fmt::Debug>(result: Result<(), E>) {
    debug_assert!(result.is_ok(), "{result:?}");
}
