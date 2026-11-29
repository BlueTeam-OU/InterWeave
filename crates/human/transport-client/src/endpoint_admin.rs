// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The endpoint list and the default's change, as the identities' pages
//! ask them (`design/2026-10-21-contact-cards.md` §5.2, Make default;
//! `design/2026-11-04-identities.md` §7; `LOCAL-IPC.md`,
//! `admin.endpoints.list` and `admin.endpoints.set_default`).
//!
//! Each is one call on an administrative connection of its own, holding
//! `admin.endpoints` alone and closed when its answer is read, polled
//! with the caller's clock and not awaited, as the add's calls are
//! (`identity_add.rs`): a call the daemon has not answered within
//! [`ADD_WAIT_MS`](crate::ADD_WAIT_MS) is dropped, which closes its connection
//! (`a_list_unanswered_for_the_wait_is_a_list_that_failed`,
//! `a_default_change_unanswered_for_the_wait_is_dropped`). So neither
//! holds any identity's turn while the daemon is slow.

use std::sync::Arc;

use interweave_local_client_api::EndpointAdminView;
use interweave_transport_api::{EndpointId, TransportError};

use crate::admin_call::{self, Answered, Call, Listing, SetFailure, Setting};
use crate::client::AssertingBinding;

/// The endpoint list did not answer: the call erred, its connection did
/// not open, or no answer came within [`ADD_WAIT_MS`](crate::ADD_WAIT_MS). It says nothing
/// of the endpoints, and is never read as a list with none
/// (`a_list_that_errs_is_failed_and_never_empty`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListFailed;

/// One read of the endpoint list (`admin.endpoints.list`).
pub struct EndpointsRead {
    /// `None` once the read has ended, which dropped the call and so
    /// closed its connection.
    call: Option<Call<Listing>>,
}

impl EndpointsRead {
    /// Read the list on a connection `binding` opens. Nothing is sent
    /// until [`Self::poll`].
    #[must_use]
    pub fn new<A: AssertingBinding>(binding: &Arc<A>, now: u64) -> Self {
        Self {
            call: Some(admin_call::list(binding, now)),
        }
    }

    /// The list's rows, or [`ListFailed`], once the read ends; `None`
    /// while it is waited for, and at every poll after it ended.
    pub fn poll(&mut self, now: u64) -> Option<Result<Vec<EndpointAdminView>, ListFailed>> {
        let answer = self.call.as_mut()?.poll(now)?;
        // Dropped first: the connection closes as the read ends.
        self.call = None;
        Some(match answer {
            Answered::Answer(Ok(views)) => Ok(views),
            Answered::Answer(Err(_)) | Answered::NoAnswer => Err(ListFailed),
        })
    }

    /// Whether the read is still waited for.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.call.is_some()
    }
}

/// How a default's change ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultEnd {
    /// The endpoint is the default: the change answered so, or its
    /// answer was lost and the list read back names it the default.
    Set,
    /// Nothing changed: refused `EndpointUnknown` or `EndpointDisabled`,
    /// or its connection did not open, so it was not sent; or its answer
    /// was lost and the list read back does not name the endpoint the
    /// default.
    Refused,
    /// Not known: the answer was lost -- another error, or none within
    /// [`ADD_WAIT_MS`](crate::ADD_WAIT_MS) -- and the list read back did
    /// not answer either, so the default may or may not have moved. Never
    /// read as [`Self::Refused`], whose "nothing changed" may then be false
    /// (`a_default_change_whose_answer_is_lost_is_read_back`).
    Unknown,
}

/// Where a default's change is.
enum Changing {
    /// The change, sent.
    Setting(Call<Setting>),
    /// The list, read back after a lost answer.
    ReadingBack(Call<Listing>),
}

/// One change of the profile's default to an endpoint
/// (`admin.endpoints.set_default`): Make default, or its Undo.
///
/// An answer that says neither "set" nor "refused" leaves the client not
/// knowing whether the default moved, so the endpoint list is read back,
/// on a connection of its own and to the same wait, and says it: the
/// endpoint named the default is [`DefaultEnd::Set`], a list that answers
/// otherwise [`DefaultEnd::Refused`], and a list that does not answer
/// [`DefaultEnd::Unknown`]
/// (`a_default_change_whose_answer_is_lost_is_read_back`; cards §5.2,
/// "While a change runs", ux-designer's ruling of Q-B2).
pub struct DefaultChange<A> {
    binding: Arc<A>,
    endpoint: EndpointId,
    /// `None` once the change has ended.
    state: Option<Changing>,
}

impl<A: AssertingBinding> DefaultChange<A> {
    /// Make `endpoint` the default, on a connection `binding` opens.
    /// Nothing is sent until [`Self::poll`].
    #[must_use]
    pub fn new(binding: Arc<A>, endpoint: EndpointId, now: u64) -> Self {
        let call = admin_call::set_default(&binding, endpoint.clone(), now);
        Self {
            binding,
            endpoint,
            state: Some(Changing::Setting(call)),
        }
    }

    /// The endpoint the change makes the default.
    #[must_use]
    pub const fn endpoint(&self) -> &EndpointId {
        &self.endpoint
    }

    /// Whether the change is still waited for.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.state.is_some()
    }

    /// How the change ended, once it has; `None` while it is waited for,
    /// and at every poll after it ended.
    pub fn poll(&mut self, now: u64) -> Option<DefaultEnd> {
        loop {
            match self.state.take()? {
                Changing::Setting(mut call) => {
                    let Some(answer) = call.poll(now) else {
                        self.state = Some(Changing::Setting(call));
                        return None;
                    };
                    // Dropped before the read back opens its own: the
                    // change's connection is closed whatever came of it.
                    drop(call);
                    match answer {
                        Answered::Answer(Ok(())) => return Some(DefaultEnd::Set),
                        Answered::Answer(Err(
                            SetFailure::NotSent
                            | SetFailure::Error(
                                TransportError::EndpointUnknown | TransportError::EndpointDisabled,
                            ),
                        )) => return Some(DefaultEnd::Refused),
                        Answered::Answer(Err(SetFailure::Error(_))) | Answered::NoAnswer => {
                            self.state =
                                Some(Changing::ReadingBack(admin_call::list(&self.binding, now)));
                        }
                    }
                }
                Changing::ReadingBack(mut call) => {
                    let Some(answer) = call.poll(now) else {
                        self.state = Some(Changing::ReadingBack(call));
                        return None;
                    };
                    drop(call);
                    return Some(match answer {
                        Answered::Answer(Ok(views))
                            if views
                                .iter()
                                .any(|v| v.endpoint == self.endpoint && v.default) =>
                        {
                            DefaultEnd::Set
                        }
                        Answered::Answer(Ok(_)) => DefaultEnd::Refused,
                        Answered::Answer(Err(_)) | Answered::NoAnswer => DefaultEnd::Unknown,
                    });
                }
            }
        }
    }
}
