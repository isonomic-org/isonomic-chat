// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The stress suite: everything the conversation kit depends on, driven
//! through the kit's own host (`SdkHost`) and model (`Thread`) against the
//! in-memory engine, which runs the real session host and the real client.
//!
//! Opt-in, and not part of `cargo test --workspace`:
//!
//! ```text
//! cargo test -p conversation-sdk --release --test stress -- --test-threads=1
//! ```
//!
//! `STRESS_SCALE` multiplies every size (1 by default; 0.1 for a quick
//! look, 10 for a soak). One thread, because the memory scenarios read the
//! process's resident size. Lines that start with `stress:` are measures.
//!
//! A scenario that passes holds the platform to what the kit relies on. A
//! known breakage asserts what should happen and is `#[ignore]`d with the
//! id of its entry in `docs/stress-report.md`; it fails until the platform
//! is fixed, and reproduces with:
//!
//! ```text
//! cargo test -p conversation-sdk --release --test stress -- --ignored <name>
//! ```

mod errors;
mod memory;
mod payloads;
mod reconnects;
mod restarts;
mod rig;
mod sessions;
mod stops;
mod threads;
mod tools;
