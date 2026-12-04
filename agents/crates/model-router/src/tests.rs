// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::*;

struct Scripted {
    name: &'static str,
    replies: Mutex<Vec<Result<(), TargetError>>>,
}

fn scripted(
    name: &'static str,
    mut replies: Vec<Result<(), TargetError>>,
) -> Box<dyn Target<(), &'static str>> {
    replies.reverse();
    Box::new(Scripted {
        name,
        replies: Mutex::new(replies),
    })
}

#[async_trait]
impl Target<(), &'static str> for Scripted {
    fn name(&self) -> &str {
        self.name
    }
    async fn call(&self, _: &()) -> Result<(&'static str, Usage), TargetError> {
        let next = self.replies.lock().unwrap().pop().unwrap_or(Ok(()));
        next.map(|()| {
            (
                self.name,
                Usage {
                    input_tokens: 10,
                    output_tokens: 5,
                },
            )
        })
    }
}

/// Records each pause instead of sleeping.
#[derive(Default)]
struct Pauses(Mutex<Vec<Duration>>);

impl Pause for Pauses {
    fn pause(
        &self,
        d: Duration,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
        self.0.lock().unwrap().push(d);
        Box::pin(std::future::ready(()))
    }
}

fn key() -> UsageKey {
    UsageKey {
        app: "chat".into(),
        project: Some("p".into()),
    }
}

#[tokio::test]
async fn retries_then_falls_back_then_meters() {
    let pauses = Arc::new(Pauses::default());
    let route = Route {
        targets: vec![
            scripted(
                "a",
                vec![
                    Err(TargetError::Transient("429".into())),
                    Err(TargetError::Transient("503".into())),
                ],
            ),
            scripted("b", vec![Err(TargetError::Unavailable("bad key".into()))]),
            scripted("c", vec![]),
        ],
        retry: RetryPolicy {
            retries: 1,
            backoff: Duration::from_millis(100),
        },
        pause: pauses.clone(),
    };
    let book = UsageBook::default();
    let r = route.call(&(), &book, &key()).await.unwrap();
    assert_eq!(r.served_by, "c");
    assert_eq!(*pauses.0.lock().unwrap(), [Duration::from_millis(100)]);
    assert_eq!(
        book.total(&key()),
        Usage {
            input_tokens: 10,
            output_tokens: 5
        }
    );
}

#[tokio::test]
async fn a_rejected_request_stops() {
    let route = Route {
        targets: vec![
            scripted("a", vec![Err(TargetError::Rejected("too long".into()))]),
            scripted("b", vec![]),
        ],
        retry: RetryPolicy::default(),
        pause: Arc::new(Pauses::default()),
    };
    let err = route
        .call(&(), &UsageBook::default(), &key())
        .await
        .err()
        .unwrap();
    assert_eq!(err.attempts.len(), 1);
}

#[test]
fn backoff_doubles() {
    let p = RetryPolicy {
        retries: 3,
        backoff: Duration::from_millis(100),
    };
    assert_eq!(p.backoff_for(1), Duration::from_millis(100));
    assert_eq!(p.backoff_for(3), Duration::from_millis(400));
}

mod streams {
    use super::*;
    use futures_util::StreamExt;

    type Script = Vec<Result<Vec<Result<Event<&'static str>, TargetError>>, TargetError>>;

    /// Each `open` takes the next scripted outcome: an open error, or the
    /// events the stream yields.
    struct StreamScripted {
        name: &'static str,
        opens: Mutex<Script>,
    }

    fn target(name: &'static str, mut opens: Script) -> Arc<dyn StreamTarget<(), &'static str>> {
        opens.reverse();
        Arc::new(StreamScripted {
            name,
            opens: Mutex::new(opens),
        })
    }

    #[async_trait]
    impl StreamTarget<(), &'static str> for StreamScripted {
        fn name(&self) -> &str {
            self.name
        }
        async fn open(&self, _: &()) -> Result<EventStream<&'static str>, TargetError> {
            let next = self.opens.lock().unwrap().pop();
            let events = next.unwrap_or_else(|| Ok(vec![Ok(Event::Chunk(self.name))]))?;
            Ok(Box::pin(futures_util::stream::iter(events)))
        }
    }

    fn route(
        targets: Vec<Arc<dyn StreamTarget<(), &'static str>>>,
    ) -> StreamRoute<(), &'static str> {
        StreamRoute {
            targets,
            retry: RetryPolicy::default(),
            pause: Arc::new(Pauses::default()),
        }
    }

    const USAGE: Usage = Usage {
        input_tokens: 7,
        output_tokens: 3,
    };

    #[tokio::test]
    async fn a_failure_before_the_first_chunk_falls_back() {
        let r = route(vec![
            target(
                "a",
                vec![
                    Err(TargetError::Transient("503".into())),
                    Ok(vec![Err(TargetError::Unavailable("overloaded".into()))]),
                ],
            ),
            target(
                "b",
                vec![Ok(vec![
                    Ok(Event::Chunk("he")),
                    Ok(Event::Chunk("llo")),
                    Ok(Event::Usage(USAGE)),
                ])],
            ),
        ]);
        let book = Arc::new(UsageBook::default());
        let routed = r.open(&(), book.clone(), key()).await.unwrap();
        assert_eq!(routed.served_by, "b");
        assert_eq!(routed.attempts.len(), 2);
        let chunks: Vec<_> = routed.stream.map(Result::unwrap).collect().await;
        assert_eq!(chunks, ["he", "llo"]);
        assert_eq!(book.total(&key()), USAGE);
    }

    #[tokio::test]
    async fn a_failure_after_the_first_chunk_ends_the_stream() {
        let r = route(vec![
            target(
                "a",
                vec![Ok(vec![
                    Ok(Event::Chunk("he")),
                    Err(TargetError::Transient("reset".into())),
                ])],
            ),
            target("b", vec![]),
        ]);
        let routed = r
            .open(&(), Arc::new(UsageBook::default()), key())
            .await
            .unwrap();
        assert_eq!(routed.served_by, "a");
        let items: Vec<_> = routed.stream.collect().await;
        assert_eq!(items[0], Ok("he"));
        assert!(matches!(items[1], Err(TargetError::Transient(_))));
    }

    #[tokio::test]
    async fn a_rejection_stops_the_route() {
        let r = route(vec![
            target("a", vec![Err(TargetError::Rejected("too long".into()))]),
            target("b", vec![]),
        ]);
        let err = r
            .open(&(), Arc::new(UsageBook::default()), key())
            .await
            .err()
            .unwrap();
        assert_eq!(err.attempts.len(), 1);
    }
}
