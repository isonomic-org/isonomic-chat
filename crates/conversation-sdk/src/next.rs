// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a session stream does with each SDK update.

use crate::{cross, sdk};
use conversation_model::Update;
use conversation_model::schema::{LiveDelta, Seq, SessionEvent};
use isonomic_client::SessionUpdate;
use isonomic_proto::agents::EndReason;

/// What a session stream does with one SDK update.
#[derive(Debug, Clone, PartialEq)]
pub enum Next {
    /// Deliver this update.
    Update(Update),
    /// The stream ended after delivering everything up to this `seq`:
    /// subscribe again from it, missing nothing.
    Again(Seq),
    /// Pass this update over and read on: a live delta that cannot be read
    /// here. Deltas are lossy, so the durable event after it carries the
    /// text in full.
    Skip,
    /// End the stream, so the view follows again from its last `seq`.
    Stop,
}

/// Sort one SDK update for a session stream: an event, a delta or the end
/// of a session gone or out of reach is delivered; a stream that fell behind is opened again
/// from where it stopped; a gap is reported and passed over, and the SDK's
/// stream goes on with the event after it. An event that cannot be read
/// here is a gap of its own, and a delta that cannot be read is passed
/// over: following again would meet the same one and never get past it. A
/// kind a later SDK adds ends the stream, so the view follows again rather
/// than miss what it carried.
pub fn next(update: SessionUpdate) -> Next {
    sort(update, |event| cross(event).ok(), |delta| cross(delta).ok())
}

/// [`next`], reading events and deltas with `event` and `delta`.
fn sort(
    update: SessionUpdate,
    event: impl FnOnce(&sdk::SessionEvent) -> Option<SessionEvent>,
    delta: impl FnOnce(&sdk::LiveDelta) -> Option<LiveDelta>,
) -> Next {
    match update {
        SessionUpdate::Event(sent) => {
            let seq = sent.seq;
            event(&sent).map_or(
                Next::Update(Update::Gap {
                    after: seq.saturating_sub(1),
                    next: seq.saturating_add(1),
                }),
                |event| Next::Update(Update::Event(Box::new(event))),
            )
        }
        SessionUpdate::Delta(sent) => {
            delta(&sent).map_or(Next::Skip, |delta| Next::Update(Update::Delta(delta)))
        }
        // Purged, or no longer this app's to read: closed here.
        SessionUpdate::Ended(EndReason::Purged | EndReason::Revoked | EndReason::AccessLost) => {
            Next::Update(Update::Ended)
        }
        // The engine is stopping, or a reason not known here: followed
        // again, it goes on once the engine is back.
        SessionUpdate::Ended(_) => Next::Stop,
        SessionUpdate::Behind { after } => Next::Again(after),
        SessionUpdate::Gap { after, next } => Next::Update(Update::Gap { after, next }),
        _ => Next::Stop,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn event(seq: Seq) -> SessionUpdate {
        let event = json!({"session": "s1", "seq": seq, "at": 0, "type": "x.later"});
        SessionUpdate::Event(Box::new(serde_json::from_value(event).unwrap()))
    }

    fn delta() -> SessionUpdate {
        let delta = json!({
            "session": "s1", "turn": "t1", "step": "p1", "after_seq": 3,
            "block": 0, "kind": "text", "text": "Hel",
        });
        SessionUpdate::Delta(serde_json::from_value(delta).unwrap())
    }

    #[test]
    fn an_event_that_crosses_is_delivered() {
        let Next::Update(Update::Event(event)) = next(event(4)) else {
            panic!("not delivered");
        };
        assert_eq!(event.seq, 4);
        assert!(matches!(next(delta()), Next::Update(Update::Delta(_))));
    }

    /// An engine that stops says so on the stream, and its chats go on once
    /// it is back. One purged, or taken out of the app's reach, is over.
    #[test]
    fn a_session_is_over_when_gone_or_out_of_reach() {
        for over in [EndReason::Purged, EndReason::Revoked, EndReason::AccessLost] {
            let ended = next(SessionUpdate::Ended(over));
            assert_eq!(ended, Next::Update(Update::Ended));
        }
        for still_there in [EndReason::EngineShutdown, EndReason::Unrecognized] {
            assert_eq!(next(SessionUpdate::Ended(still_there)), Next::Stop);
        }
    }

    /// Ending the stream here would follow again from the same `seq`, meet
    /// the same event and end again, for good.
    #[test]
    fn an_event_that_cannot_be_read_is_a_gap_and_the_stream_goes_on() {
        let sorted = sort(event(7), |_| None, |_| None);
        assert_eq!(sorted, Next::Update(Update::Gap { after: 6, next: 8 }));
        let mut thread = conversation_model::Thread::default();
        thread.apply(&Update::Gap { after: 6, next: 8 });
        assert_eq!(thread.last_seq(), 7, "followed again, it reads on after it");
    }

    #[test]
    fn a_delta_that_cannot_be_read_is_passed_over() {
        assert_eq!(sort(delta(), |_| None, |_| None), Next::Skip);
    }
}
