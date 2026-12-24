// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A session's log, and a whole conversation, read once and not followed.

use crate::{ConversationHost, HostError, SessionEntry, every_session};
use conversation_model::schema::{Seq, SessionId};
use conversation_model::{Branch, Thread, Turn, plan};
use futures::StreamExt as _;
use std::task::Poll;

/// How many updates are folded before others get a turn.
const AT_ONCE: usize = 64;

/// The turns a conversation shows now, from the first: those of the version
/// that ends in `shown`, or without it of the one last worked on.
pub async fn read_conversation(
    host: &dyn ConversationHost,
    root: &SessionId,
    shown: Option<&SessionId>,
) -> Result<Vec<Turn>, HostError> {
    let sessions = every_session(host).await?;
    let path = match shown {
        Some(shown) => path_to(shown, &sessions),
        None => plan(root, &branches(&sessions)).sessions,
    };
    let mut turns = Vec::new();
    for (session, leave) in path {
        let through = match leave {
            Some(leave) => leave,
            None => host.head(&session).await?.seq,
        };
        let thread = Thread::with_turns(session.clone(), turns);
        let thread = fold(host, &session, thread, through).await?;
        turns = match leave {
            Some(leave) => thread.turns_through(leave),
            None => thread.turns().to_vec(),
        };
    }
    Ok(turns)
}

/// The sessions from the first to `last`, each with where it is left.
fn path_to(last: &SessionId, sessions: &[SessionEntry]) -> Vec<(SessionId, Option<Seq>)> {
    let mut path = vec![(last.clone(), None)];
    // One step a session at most, whatever the list says.
    for _ in 0..sessions.len() {
        let at = path.last().map(|(id, _)| id);
        let entry = sessions.iter().find(|entry| Some(&entry.id) == at);
        let Some((parent, seq)) = entry.and_then(|entry| entry.forked_from.clone()) else {
            break;
        };
        path.push((parent, Some(seq)));
    }
    path.reverse();
    path
}

/// The sessions as the versions of conversations.
pub(crate) fn branches(sessions: &[SessionEntry]) -> Vec<Branch> {
    let branches = sessions.iter().map(|entry| Branch {
        id: entry.id.clone(),
        forked_from: entry.forked_from.clone(),
        created_at: entry.created_at,
        updated_at: entry.updated_at,
    });
    branches.collect()
}

/// Read a session's log into `thread`, from where that is, through `seq`.
pub(crate) async fn fold(
    host: &dyn ConversationHost,
    session: &SessionId,
    mut thread: Thread,
    through: Seq,
) -> Result<Thread, HostError> {
    if thread.last_seq() >= through {
        return Ok(thread);
    }
    let mut updates = host.subscribe(session, thread.last_seq()).await?;
    let mut folded = 0;
    while thread.last_seq() < through {
        let Some(update) = updates.next().await else {
            return Err(HostError::new("disconnected", "The log ended early."));
        };
        thread.apply(&update);
        folded += 1;
        if folded % AT_ONCE == 0 {
            give_way().await;
        }
    }
    Ok(thread)
}

/// Let whatever else waits run first.
async fn give_way() {
    let mut waited = false;
    futures::future::poll_fn(|cx| {
        if std::mem::replace(&mut waited, true) {
            return Poll::Ready(());
        }
        cx.waker().wake_by_ref();
        Poll::Pending
    })
    .await
}
