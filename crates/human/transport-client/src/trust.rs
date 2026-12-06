// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Trust as one identity holds it (ADR-0067 decision 6, `LOCAL-IPC.md`'s
//! endpoint dimension): every read and write names the endpoint of the
//! identity it is made as, and none reaches the operator's list.
//!
//! [`IdentityTrustPort`] is the only way the facade reaches a trust
//! port: it keeps the port private and the endpoint fixed, so a call
//! without an endpoint has no door here
//! (`no_trust_call_reads_or_writes_the_operators_list`, `tests/facade.rs`).

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use interweave_local_client_api::{
    AdminBinding, AdminCapability, AdminPort, EndpointSetKind, TrustChange, TrustDirection,
    TrustedPeer,
};
use interweave_transport_api::{EndpointId, TransportError, TransportIdentity};

/// The authored first identity's seed (`admin.trust.seed`, ADR-0067
/// decision 6): asked on EVERY trust connection the client opens, before
/// that connection's first read or write, whichever identity the
/// connection is for -- the seed is safe to repeat, and the first
/// identity's set must exist before any trust act shows or changes trust
/// -- and for the first identity alone: an added identity is given its
/// own empty set at its add, so it is never seeded
/// (`an_added_identity_is_never_seeded`). Clones share one record of
/// whether a seed was answered in this process run.
#[derive(Debug, Clone)]
pub struct FirstSeed {
    first: EndpointId,
    answered: Arc<AtomicBool>,
}

impl FirstSeed {
    /// The seed of `first`, the authored first identity's endpoint.
    #[must_use]
    pub fn new(first: EndpointId) -> Self {
        Self {
            first,
            answered: Arc::default(),
        }
    }

    /// The endpoint it seeds.
    #[must_use]
    pub const fn first(&self) -> &EndpointId {
        &self.first
    }

    /// Whether a seed was answered -- `seeded` or `present`, either is the
    /// set existing -- on any connection of any clone in this process
    /// run. Kept in memory only: a new run asks again, and a failed seed
    /// leaves it as it was (`a_failed_seed_changes_nothing_the_read_or_the_write_says`).
    #[must_use]
    pub fn answered(&self) -> bool {
        self.answered.load(Ordering::Acquire)
    }

    /// Record that a seed was answered, for every clone. Public for a
    /// roster that takes over an open add form whose key was made after
    /// a seed answered in the run before it: that form asks no seed
    /// (identities §6.2, "When the network service stops or starts under
    /// the form").
    pub fn answer(&self) {
        self.answered.store(true, Ordering::Release);
    }
}

/// This node's `PeerId` as any client of the process learned it. Every
/// identity a profile holds lives on the one node, so they share one
/// `PeerId`, and a client that never opened a session of its own (a
/// refused open, or one that reads no status) still names it as the local
/// peer of its trust list: without it, typing the node's own `PeerId`
/// would not be told from any other refusal
/// (`a_client_without_a_session_names_the_peer_another_learned`). Clones
/// share one cell; a client made without one keeps a private cell, which
/// is the peer it learned itself.
///
/// A sibling of [`FirstSeed`] and not a field of it: the seed is fixed at
/// construction and answers a question about the first identity, this
/// one is written by whichever client learns the peer first.
#[derive(Debug, Clone, Default)]
pub struct NodePeer {
    peer: Arc<Mutex<Option<TransportIdentity>>>,
}

impl NodePeer {
    /// An empty cell, to give to every client of one node.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The peer, once any client sharing the cell learned it.
    #[must_use]
    pub fn get(&self) -> Option<TransportIdentity> {
        self.peer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Record the peer a session or a status read named.
    pub(crate) fn learn(&self, peer: TransportIdentity) {
        *self.peer.lock().unwrap_or_else(PoisonError::into_inner) = Some(peer);
    }
}

/// One identity's trust as its two `admin.trust.list` answers gave it.
pub(crate) struct HeldTrust {
    /// The set kind the inbound answer carried.
    pub(crate) inbound: EndpointSetKind,
    /// The set kind the outbound answer carried.
    pub(crate) outbound: EndpointSetKind,
    /// The peers both answers hold, in the inbound answer's order.
    pub(crate) both: Vec<TrustedPeer>,
}

/// One administrative connection holding `admin.trust` alone, bound to
/// one identity's endpoint: the port is never handed out, and its only
/// calls are the identity's read and write.
pub(crate) struct IdentityTrustPort<P> {
    port: P,
    endpoint: EndpointId,
}

impl<P: AdminPort> IdentityTrustPort<P> {
    /// Open the connection and, given a seed, ask it first. A failed seed
    /// is dropped and draws no state of its own (architect-cto's ruling,
    /// 2026-11-26): the read or write that follows still names the
    /// endpoint, and says what failed if the set is not there.
    pub(crate) async fn open<A: AdminBinding<Admin = P>>(
        binding: &A,
        endpoint: EndpointId,
        seed: Option<&FirstSeed>,
    ) -> Result<Self, TransportError> {
        let port = binding
            .admin(BTreeSet::from([AdminCapability::Trust]))
            .await?;
        if let Some(seed) = seed
            && port.seed_endpoint_trust(seed.first.clone()).await.is_ok()
        {
            seed.answer();
        }
        Ok(Self { port, endpoint })
    }

    /// The peers BOTH members of the identity's set hold, in the inbound
    /// member's order: the person's view of the set (`LOCAL-IPC.md`, the
    /// endpoint dimension). A peer one member alone holds is not trusted
    /// to the person, and the trust act on it writes both.
    ///
    /// The two directions are two reads, not one atomic answer: a write
    /// between them can show a peer in one and not the other, which reads
    /// as not trusted until the next read, which sees both again.
    ///
    /// The connection is taken and handed back with the answer, rather
    /// than borrowed: a borrow held across the calls would make the
    /// future `Send` only for a port that is also `Sync`, and the settings
    /// acts hold it as a `Send` future across turns (`settings_acts.rs`).
    pub(crate) async fn read(self) -> (Self, Result<Vec<TrustedPeer>, TransportError>) {
        let (port, held) = self.read_held().await;
        (port, held.map(|held| held.both))
    }

    /// [`Self::read`]'s peers with the set kind each of the two answers
    /// carried, which "Which line shows" reads (`design/2026-10-24-identity-key.md`
    /// §5.3; architect-cto's ruling R1, 2026-12-01).
    pub(crate) async fn read_held(self) -> (Self, Result<HeldTrust, TransportError>) {
        let inbound = match self
            .port
            .endpoint_trust(self.endpoint.clone(), TrustDirection::Inbound)
            .await
        {
            Ok(inbound) => inbound,
            Err(e) => return (self, Err(e)),
        };
        let outbound = match self
            .port
            .endpoint_trust(self.endpoint.clone(), TrustDirection::Outbound)
            .await
        {
            Ok(outbound) => outbound,
            Err(e) => return (self, Err(e)),
        };
        let held: BTreeSet<&TransportIdentity> =
            outbound.allowed.iter().map(|row| &row.peer).collect();
        let both = inbound
            .allowed
            .into_iter()
            .filter(|row| held.contains(&row.peer))
            .collect();
        (
            self,
            Ok(HeldTrust {
                inbound: inbound.set,
                outbound: outbound.set,
                both,
            }),
        )
    }

    /// The same connection, bound to another identity's endpoint: a
    /// Replace's trust copy reads the old identity and writes the new one
    /// on one connection (`identity_replace.rs`). The port stays private.
    pub(crate) fn rebind(self, endpoint: EndpointId) -> Self {
        Self {
            port: self.port,
            endpoint,
        }
    }

    /// Close the connection, awaited, whatever the close answers: every
    /// holder ends its act with this once it has the act's answer, which
    /// the close does not change. The admin budget gives the connection's
    /// slot back when the close answers; a port dropped unclosed keeps
    /// its slot for the budget's close wait (`admin_budget.rs`).
    pub(crate) async fn close(self) {
        let _ = self.port.close().await;
    }

    /// Write `peer` into, or out of, both members of the identity's set;
    /// the connection handed back as [`Self::read`] hands it.
    pub(crate) async fn set(
        self,
        peer: TransportIdentity,
        allowed: bool,
    ) -> (Self, Result<TrustChange, TransportError>) {
        let change = self
            .port
            .set_endpoint_trust(self.endpoint.clone(), peer, allowed)
            .await;
        (self, change)
    }
}
