// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A test hook for a host that refuses a write.

use super::{Inner, ScriptedHost};
use crate::HostError;

impl ScriptedHost {
    /// The next rename, archive or fork fails with `error`, as a host that
    /// cannot write would; the one after goes through.
    pub fn refuse_next_write(&self, error: HostError) {
        self.inner.borrow_mut().refuse_write = Some(error);
    }

    /// The next message fails with `error`, as a host that will not carry
    /// it would; the one after goes through.
    pub fn refuse_next_send(&self, error: HostError) {
        self.inner.borrow_mut().refuse_send = Some(error);
    }

    /// The next answer to a question, an ask tool's call or an approval
    /// fails with `error`, as one the window gives no token for; the one
    /// after goes through.
    pub fn refuse_next_answer(&self, error: HostError) {
        self.inner.borrow_mut().refuse_answer = Some(error);
    }
}

impl ScriptedHost {
    /// Refuse to be followed, once for each of `errors`, in order.
    pub fn refuse_following(&self, errors: impl IntoIterator<Item = HostError>) {
        let mut errors: Vec<_> = errors.into_iter().collect();
        errors.reverse();
        self.inner.borrow_mut().refuse_follow = errors;
    }
}

impl Inner {
    /// Whether a write may go ahead: the refusal, once, if one is set.
    pub(super) fn write(&mut self) -> Result<(), HostError> {
        match self.refuse_write.take() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}
