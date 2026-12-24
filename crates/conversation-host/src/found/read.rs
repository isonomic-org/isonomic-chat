// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The words of a session's turns, read from its log.

use super::{TURN_LIMIT, TurnText};
use crate::read::fold;
use crate::{ConversationHost, HostError};
use conversation_model::schema::{Seq, SessionId};
use conversation_model::{Thread, Turn};

/// What was read of a session.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Read {
    /// Its own turns that have ended, oldest first.
    pub turns: Vec<TurnText>,
    /// Where to read on after: the last turn again, since a reply can be
    /// continued.
    pub next: Seq,
}

/// The turns of a session's own log after `from`, as far as it goes now.
/// Those it shares with the session it was forked from are in that one.
pub async fn read_turns(
    host: &dyn ConversationHost,
    session: &SessionId,
    from: Seq,
) -> Result<Read, HostError> {
    let head = host.head(session).await?;
    let thread = Thread::with_turns(session.clone(), Vec::new()).starting_after(from);
    let thread = fold(host, session, thread, head.seq).await?;
    let turns = thread.turns().iter().filter(|turn| turn.start_seq > 0);
    let last = turns.clone().next_back();
    Ok(Read {
        next: last.map_or(from, |turn| turn.start_seq - 1),
        turns: turns.filter_map(text_of).collect(),
    })
}

/// What was said in a turn: what the person sent, the names of its files,
/// and the reply.
pub fn said(turn: &Turn) -> String {
    let mut said = turn.prompt.clone();
    let names = turn.files.iter().map(|file| file.name.clone());
    for part in names.chain([turn.reply()]).filter(|part| !part.is_empty()) {
        said.push('\n');
        said.push_str(&part);
    }
    said
}

/// A turn's words, once it has ended.
fn text_of(turn: &Turn) -> Option<TurnText> {
    if turn.state.is_open() {
        return None;
    }
    // A database keeps no such character.
    let mut body = said(turn).replace('\0', "");
    body.truncate(body.floor_char_boundary(TURN_LIMIT));
    Some(TurnText {
        turn: turn.ids.first()?.0.clone(),
        seq: turn.start_seq,
        at: turn.started_at.unwrap_or_default(),
        body,
    })
}
