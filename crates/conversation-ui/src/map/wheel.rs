// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The thread takes vertical wheel events during capture, before a map's
//! bubble handler runs. Take only a modified wheel over this map first.

use ui::maps::{Map, ScreenPoint};
use ui::prelude::*;
use ui::{
    DispatchPhase, Entity, HitboxBehavior, LINES_PER_NOTCH, ScrollDelta, ScrollEvent, ScrollSource,
    canvas, wheel_zoom_delta,
};

pub(super) fn capture(map: Entity<Map>) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, _| {
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture
                    || !(event.modifiers.control || event.modifiers.platform)
                    || event.source == ScrollSource::Touch
                    || !hitbox.should_handle_scroll(window)
                {
                    return;
                }
                let delta = match event.delta {
                    ScrollDelta::Pixels(p) => wheel_zoom_delta(f64::from(f32::from(p.y)), false),
                    ScrollDelta::Lines(l) => {
                        wheel_zoom_delta(f64::from(l.y) / LINES_PER_NOTCH, true)
                    }
                };
                if delta != 0.0 {
                    let p = event.position - bounds.origin;
                    let at = ScreenPoint::new(f64::from(f32::from(p.x)), f64::from(f32::from(p.y)));
                    map.update(cx, |map, cx| map.zoom_by(delta, Some(at), cx));
                    cx.stop_propagation();
                }
            });
        },
    )
    .absolute()
    .size_full()
}
