// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Streaming routes. A stream can move to the next provider only until its
//! first chunk reaches the caller; after that a failure ends the stream,
//! because half an answer cannot be replayed from somewhere else.

use std::pin::Pin;
use std::sync::Arc;

use async_trait::async_trait;
use futures_core::Stream;
use futures_util::stream::{self, StreamExt};

use crate::{Pause, RetryPolicy, RouteError, TargetError, Usage, UsageBook, UsageKey};

/// What a provider streams: content, and usage when it reports it
/// (usually once, on the last chunk).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event<C> {
    Chunk(C),
    Usage(Usage),
}

pub type EventStream<C> = Pin<Box<dyn Stream<Item = Result<Event<C>, TargetError>> + Send>>;

/// What the caller reads: content only; usage goes to the book.
pub type ReplyStream<C> = Pin<Box<dyn Stream<Item = Result<C, TargetError>> + Send>>;

#[async_trait]
pub trait StreamTarget<Req: Sync, C>: Send + Sync {
    fn name(&self) -> &str;
    /// Sends the request. An `Err` here, or as the stream's first item,
    /// lets the router try again or move on.
    async fn open(&self, req: &Req) -> Result<EventStream<C>, TargetError>;
}

/// One routed model whose replies stream: targets in the person's order.
pub struct StreamRoute<Req, C> {
    pub targets: Vec<Arc<dyn StreamTarget<Req, C>>>,
    pub retry: RetryPolicy,
    pub pause: Arc<dyn Pause>,
}

pub struct RoutedStream<C> {
    pub served_by: String,
    /// Failures on the way to the provider that served it.
    pub attempts: Vec<(String, TargetError)>,
    pub stream: ReplyStream<C>,
}

impl<Req: Sync, C: Send + 'static> StreamRoute<Req, C> {
    pub async fn open(
        &self,
        req: &Req,
        book: Arc<UsageBook>,
        key: UsageKey,
    ) -> Result<RoutedStream<C>, RouteError> {
        let mut attempts = Vec::new();
        for target in &self.targets {
            let name = target.name().to_owned();
            for attempt in 0..=self.retry.retries {
                if attempt > 0 {
                    self.pause.pause(self.retry.backoff_for(attempt)).await;
                }
                let opened = match target.open(req).await {
                    Ok(events) => first_chunk(events, &book, &key, &name).await,
                    Err(e) => Err(e),
                };
                match opened {
                    Ok((first, rest)) => {
                        return Ok(RoutedStream {
                            stream: meter(first, rest, book, key, name.clone()),
                            served_by: name,
                            attempts,
                        });
                    }
                    Err(e) => {
                        let stop = matches!(e, TargetError::Rejected(_));
                        let next = matches!(e, TargetError::Unavailable(_));
                        attempts.push((name.clone(), e));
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

/// Reads up to the first chunk, metering any usage before it.
async fn first_chunk<C>(
    mut events: EventStream<C>,
    book: &UsageBook,
    key: &UsageKey,
    name: &str,
) -> Result<(Option<C>, EventStream<C>), TargetError> {
    loop {
        match events.next().await {
            Some(Ok(Event::Usage(u))) => book.record(key, name, u),
            Some(Ok(Event::Chunk(c))) => return Ok((Some(c), events)),
            Some(Err(e)) => return Err(e),
            None => return Ok((None, events)),
        }
    }
}

fn meter<C: Send + 'static>(
    first: Option<C>,
    rest: EventStream<C>,
    book: Arc<UsageBook>,
    key: UsageKey,
    name: String,
) -> ReplyStream<C> {
    let rest = rest.filter_map(move |item| {
        let out = match item {
            Ok(Event::Chunk(c)) => Some(Ok(c)),
            Ok(Event::Usage(u)) => {
                book.record(&key, &name, u);
                None
            }
            Err(e) => Some(Err(e)),
        };
        std::future::ready(out)
    });
    Box::pin(stream::iter(first.map(Ok)).chain(rest))
}
