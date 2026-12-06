// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! One call to the daemon's administrative side, as the identity acts
//! make them: on a connection of its own, opened for that one call and
//! closed after it ([`closed`]), polled with the caller's clock and not
//! awaited, and dropped -- the connection with it, its budget slot kept
//! for the budget's close wait (`admin_budget.rs`) -- once
//! [`ADD_WAIT_MS`] has passed with no answer. The endpoint list, the remove, the default's change and an
//! endpoint turned on or off hold `admin.endpoints` alone. The add and the settle (`identity_add.rs`),
//! Remove (`identity_remove.rs`), the endpoint list and default's
//! change (`endpoint_admin.rs`), and the settings acts
//! (`settings_acts.rs`), whose stages all wait out one bound from the
//! act's start, are built on it.

use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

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

/// A call to the daemon on its way, and when it was sent by the
/// caller's clock.
pub(crate) struct Call<T> {
    answer: Pin<Box<dyn Future<Output = T> + Send>>,
    since: u64,
}

/// What a polled call came to.
pub(crate) enum Answered<T> {
    Answer(T),
    /// No answer within [`ADD_WAIT_MS`]: the call was dropped.
    NoAnswer,
}

impl<T> Call<T> {
    pub(crate) fn start(answer: impl Future<Output = T> + Send + 'static, now: u64) -> Self {
        Self {
            answer: Box::pin(answer),
            since: now,
        }
    }

    /// The answer if there is one, no answer once the wait is out, and
    /// `None` while it is still waited for.
    pub(crate) fn poll(&mut self, now: u64) -> Option<Answered<T>> {
        if let Some(answer) = self.answer.as_mut().now_or_never() {
            return Some(Answered::Answer(answer));
        }
        (now.saturating_sub(self.since) >= ADD_WAIT_MS).then_some(Answered::NoAnswer)
    }
}

/// `answer`, once `port` -- the connection it was asked on -- has been
/// closed, whatever the close answered: the call's answer is the
/// daemon's to the call, and the close frees the connection's
/// place, which the admin budget gives back when the close answers
/// (`admin_budget.rs`). A port dropped instead of closed keeps its slot
/// for the budget's close wait.
pub(crate) async fn closed<P: AdminPort, T>(port: P, answer: T) -> T {
    let _ = port.close().await;
    answer
}

pub(crate) type Listing = Result<Vec<EndpointAdminView>, TransportError>;

/// The endpoint list, read on a connection of its own.
pub(crate) fn list<A: AssertingBinding>(binding: &Arc<A>, now: u64) -> Call<Listing> {
    let binding = Arc::clone(binding);
    Call::start(
        async move {
            let port = binding
                .admin(BTreeSet::from([AdminCapability::Endpoints]))
                .await?;
            let answer = port.leases().await;
            closed(port, answer).await
        },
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
    Call::start(
        async move {
            let port = binding
                .admin(BTreeSet::from([AdminCapability::Endpoints]))
                .await?;
            let answer = port.remove_endpoint(endpoint).await;
            closed(port, answer).await
        },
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
    Call::start(
        async move {
            let port = binding
                .admin(BTreeSet::from([AdminCapability::Endpoints]))
                .await
                .map_err(|_| SetFailure::NotSent)?;
            let answer = port
                .set_default_endpoint(Some(endpoint))
                .await
                .map_err(SetFailure::Error);
            closed(port, answer).await
        },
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
    Call::start(
        async move {
            let port = binding
                .admin(BTreeSet::from([AdminCapability::Endpoints]))
                .await
                .map_err(|_| SetFailure::NotSent)?;
            let answer = port
                .set_endpoint_enabled(endpoint, enabled)
                .await
                .map(|_| ())
                .map_err(SetFailure::Error);
            closed(port, answer).await
        },
        now,
    )
}
