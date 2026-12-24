// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every feature the conversation kit carries for an app, end to end:
//! through the kit's host (`SdkHost`) and model (`Thread`), over the SDK's
//! client and protocol, to an engine's session host and models. The list
//! of features, and which scenario covers each, is
//! `docs/feature-coverage.md`; each scenario names the ids it covers.
//!
//! By default the scenarios run on the SDK's in-memory engine, with a
//! scripted model, as part of `cargo test --workspace`. Pointed at a real
//! engine they run there instead, on its own models and connections:
//!
//! ```text
//! ISONOMIC_ENGINE_SOCKET=/path/to/window.sock \
//! ISONOMIC_FEATURE_MODELS=all \
//! ISONOMIC_ENGINE_RESTART='<command that restarts the engine>' \
//! cargo test -p conversation-sdk --test features -- --test-threads=1 --nocapture
//! ```
//!
//! Use a test engine, never a person's: the scenarios create, archive and
//! purge sessions of their own app (`com.isonomic.features`). The settings
//! are listed in `backend::env`. A scenario that cannot run on the engine
//! it was given says so (`feature: skipped: …`) and returns.

mod approvals;
mod artifacts;
mod ask_tools;
mod asks;
mod backend;
mod connectors;
mod context;
mod files;
mod install;
mod load;
#[path = "../mint/mod.rs"]
mod mint;
mod models;
mod presets;
mod providers;
mod recovery;
mod servers;
mod session_tools;
mod sessions;
// Its test engine listens on a Unix socket.
#[cfg(unix)]
mod socket;
mod steps;
mod turns;
mod versions;
