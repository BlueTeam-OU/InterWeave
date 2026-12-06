// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! One call to the daemon's administrative side, as the identity acts
//! make them: on a connection of its own, opened for that one call and
//! closed after it, polled with the caller's clock and not awaited, and
//! dropped -- the connection with it, its budget slot kept for the
//! budget's close wait (`admin_budget.rs`) -- once [`ADD_WAIT_MS`] has
//! passed. The call's answer is kept the moment it arrives, before the
//! close is awaited ([`Answering`]), so a close that errs or outlasts the
//! bound never changes it: at the bound an answer in hand is the call's
//! answer, and only a call the daemon did not answer is no answer
//! (`a_call_answered_before_its_bound_whose_close_never_answers_is_its_answer`). The endpoint list, the remove, the default's change and an
//! endpoint turned on or off hold `admin.endpoints` alone. The add and the settle (`identity_add.rs`),
//! Remove (`identity_remove.rs`), the endpoint list and default's
//! change (`endpoint_admin.rs`), and the settings acts
//! (`settings_acts.rs`), whose stages all wait out one bound from the
//! act's start, are built on it.

use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};

use futures::FutureExt as _;

use interweave_local_client_api::{
    AdminCapability, AdminPort, EndpointAdminView, EndpointRemoveChange,
};
use interweave_transport_api::{EndpointId, TransportError};

use crate::client::AssertingBinding;

/// How long the client waits for the answer to one administrative call
/// of an identity act -- an add, a settle's, a Remove's, the endpoint
/// list, the default's change -- and of a settings act, from its start
/// across all its stages, in the caller's milliseconds: the
/// design's add wait, a hypothesis to be measured (§6.2, "The outcome is
/// unknown").
pub const ADD_WAIT_MS: u64 = 30_000;

/// A call's future and the cell it keeps its answer in. A future that
/// closes a connection after its answer keeps the answer there first
/// ([`Keep::closing`]) and ends `None`; one that answers without a close
/// ends with its answer.
pub(crate) struct Answering<T> {
    future: Pin<Box<dyn Future<Output = Option<T>> + Send>>,
    kept: Arc<Mutex<Option<T>>>,
}

/// Where a call's future keeps its answer before it awaits its
/// connection's close.
pub(crate) struct Keep<T>(Arc<Mutex<Option<T>>>);

impl<T> Keep<T> {
    /// Keep `answer`, then close `port`, whatever the close answers:
    /// the call's answer is the daemon's to the call, and the close
    /// frees the connection's place, which the admin budget gives back
    /// when the close answers (`admin_budget.rs`). `None`: the answer is
    /// in the cell.
    pub(crate) async fn closing<P: AdminPort>(self, port: P, answer: T) -> Option<T> {
        self.then(answer, async move {
            let _ = port.close().await;
        })
        .await
    }

    /// Keep `answer`, then await `close`: [`Self::closing`] for a
    /// connection closed some other way (`IdentityTrustPort::close`).
    pub(crate) async fn then(self, answer: T, close: impl Future<Output = ()>) -> Option<T> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(answer);
        close.await;
        None
    }
}

impl<T: Send + 'static> Answering<T> {
    /// A future that closes nothing: its output is the answer.
    pub(crate) fn plain(answer: impl Future<Output = T> + Send + 'static) -> Self {
        Self {
            future: Box::pin(async move { Some(answer.await) }),
            kept: Arc::default(),
        }
    }

    /// The future `make` builds over the call's cell.
    pub(crate) fn closing<F>(make: impl FnOnce(Keep<T>) -> F) -> Self
    where
        F: Future<Output = Option<T>> + Send + 'static,
    {
        let kept = Arc::default();
        Self {
            future: Box::pin(make(Keep(Arc::clone(&kept)))),
            kept,
        }
    }
}

/// A call to the daemon on its way, and when it was sent by the
/// caller's clock.
pub(crate) struct Call<T> {
    answer: Answering<T>,
    since: u64,
}

/// What a polled call came to.
pub(crate) enum Answered<T> {
    Answer(T),
    /// No answer within [`ADD_WAIT_MS`]: the call was dropped.
    NoAnswer,
}

impl<T: Send + 'static> Call<T> {
    /// A call whose future closes nothing.
    pub(crate) fn start(answer: impl Future<Output = T> + Send + 'static, now: u64) -> Self {
        Self::answering(Answering::plain(answer), now)
    }

    pub(crate) const fn answering(answer: Answering<T>, now: u64) -> Self {
        Self { answer, since: now }
    }

    /// The answer once the future ends; at the bound, the answer kept if
    /// there is one -- its close still running, which dropping the call
    /// then drops, its slot kept for the budget's close wait -- and no
    /// answer otherwise ([`Answering::at_bound`]); `None` while it is
    /// still waited for.
    pub(crate) fn poll(&mut self, now: u64) -> Option<Answered<T>> {
        if let Some(answered) = self.answer.poll_now() {
            return Some(answered);
        }
        (now.saturating_sub(self.since) >= ADD_WAIT_MS).then(|| self.answer.at_bound())
    }
}

impl<T> Answering<T> {
    /// What the future came to if it has ended: its answer, the one it
    /// kept before its close, or -- a future that kept none -- no answer.
    /// `None` while it runs.
    pub(crate) fn poll_now(&mut self) -> Option<Answered<T>> {
        let answer = self.future.as_mut().now_or_never()?;
        Some(
            answer
                .or_else(|| self.take_kept())
                .map_or(Answered::NoAnswer, Answered::Answer),
        )
    }

    /// What it came to at its holder's bound, while it still runs: the
    /// answer it kept, its close still running, or no answer.
    pub(crate) fn at_bound(&self) -> Answered<T> {
        self.take_kept()
            .map_or(Answered::NoAnswer, Answered::Answer)
    }

    fn take_kept(&self) -> Option<T> {
        self.kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

/// `answer`, once `port` -- the connection it was asked on -- has been
/// closed, whatever the close answered, for a call awaited rather than
/// polled against a bound: as [`Keep::closing`] says of the close. A
/// port dropped instead of closed keeps its slot for the budget's close
/// wait.
pub(crate) async fn closed<P: AdminPort, T>(port: P, answer: T) -> T {
    let _ = port.close().await;
    answer
}

/// The connection holding `admin.endpoints` alone, or the error that
/// refused it.
async fn endpoints_port<A: AssertingBinding>(binding: &A) -> Result<A::Admin, TransportError> {
    binding
        .admin(BTreeSet::from([AdminCapability::Endpoints]))
        .await
}

pub(crate) type Listing = Result<Vec<EndpointAdminView>, TransportError>;

/// The endpoint list, read on a connection of its own.
pub(crate) fn list<A: AssertingBinding>(binding: &Arc<A>, now: u64) -> Call<Listing> {
    let binding = Arc::clone(binding);
    Call::answering(
        Answering::closing(|keep| async move {
            let port = match endpoints_port(&*binding).await {
                Ok(port) => port,
                Err(e) => return Some(Err(e)),
            };
            let answer = port.leases().await;
            keep.closing(port, answer).await
        }),
        now,
    )
}

pub(crate) type Removing = Result<EndpointRemoveChange, TransportError>;

/// The administrative remove of `endpoint`, on a connection of its own.
pub(crate) fn remove<A: AssertingBinding>(
    binding: &Arc<A>,
    endpoint: EndpointId,
    now: u64,
) -> Call<Removing> {
    let binding = Arc::clone(binding);
    Call::answering(
        Answering::closing(|keep| async move {
            let port = match endpoints_port(&*binding).await {
                Ok(port) => port,
                Err(e) => return Some(Err(e)),
            };
            let answer = port.remove_endpoint(endpoint).await;
            keep.closing(port, answer).await
        }),
        now,
    )
}

/// Why a default's change ended without an answer the daemon gave.
pub(crate) enum SetFailure {
    /// The connection did not open, so the change was not sent.
    NotSent,
    /// The change was sent and answered this error.
    Error(TransportError),
}

pub(crate) type Setting = Result<(), SetFailure>;

/// The default's change to `endpoint`, on a connection of its own.
pub(crate) fn set_default<A: AssertingBinding>(
    binding: &Arc<A>,
    endpoint: EndpointId,
    now: u64,
) -> Call<Setting> {
    let binding = Arc::clone(binding);
    Call::answering(
        Answering::closing(|keep| async move {
            let Ok(port) = endpoints_port(&*binding).await else {
                return Some(Err(SetFailure::NotSent));
            };
            let answer = port
                .set_default_endpoint(Some(endpoint))
                .await
                .map_err(SetFailure::Error);
            keep.closing(port, answer).await
        }),
        now,
    )
}

/// `endpoint` turned on or off (`admin.endpoints.set_enabled`), on a
/// connection of its own. The revoked lease's epoch it answers is not
/// kept: the identity's own session is told of the revocation on its
/// event stream.
pub(crate) fn set_enabled<A: AssertingBinding>(
    binding: &Arc<A>,
    endpoint: EndpointId,
    enabled: bool,
    now: u64,
) -> Call<Setting> {
    let binding = Arc::clone(binding);
    Call::answering(
        Answering::closing(|keep| async move {
            let Ok(port) = endpoints_port(&*binding).await else {
                return Some(Err(SetFailure::NotSent));
            };
            let answer = port
                .set_endpoint_enabled(endpoint, enabled)
                .await
                .map(|_| ())
                .map_err(SetFailure::Error);
            keep.closing(port, answer).await
        }),
        now,
    )
}
