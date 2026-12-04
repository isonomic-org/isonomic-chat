// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! What the clients share: error classification and the server-sent
//! events framing.

use bytes::Bytes;
use futures_core::Stream;
use futures_util::StreamExt;
use model_router::TargetError;

/// Longest provider error text kept in an error.
const MAX_DETAIL: usize = 512;

/// Classifies a failed HTTP status for the router.
pub fn classify(status: u16, body: &str) -> TargetError {
    let detail = format!("{status} {}", truncate(body.trim()));
    match status {
        408 | 425 | 429 | 500..=599 => TargetError::Transient(detail),
        401 | 403 | 404 => TargetError::Unavailable(detail),
        _ => TargetError::Rejected(detail),
    }
}

/// Classifies a transport failure: a connection or a timeout is worth a
/// retry; anything else (a bad URL, a TLS failure) is not this host's day.
pub fn transport(e: &reqwest::Error) -> TargetError {
    if e.is_connect() || e.is_timeout() || e.is_body() || e.is_decode() {
        TargetError::Transient(e.to_string())
    } else {
        TargetError::Unavailable(e.to_string())
    }
}

fn truncate(s: &str) -> &str {
    match s.char_indices().nth(MAX_DETAIL) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

/// Sends a request and returns the response if it succeeded, the
/// classified failure otherwise.
pub async fn send(req: reqwest::RequestBuilder) -> Result<reqwest::Response, TargetError> {
    let resp = req.send().await.map_err(|e| transport(&e))?;
    let status = resp.status().as_u16();
    if (200..300).contains(&status) {
        return Ok(resp);
    }
    let body = resp.text().await.unwrap_or_default();
    Err(classify(status, &body))
}

/// The response body as a byte stream with transport errors classified.
pub fn body(
    resp: reqwest::Response,
) -> impl Stream<Item = Result<Bytes, TargetError>> + Send + 'static {
    resp.bytes_stream().map(|r| r.map_err(|e| transport(&e)))
}

/// Splits a server-sent events body into each event's data. Multi-line
/// data is joined with newlines; comments and other fields are skipped; the
/// conventional `[DONE]` sentinel ends the stream.
pub fn sse_data<S>(bytes: S) -> impl Stream<Item = Result<String, TargetError>> + Send + 'static
where
    S: Stream<Item = Result<Bytes, TargetError>> + Send + 'static,
{
    async_stream::stream! {
        let mut bytes = Box::pin(bytes);
        let mut buf: Vec<u8> = Vec::new();
        let mut data: Vec<String> = Vec::new();
        loop {
            while let Some(nl) = buf.iter().position(|&b| b == b'\n') {
                let mut line: Vec<u8> = buf.drain(..=nl).collect();
                line.pop();
                if line.last() == Some(&b'\r') {
                    line.pop();
                }
                let line = String::from_utf8_lossy(&line).into_owned();
                if line.is_empty() {
                    if !data.is_empty() {
                        let event = data.join("\n");
                        data.clear();
                        if event == "[DONE]" {
                            return;
                        }
                        yield Ok(event);
                    }
                } else if let Some(rest) = line.strip_prefix("data:") {
                    data.push(rest.strip_prefix(' ').unwrap_or(rest).to_owned());
                }
            }
            match bytes.next().await {
                Some(Ok(chunk)) => buf.extend_from_slice(&chunk),
                Some(Err(e)) => {
                    yield Err(e);
                    return;
                }
                None => break,
            }
        }
        if !data.is_empty() {
            let event = data.join("\n");
            if event != "[DONE]" {
                yield Ok(event);
            }
        }
    }
}

/// Parses one event's JSON, classifying a malformed one as transient.
pub fn json(data: &str) -> Result<serde_json::Value, TargetError> {
    serde_json::from_str(data)
        .map_err(|e| TargetError::Transient(format!("malformed event from the provider: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunks(parts: &[&'static str]) -> impl Stream<Item = Result<Bytes, TargetError>> + Send {
        futures_util::stream::iter(
            parts
                .iter()
                .map(|p| Ok(Bytes::from_static(p.as_bytes())))
                .collect::<Vec<_>>(),
        )
    }

    #[tokio::test]
    async fn events_split_across_reads_and_lines() {
        let s = sse_data(chunks(&[
            ": keep-alive\r\n\r\nda",
            "ta: {\"a\":1}\r\n\r\ndata: x\ndata: y\n\n",
            "data: [DONE]\n\ndata: after\n\n",
        ]));
        let got: Vec<_> = s.map(Result::unwrap).collect().await;
        assert_eq!(got, ["{\"a\":1}", "x\ny"]);
    }

    #[test]
    fn statuses_route_as_the_router_expects() {
        assert!(matches!(classify(429, ""), TargetError::Transient(_)));
        assert!(matches!(classify(503, ""), TargetError::Transient(_)));
        assert!(matches!(classify(401, ""), TargetError::Unavailable(_)));
        assert!(matches!(classify(404, ""), TargetError::Unavailable(_)));
        assert!(matches!(classify(400, ""), TargetError::Rejected(_)));
        let long = "x".repeat(4096);
        let TargetError::Rejected(d) = classify(400, &long) else {
            unreachable!()
        };
        assert!(d.len() < 600);
    }
}
