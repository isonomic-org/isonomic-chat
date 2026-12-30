// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Test hooks for a host that refuses a write, or answers one late.

use super::{Inner, ScriptedHost};
use crate::{HostError, HostFuture};
use futures::FutureExt as _;

impl ScriptedHost {
    /// Fail the next catalog read without changing the models on offer.
    pub fn refuse_next_models(&self, error: HostError) {
        self.inner.borrow_mut().refuse_models = Some(error);
    }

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
    /// The next rename or archive is written at once, but its answer arrives only at
    /// [`Self::release_write`], as a stopped engine's would.
    pub fn hold_next_write(&self) {
        self.inner.borrow_mut().hold_write = true;
    }

    /// Deliver the held write's answer.
    pub fn release_write(&self) {
        if let Some(gate) = self.inner.borrow_mut().held_write.take() {
            let _ = gate.send(());
        }
    }

    /// Run a write, answered late if one is held.
    pub(super) fn held_write<T: 'static>(
        &self,
        f: impl FnOnce(&mut Inner) -> Result<T, HostError>,
    ) -> HostFuture<T> {
        let mut inner = self.inner.borrow_mut();
        let answer = f(&mut inner);
        if !std::mem::take(&mut inner.hold_write) {
            return futures::future::ready(answer).boxed_local();
        }
        let (gate, late) = held(answer);
        inner.held_write = Some(gate);
        late
    }
}

/// `answer`, delivered only once its gate is opened, as a slow host's is.
pub(super) fn held<T: 'static>(
    answer: Result<T, HostError>,
) -> (futures::channel::oneshot::Sender<()>, HostFuture<T>) {
    let (gate, released) = futures::channel::oneshot::channel();
    let late = async move {
        let _ = released.await;
        answer
    };
    (gate, late.boxed_local())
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
