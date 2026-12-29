// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The single re-export of Isonomic UI.
//!
//! Every other crate in this repository depends on `ui` for its interface and
//! never names Isonomic UI or GPUI directly, so moving the UI pin (`UI_REF`
//! here, or the SDK's when this repository has none) is a change to this
//! crate alone.
//!
//! - `ui::*` is GPUI, through the Isonomic UI facade, which apps reach
//!   through the SDK (`isonomic_app::ui`).
//! - [`component`], [`base`] and [`assets`] are Isonomic UI's layers.
//! - [`extra`] holds the conversation components (tool call card, approval
//!   card, message action bar and the rest of the queue).
//! - [`views`] draws a view document live with those components.
//! - [`maps`] is the map engine: a map entity and its view element.
//!
//! GPUI's macros expand to paths that start with `gpui::`. A crate that uses
//! them (derives, `#[ui::test]`) adds `extern crate ui as gpui;` at its root:
//! an alias for this crate, not a dependency on GPUI.

pub use isonomic_app::ui::*;

/// The conversation components and the other components queued on the
/// Isonomic UI foundation, through the SDK.
pub use isonomic_app::extra;

/// View documents drawn live with Isonomic UI components: the pane, its
/// host and store, edits and diagnostics.
pub use views_gpui as views;

/// The map engine: the map entity, its view element, styles built in code
/// and GeoJSON data.
pub use isonomic_maps as maps;

/// Wheel units and zoom response shared with the map view.
pub use isonomic_maps_core::{LINES_PER_NOTCH, wheel_zoom_delta};
