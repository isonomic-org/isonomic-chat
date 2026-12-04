// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Routes one model request across providers (W1): ordered fallback,
//! bounded retries, and usage metered per app and per project.
//!
//! This is the routing half of the engine's model gateway for remote
//! models. It is generic over [`Target`] so it sits behind the inference
//! repo's provider trait and stays swappable: the engine wraps each
//! configured provider as a target and exposes the router itself as one
//! provider.

mod pause;
mod stream;
mod usage;

pub use pause::{Pause, TokioPause};
pub use stream::{Event, EventStream, ReplyStream, RoutedStream, StreamRoute, StreamTarget};
pub use usage::{Usage, UsageBook, UsageKey};

use std::time::Duration;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

/// A provider failure, classified so the router knows whether to retry,
/// move on, or stop.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TargetError {
    /// Rate limits, timeouts, 5xx: worth retrying here.
    #[error("transient: {0}")]
    Transient(String),
    /// Bad key, unknown model, region off: try the next provider.
    #[error("unavailable: {0}")]
    Unavailable(String),
    /// The request itself is wrong (too long, refused by policy): no
    /// provider will do better, so stop.
    #[error("rejected: {0}")]
    Rejected(String),
}

#[async_trait]
pub trait Target<Req: Sync, Rep>: Send + Sync {
    fn name(&self) -> &str;
    async fn call(&self, req: &Req) -> Result<(Rep, Usage), TargetError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetryPolicy {
    /// Extra attempts on one target after a transient failure.
    pub retries: u8,
    /// Pause before the first retry; it doubles on each further one.
    pub backoff: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            retries: 1,
            backoff: Duration::from_millis(250),
        }
    }
}

impl RetryPolicy {
    /// The pause before retry number `n` (1-based).
    pub fn backoff_for(&self, n: u8) -> Duration {
        self.backoff
            .saturating_mul(1u32 << u32::from(n.saturating_sub(1)).min(16))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("every provider failed: {}", .attempts.iter().map(|(t, e)| format!("{t}: {e}")).collect::<Vec<_>>().join("; "))]
pub struct RouteError {
    pub attempts: Vec<(String, TargetError)>,
}

/// One routed model: targets in the order the person set them.
pub struct Route<Req, Rep> {
    pub targets: Vec<Box<dyn Target<Req, Rep>>>,
    pub retry: RetryPolicy,
    pub pause: std::sync::Arc<dyn Pause>,
}

pub struct Routed<Rep> {
    pub reply: Rep,
    pub served_by: String,
    pub usage: Usage,
}

impl<Req: Sync, Rep> Route<Req, Rep> {
    pub async fn call(
        &self,
        req: &Req,
        book: &UsageBook,
        key: &UsageKey,
    ) -> Result<Routed<Rep>, RouteError> {
        let mut attempts = Vec::new();
        for target in &self.targets {
            for attempt in 0..=self.retry.retries {
                if attempt > 0 {
                    self.pause.pause(self.retry.backoff_for(attempt)).await;
                }
                match target.call(req).await {
                    Ok((reply, usage)) => {
                        book.record(key, target.name(), usage);
                        return Ok(Routed {
                            reply,
                            served_by: target.name().to_owned(),
                            usage,
                        });
                    }
                    Err(e) => {
                        let stop = matches!(e, TargetError::Rejected(_));
                        let next = matches!(e, TargetError::Unavailable(_));
                        attempts.push((target.name().to_owned(), e));
                        if stop {
                            return Err(RouteError { attempts });
                        }
                        if next {
                            break;
                        }
                    }
                }
            }
        }
        Err(RouteError { attempts })
    }
}

#[cfg(test)]
mod tests;
