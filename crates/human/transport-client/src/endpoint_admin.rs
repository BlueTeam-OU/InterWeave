// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The endpoint list, the default's change and an endpoint turned on or
//! off, as the identities' pages ask them (`design/2026-10-21-contact-cards.md`
//! §5.2, Make default and Turn off this identity; `design/2026-11-04-identities.md`
//! §7; `LOCAL-IPC.md`, `admin.endpoints.list`, `set_default` and `set_enabled`).
//!
//! Each is one call on an administrative connection of its own, holding
//! `admin.endpoints` alone and closed after its answer, which is kept
//! the moment it arrives (`admin_call::Answering`), polled
//! with the caller's clock and not awaited, as the add's calls are
//! (`identity_add.rs`): a call the daemon has not answered within
//! [`ADD_WAIT_MS`](crate::ADD_WAIT_MS) is dropped with its connection
//! (`a_list_unanswered_for_the_wait_is_a_list_that_failed`,
//! `a_default_change_unanswered_for_the_wait_is_dropped`). So none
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
    /// `None` once the read has ended: an answered call closed its
    /// connection or was dropped mid-close at the bound, and an
    /// unanswered one was dropped with it.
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
        // Dropped first: an answered read closed its connection already, or at the bound its close still running is dropped
        // with it; an unanswered one is dropped with its connection.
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

/// How a default's change, or an endpoint turned on or off, ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultEnd {
    /// It is made: the endpoint is the default, or is on or off as asked.
    /// The change answered so, or its answer was lost and the list read
    /// back says so.
    Set,
    /// Nothing changed: refused by name -- `EndpointUnknown` or
    /// `EndpointDisabled` for a default, `EndpointUnknown` or
    /// `InvalidArgument` (a result the composed profile would refuse,
    /// nothing written) for a Turn off or Turn on -- or its connection did
    /// not open, so it was not sent; or its answer was lost and the list
    /// read back does not show it made.
    Refused,
    /// Not known: the answer was lost -- another error, or none within
    /// [`ADD_WAIT_MS`](crate::ADD_WAIT_MS) -- and the list read back did
    /// not answer either, so the change may or may not have been made.
    /// Never read as [`Self::Refused`], whose "nothing changed" may then
    /// be false (`a_default_change_whose_answer_is_lost_is_read_back`,
    /// `an_enabled_change_whose_answer_is_lost_is_read_back`).
    Unknown,
}

/// Where a change is.
enum Changing {
    /// The change, sent.
    Setting(Call<Setting>),
    /// The list, read back after a lost answer.
    ReadingBack(Call<Listing>),
    /// TEST/DEBUG BUILDS ONLY: refused by the test hook before anything
    /// was sent ([`crate::change_refusal`]).
    #[cfg(feature = "test-hooks")]
    HookRefused,
}

/// What a change asks of the endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wanted {
    /// Made the profile's default.
    Default,
    /// Turned on (`true`) or off.
    Enabled(bool),
}

impl Wanted {
    /// Whether an error the change was answered refuses it by name, with
    /// nothing changed.
    const fn refused_by(self, error: TransportError) -> bool {
        match self {
            Self::Default => matches!(
                error,
                TransportError::EndpointUnknown | TransportError::EndpointDisabled
            ),
            Self::Enabled(_) => matches!(
                error,
                TransportError::EndpointUnknown | TransportError::InvalidArgument
            ),
        }
    }

    /// Whether `view` shows it made.
    const fn made(self, view: &EndpointAdminView) -> bool {
        match self {
            Self::Default => view.default,
            Self::Enabled(on) => view.enabled == on,
        }
    }
}

/// One change of an endpoint on a connection of its own, read back on a
/// lost answer.
struct Change<A> {
    binding: Arc<A>,
    endpoint: EndpointId,
    wanted: Wanted,
    /// `None` once the change has ended.
    state: Option<Changing>,
}

impl<A: AssertingBinding> Change<A> {
    fn new(binding: Arc<A>, endpoint: EndpointId, wanted: Wanted, now: u64) -> Self {
        #[cfg(feature = "test-hooks")]
        if let Some(line) = crate::change_refusal::refusal(
            crate::change_refusal::env_file().as_deref(),
            match wanted {
                Wanted::Default => "make default",
                Wanted::Enabled(true) => "turn on",
                Wanted::Enabled(false) => "turn off",
            },
            &endpoint,
        ) {
            eprintln!("{line}");
            return Self {
                binding,
                endpoint,
                wanted,
                state: Some(Changing::HookRefused),
            };
        }
        let call = match wanted {
            Wanted::Default => admin_call::set_default(&binding, endpoint.clone(), now),
            Wanted::Enabled(on) => admin_call::set_enabled(&binding, endpoint.clone(), on, now),
        };
        Self {
            binding,
            endpoint,
            wanted,
            state: Some(Changing::Setting(call)),
        }
    }

    fn poll(&mut self, now: u64) -> Option<DefaultEnd> {
        loop {
            match self.state.take()? {
                #[cfg(feature = "test-hooks")]
                Changing::HookRefused => return Some(DefaultEnd::Refused),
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
                        Answered::Answer(Err(SetFailure::NotSent)) => {
                            return Some(DefaultEnd::Refused);
                        }
                        Answered::Answer(Err(SetFailure::Error(e)))
                            if self.wanted.refused_by(e) =>
                        {
                            return Some(DefaultEnd::Refused);
                        }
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
                                .any(|v| v.endpoint == self.endpoint && self.wanted.made(v)) =>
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
pub struct DefaultChange<A>(Change<A>);

impl<A: AssertingBinding> DefaultChange<A> {
    /// Make `endpoint` the default, on a connection `binding` opens.
    /// Nothing is sent until [`Self::poll`].
    #[must_use]
    pub fn new(binding: Arc<A>, endpoint: EndpointId, now: u64) -> Self {
        Self(Change::new(binding, endpoint, Wanted::Default, now))
    }

    /// The endpoint the change makes the default.
    #[must_use]
    pub const fn endpoint(&self) -> &EndpointId {
        &self.0.endpoint
    }

    /// Whether the change is still waited for.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.0.state.is_some()
    }

    /// How the change ended, once it has; `None` while it is waited for,
    /// and at every poll after it ended.
    pub fn poll(&mut self, now: u64) -> Option<DefaultEnd> {
        self.0.poll(now)
    }
}

/// One endpoint turned on or off (`admin.endpoints.set_enabled`): an
/// identity's Turn off, Turn on, or the Undo of a Turn off (cards §5.2).
///
/// Read back as [`DefaultChange`] is on an answer that says neither
/// "made" nor "refused": the endpoint listed on or off as asked is
/// [`DefaultEnd::Set`], a list that answers otherwise
/// [`DefaultEnd::Refused`], and a list that does not answer
/// [`DefaultEnd::Unknown`]
/// (`an_enabled_change_whose_answer_is_lost_is_read_back`). It decides
/// nothing of whether the change may be asked -- that no Turn off leaves
/// no identity on, or the default off, is the caller's to hold.
pub struct EnabledChange<A>(Change<A>);

impl<A: AssertingBinding> EnabledChange<A> {
    /// Turn `endpoint` on (`on` true) or off, on a connection `binding`
    /// opens. Nothing is sent until [`Self::poll`].
    #[must_use]
    pub fn new(binding: Arc<A>, endpoint: EndpointId, on: bool, now: u64) -> Self {
        Self(Change::new(binding, endpoint, Wanted::Enabled(on), now))
    }

    /// The endpoint the change turns on or off.
    #[must_use]
    pub const fn endpoint(&self) -> &EndpointId {
        &self.0.endpoint
    }

    /// Whether it turns the endpoint on.
    #[must_use]
    pub const fn on(&self) -> bool {
        matches!(self.0.wanted, Wanted::Enabled(true))
    }

    /// Whether the change is still waited for.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.0.state.is_some()
    }

    /// How the change ended, once it has; `None` while it is waited for,
    /// and at every poll after it ended.
    pub fn poll(&mut self, now: u64) -> Option<DefaultEnd> {
        self.0.poll(now)
    }
}
