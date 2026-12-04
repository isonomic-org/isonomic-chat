// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

/// Tokens one call used, as the provider reported them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
}

/// Who a call is metered to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct UsageKey {
    pub app: String,
    pub project: Option<String>,
}

/// Running totals per key and provider. The engine persists it; this is the
/// in-memory ledger it flushes from.
#[derive(Default)]
pub struct UsageBook {
    totals: Mutex<BTreeMap<(UsageKey, String), Usage>>,
}

impl UsageBook {
    pub fn record(&self, key: &UsageKey, provider: &str, usage: Usage) {
        let mut t = self.totals.lock().unwrap();
        let e = t.entry((key.clone(), provider.to_owned())).or_default();
        e.input_tokens += usage.input_tokens;
        e.output_tokens += usage.output_tokens;
    }

    pub fn total(&self, key: &UsageKey) -> Usage {
        let t = self.totals.lock().unwrap();
        t.iter()
            .filter(|((k, _), _)| k == key)
            .fold(Usage::default(), |a, (_, u)| Usage {
                input_tokens: a.input_tokens + u.input_tokens,
                output_tokens: a.output_tokens + u.output_tokens,
            })
    }
}
