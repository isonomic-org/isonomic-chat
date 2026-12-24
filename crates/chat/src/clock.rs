// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The wall clock, for how long ago a chat was active.

use std::time::{SystemTime, UNIX_EPOCH};

/// Milliseconds since the epoch, now.
pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

/// How many midnights, on this computer's clock, lie between then and now.
pub(crate) fn days_since(at_ms: u64) -> u64 {
    use chrono::{Datelike as _, Local, TimeZone as _};
    let day = |ms: u64| {
        let ms = i64::try_from(ms).ok()?;
        Some(Local.timestamp_millis_opt(ms).single()?.num_days_from_ce())
    };
    let days = day(now_ms()).zip(day(at_ms)).map(|(now, then)| now - then);
    u64::try_from(days.unwrap_or_default()).unwrap_or_default()
}
