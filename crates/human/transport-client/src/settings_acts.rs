// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The settings pages' six acts on the daemon -- the identity's trust
//! read and its change, the address list read, this device's own
//! addresses, an add of one address or several, and a remove -- as owned
//! values held across the caller's turns, polled with the caller's clock
//! and never awaited, as the identity acts' calls are (`admin_call.rs`).
//!
//! Each opens an administrative connection of its own, holding the one
//! capability it needs, as the awaited forms do
//! ([`TransportClient::identity_trust`](crate::TransportClient::identity_trust)
//! and its siblings), and has ONE bound, [`ADD_WAIT_MS`](crate::ADD_WAIT_MS)
//! from its start, across all its stages: a daemon stopped with its
//! socket open, which takes a call and never answers, ends the act at the
//! first poll at or past it, and dropping the act -- at the bound, or by
//! its holder -- drops its connection, whose budget slot is then kept for
//! the budget's close wait (`admin_budget.rs`); an act that ends with an
//! answer closes its connection in the stage that answers, before the
//! answer is read (`tests/silent_settings.rs`:
//! `a_trust_read_never_answered_holds_no_poll_and_is_unavailable_at_its_bound`,
//! `an_act_dropped_while_waited_for_drops_its_connection`). In the trust
//! read and the changes, a stage that answers at or past the bound starts
//! no stage after it (`an_opening_answered_at_the_bound_sends_nothing`);
//! the address list and the own addresses are one call each, read as soon
//! as their connection opens, so a connection that opens at or past the
//! bound is still read on and an answer in that poll is the act's: a read
//! changes nothing.
//!
//! A change runs in stages -- the connection's opening (with the first
//! identity's seed, for trust), the change, the list read back -- each a
//! future of its own that the stage before it hands over with the port
//! moved into it, so the stage an act stopped in is known, never guessed,
//! and its answer at the bound says what that stage leaves known:
//! - not open: not made, nothing was sent;
//! - the change sent and not answered: unconfirmed, since it may have
//!   reached the daemon;
//! - the change answered and the list not read back: the change's own
//!   answer, its list unread.
//!
//! Nothing is sent until the first poll.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use interweave_human_client_api::{
    AddressAnswer, AddressChangeFailure, AddressList, AddressOutcome, AddressProblem, PeerAddress,
    ShowAddresses, TrustProblem, TrustSetFailure,
};
use interweave_local_client_api::{AdminCapability, AdminPort, TrustChange, TrustedPeer};
use interweave_transport_api::{EndpointId, TransportError, TransportIdentity};

use std::collections::BTreeSet;

use crate::admin_call::{ADD_WAIT_MS, Answered, Answering, Call};
use crate::client::{
    AssertingBinding, added_with_peer, address_list, change_failure, line_outcome, lines_outcome,
    own_address_list, trust_set_answer,
};
use crate::problem::{classify_address, classify_trust};
use crate::trust::{FirstSeed, IdentityTrustPort};

type Boxed<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// An identity's trust set as read: the rows both its members hold.
type Rows = Result<Vec<TrustedPeer>, TransportError>;

/// A trust set's change, answered, and the read-back on the same
/// connection, not yet asked. A change that was not made closed the
/// connection in its stage, and its read-back is never asked
/// ([`not_read_back`]); one made at the bound is dropped unpolled, the
/// connection with it.
type TrustSetAnswered = (Result<TrustChange, TransportError>, Answering<Rows>);

/// The list read back after an address change.
type Listed = Result<AddressList, AddressProblem>;

/// An address change, answered, and the read-back on the same
/// connection, not yet asked, as [`TrustSetAnswered`] is.
type AddressChanged = (Result<AddressOutcome, TransportError>, Answering<Listed>);

/// The read-back of a change that failed, which closed its connection:
/// never asked, since the act ends with the change's failure
/// ([`SettingTrust::poll`], [`ChangingAddresses::poll`];
/// `a_change_not_made_asks_no_read_back`), and `Internal` were it asked.
fn not_read_back<T: Send + 'static, E: Send + 'static>(internal: E) -> Answering<Result<T, E>> {
    Answering::plain(std::future::ready(Err(internal)))
}

/// What an address change asks.
pub(crate) enum AddressAsk {
    /// One address added as typed: the outcome names its peer.
    AddOne(String),
    /// Several lines as one add, all or none (`admin.peers.add_addresses`).
    AddLines(Vec<String>),
    /// One address removed.
    Remove(String),
}

/// What starts the acts: made by the client's constructor, where the
/// administrative binding is known to be shareable, so the client's
/// methods that start them ask no more of their binding than the rest.
/// A stage that closes the connection keeps its answer before the close
/// (`admin_call::Answering`), so a slow close never turns an answer the
/// act has into none at its bound
/// (`a_call_answered_before_its_bound_whose_close_never_answers_is_its_answer`).
pub(crate) trait StartActs: Send + Sync {
    /// The identity's trust set read's first stage: the connection and the
    /// seed if given, handing over the read.
    fn open_trust_read(
        &self,
        endpoint: EndpointId,
        seed: Option<FirstSeed>,
    ) -> Boxed<Result<Answering<Rows>, TransportError>>;
    /// A trust change's first stage: the connection and the seed, handing
    /// over the change.
    fn open_trust_set(
        &self,
        endpoint: EndpointId,
        seed: Option<FirstSeed>,
        peer: TransportIdentity,
        allowed: bool,
    ) -> Boxed<Result<Answering<TrustSetAnswered>, TransportError>>;
    /// The address list.
    fn read_addresses(&self) -> Answering<Listed>;
    /// This device's own addresses.
    fn read_own_addresses(&self) -> Answering<Result<ShowAddresses, AddressProblem>>;
    /// An address change's first stage: the connection, handing over the
    /// change.
    fn open_address_change(
        &self,
        ask: AddressAsk,
    ) -> Boxed<Result<Answering<AddressChanged>, TransportError>>;
}

/// The acts over one shared administrative binding.
pub(crate) struct Over<A>(pub(crate) Arc<A>);

/// The identity's trust set read on `port`, then the port closed, the
/// rows kept first.
fn trust_read<P: AdminPort + Send + 'static>(port: IdentityTrustPort<P>) -> Answering<Rows> {
    Answering::closing(|keep| async move {
        let (port, rows) = port.read().await;
        keep.then(rows, port.close()).await
    })
}

/// The address list read on `port`, then the port closed, the list kept
/// first.
fn address_read<P: AdminPort + Send + 'static>(port: P) -> Answering<Listed> {
    Answering::closing(|keep| async move {
        let answer = port.bootstrap_addresses().await;
        keep.closing(port, address_list(answer)).await
    })
}

impl<A: AssertingBinding> StartActs for Over<A> {
    fn open_trust_read(
        &self,
        endpoint: EndpointId,
        seed: Option<FirstSeed>,
    ) -> Boxed<Result<Answering<Rows>, TransportError>> {
        let binding = Arc::clone(&self.0);
        Box::pin(async move {
            let port = IdentityTrustPort::open(&*binding, endpoint, seed.as_ref()).await?;
            Ok(trust_read(port))
        })
    }

    fn open_trust_set(
        &self,
        endpoint: EndpointId,
        seed: Option<FirstSeed>,
        peer: TransportIdentity,
        allowed: bool,
    ) -> Boxed<Result<Answering<TrustSetAnswered>, TransportError>> {
        let binding = Arc::clone(&self.0);
        Box::pin(async move {
            let port = IdentityTrustPort::open(&*binding, endpoint, seed.as_ref()).await?;
            Ok(Answering::closing(|keep| async move {
                let (port, change) = port.set(peer, allowed).await;
                if trust_set_answer(change).is_err() {
                    let failed = (change, not_read_back(TransportError::Internal));
                    return keep.then(failed, port.close()).await;
                }
                Some((change, trust_read(port)))
            }))
        })
    }

    fn read_addresses(&self) -> Answering<Listed> {
        let binding = Arc::clone(&self.0);
        Answering::closing(|keep| async move {
            let port = match binding
                .admin(BTreeSet::from([AdminCapability::Peers]))
                .await
            {
                Ok(port) => port,
                Err(e) => return Some(Err(classify_address(e))),
            };
            let answer = port.bootstrap_addresses().await;
            keep.closing(port, address_list(answer)).await
        })
    }

    fn read_own_addresses(&self) -> Answering<Result<ShowAddresses, AddressProblem>> {
        let binding = Arc::clone(&self.0);
        Answering::closing(|keep| async move {
            let port = match binding
                .admin(BTreeSet::from([AdminCapability::Peers]))
                .await
            {
                Ok(port) => port,
                Err(e) => return Some(Err(classify_address(e))),
            };
            let answer = port.own_addresses().await;
            keep.closing(port, own_address_list(answer)).await
        })
    }

    fn open_address_change(
        &self,
        ask: AddressAsk,
    ) -> Boxed<Result<Answering<AddressChanged>, TransportError>> {
        let binding = Arc::clone(&self.0);
        Box::pin(async move {
            let port = binding
                .admin(BTreeSet::from([AdminCapability::Peers]))
                .await?;
            Ok(Answering::closing(|keep| async move {
                let outcome = match ask {
                    AddressAsk::AddOne(address) => {
                        let peer = PeerAddress::peer_of(&address);
                        port.add_bootstrap_address(address)
                            .await
                            .map(|change| added_with_peer(line_outcome(&change), peer))
                    }
                    AddressAsk::AddLines(lines) => port
                        .add_bootstrap_addresses(lines.clone())
                        .await
                        .map(|change| lines_outcome(change, &lines)),
                    AddressAsk::Remove(address) => port
                        .remove_bootstrap_address(address)
                        .await
                        .map(|change| line_outcome(&change)),
                };
                if outcome.is_err() {
                    let failed = (outcome, not_read_back(AddressProblem::Internal));
                    return keep.closing(port, failed).await;
                }
                Some((outcome, address_read(port)))
            }))
        })
    }
}

/// Whether an act started at `since` has waited out its bound at `now`.
fn out_of_time(since: u64, now: u64) -> bool {
    now.saturating_sub(since) >= ADD_WAIT_MS
}

/// Where a trust read is.
enum ReadStage {
    /// The connection opening, and the seed asked on it.
    Opening(Call<Result<Answering<Rows>, TransportError>>),
    /// The read sent.
    Reading(Call<Rows>),
}

/// The identity's trust set, read on a connection of its own
/// ([`TransportClient::start_identity_trust`](crate::TransportClient::start_identity_trust)).
pub struct ReadingTrust {
    /// When it started: both stages' wait is measured from here.
    since: u64,
    /// `None` once the read has ended: answered, its connection closed
    /// in the stage that answered; at the bound, dropped, the budget
    /// keeping its place for the close wait.
    stage: Option<ReadStage>,
}

impl ReadingTrust {
    pub(crate) fn start(
        starts: &dyn StartActs,
        endpoint: EndpointId,
        seed: Option<FirstSeed>,
        now: u64,
    ) -> Self {
        Self {
            since: now,
            stage: Some(ReadStage::Opening(Call::start(
                starts.open_trust_read(endpoint, seed),
                now,
            ))),
        }
    }

    /// The rows, or why not; at the bound `Unavailable`, and a connection
    /// opened at or past it is not read on. `None` while waited for, and
    /// at every poll after it ended.
    pub(crate) fn poll(&mut self, now: u64) -> Option<Result<Vec<TrustedPeer>, TrustProblem>> {
        loop {
            match self.stage.take()? {
                ReadStage::Opening(mut call) => {
                    let Some(answer) = call.poll(now) else {
                        self.stage = Some(ReadStage::Opening(call));
                        return None;
                    };
                    match answer {
                        Answered::Answer(Ok(_)) if out_of_time(self.since, now) => {
                            return Some(Err(TrustProblem::Unavailable));
                        }
                        Answered::Answer(Ok(read)) => {
                            self.stage =
                                Some(ReadStage::Reading(Call::answering(read, self.since)));
                        }
                        Answered::Answer(Err(error)) => return Some(Err(classify_trust(error))),
                        Answered::NoAnswer => return Some(Err(TrustProblem::Unavailable)),
                    }
                }
                ReadStage::Reading(mut call) => {
                    let Some(answer) = call.poll(now) else {
                        self.stage = Some(ReadStage::Reading(call));
                        return None;
                    };
                    return Some(match answer {
                        Answered::Answer(rows) => rows.map_err(classify_trust),
                        Answered::NoAnswer => Err(TrustProblem::Unavailable),
                    });
                }
            }
        }
    }

    /// Whether the read is still waited for.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.stage.is_some()
    }
}

/// Where a trust change is.
enum TrustStage {
    /// The connection opening, and the seed asked on it.
    Opening(Call<Result<Answering<TrustSetAnswered>, TransportError>>),
    /// The change sent.
    Setting(Call<TrustSetAnswered>),
    /// The change made, the list read back.
    ReadingBack(Call<Rows>),
}

/// A change of the identity's trust in a peer, then its set read back
/// ([`TransportClient::start_set_identity_trust`](crate::TransportClient::start_set_identity_trust)).
pub struct SettingTrust {
    /// When it started: every stage's wait is measured from here.
    since: u64,
    /// `None` once the change has ended.
    stage: Option<TrustStage>,
}

impl SettingTrust {
    pub(crate) fn start(
        starts: &dyn StartActs,
        endpoint: EndpointId,
        seed: Option<FirstSeed>,
        (peer, allowed): (TransportIdentity, bool),
        now: u64,
    ) -> Self {
        Self {
            since: now,
            stage: Some(TrustStage::Opening(Call::start(
                starts.open_trust_set(endpoint, seed, peer, allowed),
                now,
            ))),
        }
    }

    /// The set read back, or what the stage it stopped in leaves known;
    /// `None` while waited for, and at every poll after it ended.
    pub(crate) fn poll(&mut self, now: u64) -> Option<Result<Vec<TrustedPeer>, TrustSetFailure>> {
        loop {
            match self.stage.take()? {
                TrustStage::Opening(mut call) => {
                    let Some(answer) = call.poll(now) else {
                        self.stage = Some(TrustStage::Opening(call));
                        return None;
                    };
                    match answer {
                        // Opened at the bound: nothing more leaves.
                        Answered::Answer(Ok(_)) if out_of_time(self.since, now) => {
                            return Some(Err(TrustSetFailure::NotMade(TrustProblem::Unavailable)));
                        }
                        Answered::Answer(Ok(set)) => {
                            self.stage =
                                Some(TrustStage::Setting(Call::answering(set, self.since)));
                        }
                        Answered::Answer(Err(error)) => {
                            return Some(Err(TrustSetFailure::NotMade(classify_trust(error))));
                        }
                        // Not open: nothing was sent.
                        Answered::NoAnswer => {
                            return Some(Err(TrustSetFailure::NotMade(TrustProblem::Unavailable)));
                        }
                    }
                }
                TrustStage::Setting(mut call) => {
                    let Some(answer) = call.poll(now) else {
                        self.stage = Some(TrustStage::Setting(call));
                        return None;
                    };
                    match answer {
                        Answered::Answer((change, back)) => {
                            if let Err(failure) = trust_set_answer(change) {
                                return Some(Err(failure));
                            }
                            // Made at the bound: no read-back is asked.
                            if out_of_time(self.since, now) {
                                return Some(Err(TrustSetFailure::MadeNotReadBack(
                                    TrustProblem::Unavailable,
                                )));
                            }
                            self.stage =
                                Some(TrustStage::ReadingBack(Call::answering(back, self.since)));
                        }
                        // Sent and not answered: it may have reached the
                        // daemon.
                        Answered::NoAnswer => {
                            return Some(Err(TrustSetFailure::Unconfirmed(
                                TrustProblem::Unavailable,
                            )));
                        }
                    }
                }
                TrustStage::ReadingBack(mut call) => {
                    let Some(answer) = call.poll(now) else {
                        self.stage = Some(TrustStage::ReadingBack(call));
                        return None;
                    };
                    return Some(match answer {
                        Answered::Answer(rows) => rows.map_err(|error| {
                            TrustSetFailure::MadeNotReadBack(classify_trust(error))
                        }),
                        Answered::NoAnswer => {
                            Err(TrustSetFailure::MadeNotReadBack(TrustProblem::Unavailable))
                        }
                    });
                }
            }
        }
    }

    /// Whether the change is still waited for.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.stage.is_some()
    }
}

/// The address list, read on a connection of its own
/// ([`TransportClient::start_addresses`](crate::TransportClient::start_addresses)).
pub struct ReadingAddresses {
    /// `None` once the read has ended.
    call: Option<Call<Listed>>,
}

impl ReadingAddresses {
    pub(crate) fn start(starts: &dyn StartActs, now: u64) -> Self {
        Self {
            call: Some(Call::answering(starts.read_addresses(), now)),
        }
    }

    /// The list, or why not; at the bound `Unavailable`. `None` while
    /// waited for, and at every poll after it ended.
    pub fn poll(&mut self, now: u64) -> Option<Result<AddressList, AddressProblem>> {
        let answer = self.call.as_mut()?.poll(now)?;
        self.call = None;
        Some(match answer {
            Answered::Answer(list) => list,
            Answered::NoAnswer => Err(AddressProblem::Unavailable),
        })
    }

    /// Whether the read is still waited for.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.call.is_some()
    }
}

/// This device's own addresses, read on a connection of its own
/// ([`TransportClient::start_own_addresses`](crate::TransportClient::start_own_addresses)).
pub struct ReadingOwnAddresses {
    /// `None` once the read has ended.
    call: Option<Call<Result<ShowAddresses, AddressProblem>>>,
}

impl ReadingOwnAddresses {
    pub(crate) fn start(starts: &dyn StartActs, now: u64) -> Self {
        Self {
            call: Some(Call::answering(starts.read_own_addresses(), now)),
        }
    }

    /// The addresses, or why not; at the bound `Unavailable`. `None`
    /// while waited for, and at every poll after it ended.
    pub fn poll(&mut self, now: u64) -> Option<Result<ShowAddresses, AddressProblem>> {
        let answer = self.call.as_mut()?.poll(now)?;
        self.call = None;
        Some(match answer {
            Answered::Answer(own) => own,
            Answered::NoAnswer => Err(AddressProblem::Unavailable),
        })
    }

    /// Whether the read is still waited for.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.call.is_some()
    }
}

/// Where an address change is.
enum AddressStage {
    /// The connection opening.
    Opening(Call<Result<Answering<AddressChanged>, TransportError>>),
    /// The change sent.
    Changing(Call<AddressChanged>),
    /// The change answered, the list read back.
    ReadingBack(AddressOutcome, Call<Listed>),
}

/// An add of one address or several, or a remove, then the list read
/// back ([`TransportClient::start_add_addresses`](crate::TransportClient::start_add_addresses) or [`TransportClient::start_remove_address`](crate::TransportClient::start_remove_address)).
pub struct ChangingAddresses {
    /// When it started: every stage's wait is measured from here.
    since: u64,
    /// `None` once the change has ended.
    stage: Option<AddressStage>,
}

impl ChangingAddresses {
    pub(crate) fn start(starts: &dyn StartActs, ask: AddressAsk, now: u64) -> Self {
        Self {
            since: now,
            stage: Some(AddressStage::Opening(Call::start(
                starts.open_address_change(ask),
                now,
            ))),
        }
    }

    /// What the change did with the list read back, or what the stage it
    /// stopped in leaves known; `None` while waited for, and at every
    /// poll after it ended.
    pub fn poll(&mut self, now: u64) -> Option<Result<AddressAnswer, AddressChangeFailure>> {
        loop {
            match self.stage.take()? {
                AddressStage::Opening(mut call) => {
                    let Some(answer) = call.poll(now) else {
                        self.stage = Some(AddressStage::Opening(call));
                        return None;
                    };
                    match answer {
                        // Opened at the bound: nothing more leaves.
                        Answered::Answer(Ok(_)) if out_of_time(self.since, now) => {
                            return Some(Err(AddressChangeFailure::NotMade(
                                AddressProblem::Unavailable,
                            )));
                        }
                        Answered::Answer(Ok(change)) => {
                            self.stage =
                                Some(AddressStage::Changing(Call::answering(change, self.since)));
                        }
                        Answered::Answer(Err(error)) => {
                            return Some(Err(AddressChangeFailure::NotMade(classify_address(
                                error,
                            ))));
                        }
                        // Not open: nothing was sent.
                        Answered::NoAnswer => {
                            return Some(Err(AddressChangeFailure::NotMade(
                                AddressProblem::Unavailable,
                            )));
                        }
                    }
                }
                AddressStage::Changing(mut call) => {
                    let Some(answer) = call.poll(now) else {
                        self.stage = Some(AddressStage::Changing(call));
                        return None;
                    };
                    match answer {
                        // Made at the bound: no read-back is asked.
                        Answered::Answer((Ok(outcome), _)) if out_of_time(self.since, now) => {
                            return Some(Ok(AddressAnswer {
                                outcome,
                                list: Err(AddressProblem::Unavailable),
                            }));
                        }
                        Answered::Answer((Ok(outcome), back)) => {
                            self.stage = Some(AddressStage::ReadingBack(
                                outcome,
                                Call::answering(back, self.since),
                            ));
                        }
                        Answered::Answer((Err(error), _)) => {
                            return Some(Err(change_failure(error)));
                        }
                        // Sent and not answered: it may have reached the
                        // runtime.
                        Answered::NoAnswer => {
                            return Some(Err(AddressChangeFailure::Unconfirmed(
                                AddressProblem::Unavailable,
                            )));
                        }
                    }
                }
                AddressStage::ReadingBack(outcome, mut call) => {
                    let Some(answer) = call.poll(now) else {
                        self.stage = Some(AddressStage::ReadingBack(outcome, call));
                        return None;
                    };
                    // What the change did is known whatever the read-back
                    // came to.
                    let list = match answer {
                        Answered::Answer(list) => list,
                        Answered::NoAnswer => Err(AddressProblem::Unavailable),
                    };
                    return Some(Ok(AddressAnswer { outcome, list }));
                }
            }
        }
    }

    /// Whether the change is still waited for.
    #[must_use]
    pub const fn is_running(&self) -> bool {
        self.stage.is_some()
    }
}
