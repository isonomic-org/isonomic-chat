// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The time Chat shows. It is the app's clock, which a UI test can stop
//! and move; what is kept is stamped with the computer's own.

use std::time::{SystemTime, UNIX_EPOCH};
use ui::App;

fn millis(at: SystemTime) -> u64 {
    at.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

/// Milliseconds since the epoch, on the app's clock.
pub(crate) fn shown_ms(cx: &App) -> u64 {
    millis(ui::clock::now(cx))
}

/// Milliseconds since the epoch, on the computer's clock.
pub(crate) fn kept_ms() -> u64 {
    millis(SystemTime::now())
}

/// The hour of the day here, on the app's clock.
pub(crate) fn hour(cx: &App) -> u32 {
    use chrono::{DateTime, Local, Timelike as _};
    DateTime::<Local>::from(ui::clock::now(cx)).hour()
}

/// How many midnights, where this computer is, lie between then and now.
pub(crate) fn days_since(at_ms: u64, cx: &App) -> u64 {
    use chrono::{Datelike as _, Local, TimeZone as _};
    let day = |ms: u64| {
        let ms = i64::try_from(ms).ok()?;
        Some(Local.timestamp_millis_opt(ms).single()?.num_days_from_ce())
    };
    let days = day(shown_ms(cx))
        .zip(day(at_ms))
        .map(|(now, then)| now - then);
    u64::try_from(days.unwrap_or_default()).unwrap_or_default()
}
