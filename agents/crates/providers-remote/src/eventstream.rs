// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The binary event-stream framing the signed cloud streams in: a prelude
//! (total length, headers length, CRC), typed headers, a payload and a
//! message CRC, all big-endian.

use std::collections::BTreeMap;

use model_router::TargetError;

const PRELUDE: usize = 12;
/// Largest frame accepted (the format's own limit is 16 MiB).
const MAX_FRAME: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// String headers only; other header types are skipped.
    pub headers: BTreeMap<String, String>,
    pub payload: Vec<u8>,
}

impl Frame {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).map(String::as_str)
    }
}

fn broken(why: &str) -> TargetError {
    TargetError::Transient(format!("broken event stream: {why}"))
}

fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

/// Accumulates bytes and yields whole frames.
#[derive(Default)]
pub struct Decoder {
    buf: Vec<u8>,
}

impl Decoder {
    pub fn push(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    /// The next whole frame, `Ok(None)` if more bytes are needed.
    pub fn next_frame(&mut self) -> Result<Option<Frame>, TargetError> {
        if self.buf.len() < PRELUDE {
            return Ok(None);
        }
        let total = be32(&self.buf[0..4]) as usize;
        let headers_len = be32(&self.buf[4..8]) as usize;
        if crc32fast::hash(&self.buf[0..8]) != be32(&self.buf[8..12]) {
            return Err(broken("prelude checksum"));
        }
        if total > MAX_FRAME || total < PRELUDE + 4 + headers_len {
            return Err(broken("frame length"));
        }
        if self.buf.len() < total {
            return Ok(None);
        }
        let frame: Vec<u8> = self.buf.drain(..total).collect();
        if crc32fast::hash(&frame[..total - 4]) != be32(&frame[total - 4..]) {
            return Err(broken("message checksum"));
        }
        let headers = parse_headers(&frame[PRELUDE..PRELUDE + headers_len])?;
        Ok(Some(Frame {
            headers,
            payload: frame[PRELUDE + headers_len..total - 4].to_vec(),
        }))
    }
}

fn parse_headers(mut b: &[u8]) -> Result<BTreeMap<String, String>, TargetError> {
    let mut out = BTreeMap::new();
    let take = |b: &mut &[u8], n: usize| -> Result<Vec<u8>, TargetError> {
        if b.len() < n {
            return Err(broken("header length"));
        }
        let (head, rest) = b.split_at(n);
        *b = rest;
        Ok(head.to_vec())
    };
    while !b.is_empty() {
        let n = take(&mut b, 1)?[0] as usize;
        let name = String::from_utf8_lossy(&take(&mut b, n)?).into_owned();
        let kind = take(&mut b, 1)?[0];
        let fixed = match kind {
            0 | 1 => Some(0),
            2 => Some(1),
            3 => Some(2),
            4 => Some(4),
            5 | 8 => Some(8),
            9 => Some(16),
            6 | 7 => None,
            _ => return Err(broken("header type")),
        };
        match fixed {
            Some(n) => {
                take(&mut b, n)?;
            }
            None => {
                let len = take(&mut b, 2)?;
                let len = u16::from_be_bytes([len[0], len[1]]) as usize;
                let value = take(&mut b, len)?;
                if kind == 7 {
                    out.insert(name, String::from_utf8_lossy(&value).into_owned());
                }
            }
        }
    }
    Ok(out)
}

/// Encodes a frame with string headers; the tests' fake server uses it.
pub fn encode(headers: &[(&str, &str)], payload: &[u8]) -> Vec<u8> {
    let mut h = Vec::new();
    for (k, v) in headers {
        h.push(k.len() as u8);
        h.extend_from_slice(k.as_bytes());
        h.push(7);
        h.extend_from_slice(&(v.len() as u16).to_be_bytes());
        h.extend_from_slice(v.as_bytes());
    }
    let total = PRELUDE + h.len() + payload.len() + 4;
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&(total as u32).to_be_bytes());
    out.extend_from_slice(&(h.len() as u32).to_be_bytes());
    let crc = crc32fast::hash(&out);
    out.extend_from_slice(&crc.to_be_bytes());
    out.extend_from_slice(&h);
    out.extend_from_slice(payload);
    let crc = crc32fast::hash(&out);
    out.extend_from_slice(&crc.to_be_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_survive_any_split() {
        let a = encode(
            &[(":event-type", "messageStart")],
            b"{\"role\":\"assistant\"}",
        );
        let b = encode(&[(":event-type", "messageStop")], b"{}");
        let all = [a, b].concat();
        for split in 0..all.len() {
            let mut d = Decoder::default();
            d.push(&all[..split]);
            let mut frames = Vec::new();
            while let Some(f) = d.next_frame().unwrap() {
                frames.push(f);
            }
            d.push(&all[split..]);
            while let Some(f) = d.next_frame().unwrap() {
                frames.push(f);
            }
            assert_eq!(frames.len(), 2);
            assert_eq!(frames[1].header(":event-type"), Some("messageStop"));
        }
    }

    #[test]
    fn a_corrupt_frame_is_refused() {
        let mut f = encode(&[(":event-type", "x")], b"{}");
        let last = f.len() - 5;
        f[last] ^= 1;
        let mut d = Decoder::default();
        d.push(&f);
        assert!(d.next_frame().is_err());
    }
}
