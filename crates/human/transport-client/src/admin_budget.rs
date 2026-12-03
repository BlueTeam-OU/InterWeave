// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! One budget of administrative connections for a whole graphical client
//! (architect-cto's ruling A for j172): every admin open of one desktop
//! client -- each identity's advertise assertion, trust, peers and
//! settings acts, the roster's list, remove, default, add and settle, and
//! the standing status connection -- takes a slot of one shared budget
//! before it opens, and gives it back when its port is dropped. Each of
//! those calls is limited per identity already; together, N identities
//! could open more connections than the daemon's `ipc.max_admin_clients`,
//! past which it closes the newest with `Overloaded`.
//!
//! The budget is [`budget_for`] the profile's limit. A call waiting for a
//! slot has sent nothing to the daemon, and waits inside its own existing
//! bound: its caller drops it there, and a dropped waiter leaves the
//! queue (`a_dropped_waiter_leaves_the_queue_and_opens_nothing`). Slots
//! are handed out first come, first served
//! (`slots_are_handed_out_in_the_order_asked`).
//!
//! The standing status connection never holds the budget's last slot: at
//! most one status-only port stands, and only when the budget is two or
//! more, so the other calls always keep at least one
//! (`one_status_port_stands_and_a_second_reads_transiently`); otherwise a
//! status-only port is transient, and each of its reads opens, asks and
//! closes a connection of its own under a slot
//! (`at_one_the_status_port_holds_no_slot_between_reads`,
//! `the_clients_status_reader_at_one_holds_no_connection_between_reads`).
//! At a budget of one the opening of a status-only port still opens a
//! connection, to answer the port's identity, and closes it at once: its
//! first read opens another.
//!
//! The command-line client, the channel bridge and `transportctl` do not
//! use this; nor does Android, whose admin side is in-process. An
//! `Overloaded` answer is handled as before: this makes it rarer.
//!
//! Waiting needs no runtime: the queue is a mutex and a list of wakers,
//! not a runtime's semaphore, since the headless root this crate sits
//! under reaches no tokio (`check_human_layering.sh` rule 5), and the
//! facade polls its calls without awaiting them.

use std::collections::{BTreeSet, VecDeque};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use futures::future::Either;
use interweave_local_client_api::{
    AddressChange, AddressesChange, AdminBinding, AdminCapability, AdminPort, AdminStatus,
    AliasChange, BootstrapAddress, EndpointAddChange, EndpointAdminView, EndpointRemoveChange,
    EndpointTrustView, Generation, LocalAdminPort, OwnAddresses, PeerGateView, TrustAdminView,
    TrustChange, TrustDirection, TrustSeed,
};
use interweave_transport_api::{EndpointId, TransportError, TransportIdentity};

/// The budget when no profile value is known.
pub const BUDGET_WHEN_UNKNOWN: usize = 3;

/// The budget for a daemon admitting `max_admin_clients` admin
/// connections: one less than the limit from three up, leaving one for
/// another program (the command-line client, `transportctl`); the limit
/// itself at one or two, where leaving one would leave this client none
/// or a single slot; never below one; [`BUDGET_WHEN_UNKNOWN`] with no
/// value (`the_budget_follows_the_profiles_limit`).
#[must_use]
pub fn budget_for(max_admin_clients: Option<u32>) -> usize {
    let Some(limit) = max_admin_clients else {
        return BUDGET_WHEN_UNKNOWN;
    };
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    if limit >= 3 { limit - 1 } else { limit.max(1) }
}

/// The shared queue: how many slots are free, who waits for one, in
/// order, and who was handed one and has not taken it yet.
struct Gate {
    budget: usize,
    queue: Mutex<Queue>,
}

struct Queue {
    free: usize,
    next_ticket: u64,
    /// Each waiter's ticket and its latest waker, oldest first.
    waiting: VecDeque<(u64, Waker)>,
    /// Tickets handed a slot on a release, not yet polled to take it.
    granted: Vec<u64>,
    /// Whether a status-only port stands, holding a slot between reads.
    standing: bool,
}

impl Queue {
    /// A slot given back: to the oldest waiter if there is one -- the
    /// waker returned, to be woken once the lock is dropped -- else free.
    fn release(&mut self) -> Option<Waker> {
        if let Some((ticket, waker)) = self.waiting.pop_front() {
            self.granted.push(ticket);
            Some(waker)
        } else {
            self.free += 1;
            None
        }
    }
}

impl Gate {
    fn new(budget: usize) -> Self {
        let budget = budget.max(1);
        Self {
            budget,
            queue: Mutex::new(Queue {
                free: budget,
                next_ticket: 0,
                waiting: VecDeque::new(),
                granted: Vec::new(),
                standing: false,
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn release(&self) {
        let woken = self.lock().release();
        if let Some(waker) = woken {
            waker.wake();
        }
    }

    fn acquire(gate: &Arc<Self>) -> Acquire {
        Acquire {
            gate: Arc::clone(gate),
            ticket: None,
        }
    }

    /// The standing mark, if a status-only port may stand now: the budget
    /// is two or more and none stands
    /// (`at_one_the_status_port_holds_no_slot_between_reads`,
    /// `one_status_port_stands_and_a_second_reads_transiently`).
    fn claim_standing(gate: &Arc<Self>) -> Option<Standing> {
        if gate.budget < 2 {
            return None;
        }
        let mut queue = gate.lock();
        if queue.standing {
            return None;
        }
        queue.standing = true;
        Some(Standing(Arc::clone(gate)))
    }
}

/// A slot held: given back when dropped.
struct Slot(Arc<Gate>);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.release();
    }
}

/// The mark of the one standing status-only port: cleared when dropped.
struct Standing(Arc<Gate>);

impl Drop for Standing {
    fn drop(&mut self) {
        self.0.lock().standing = false;
    }
}

/// A wait for a slot. Dropped before it took one, it leaves the queue,
/// and a slot already handed to it goes on to the next waiter
/// (`a_dropped_waiter_leaves_the_queue_and_opens_nothing`,
/// `a_slot_handed_to_a_dropped_waiter_goes_to_the_next`).
struct Acquire {
    gate: Arc<Gate>,
    ticket: Option<u64>,
}

impl Future for Acquire {
    type Output = Slot;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Slot> {
        let this = &mut *self;
        let mut queue = this.gate.lock();
        match this.ticket {
            None => {
                // Behind anyone waiting, whatever is free: first come,
                // first served (`slots_are_handed_out_in_the_order_asked`).
                if queue.free > 0 && queue.waiting.is_empty() {
                    queue.free -= 1;
                    drop(queue);
                    return Poll::Ready(Slot(Arc::clone(&this.gate)));
                }
                let ticket = queue.next_ticket;
                queue.next_ticket = queue.next_ticket.wrapping_add(1);
                queue.waiting.push_back((ticket, cx.waker().clone()));
                this.ticket = Some(ticket);
                Poll::Pending
            }
            Some(ticket) => {
                if let Some(at) = queue.granted.iter().position(|&t| t == ticket) {
                    queue.granted.swap_remove(at);
                    drop(queue);
                    this.ticket = None;
                    return Poll::Ready(Slot(Arc::clone(&this.gate)));
                }
                if let Some((_, waker)) = queue.waiting.iter_mut().find(|(t, _)| *t == ticket) {
                    waker.clone_from(cx.waker());
                }
                Poll::Pending
            }
        }
    }
}

impl Drop for Acquire {
    fn drop(&mut self) {
        let Some(ticket) = self.ticket else {
            return;
        };
        let mut queue = self.gate.lock();
        if let Some(at) = queue.granted.iter().position(|&t| t == ticket) {
            queue.granted.swap_remove(at);
            let woken = queue.release();
            drop(queue);
            if let Some(waker) = woken {
                waker.wake();
            }
        } else {
            queue.waiting.retain(|(t, _)| *t != ticket);
        }
    }
}

/// An admin binding whose every open takes a slot of one budget, shared
/// by every clone.
pub struct AdminBudget<A> {
    inner: Arc<A>,
    gate: Arc<Gate>,
}

impl<A> Clone for AdminBudget<A> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
            gate: Arc::clone(&self.gate),
        }
    }
}

impl<A> AdminBudget<A> {
    /// `inner` under a budget of `budget` connections, at least one.
    #[must_use]
    pub fn new(inner: A, budget: usize) -> Self {
        Self {
            inner: Arc::new(inner),
            gate: Arc::new(Gate::new(budget)),
        }
    }

    /// The number of connections the budget admits at once.
    #[must_use]
    pub fn budget(&self) -> usize {
        self.gate.budget
    }

    /// Whether `other` draws on the same budget as this.
    #[must_use]
    pub fn shares_budget_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.gate, &other.gate)
    }

    /// How many handles draw on this budget now: every clone, and every
    /// port or wait made under one. What a composition test reads to see
    /// that what it built took its admin sides from this budget and not
    /// from another.
    #[must_use]
    pub fn holders(&self) -> usize {
        Arc::strong_count(&self.gate)
    }
}

impl<A> AdminBinding for AdminBudget<A>
where
    A: AdminBinding + Send + Sync + 'static,
    A::Admin: Send,
{
    type Admin = BudgetedPort<A>;

    /// Wait for a slot, then open. A failed open gives its slot back
    /// (`a_failed_open_gives_its_slot_back`); a port holds its slot until
    /// it is dropped, so no more ports are open at once than the budget
    /// (`never_more_ports_open_at_once_than_the_budget`).
    fn admin(
        &self,
        capabilities: BTreeSet<AdminCapability>,
    ) -> impl Future<Output = Result<BudgetedPort<A>, TransportError>> + Send {
        let inner = Arc::clone(&self.inner);
        let gate = Arc::clone(&self.gate);
        async move {
            let status_only =
                capabilities.len() == 1 && capabilities.contains(&AdminCapability::Status);
            let standing = if status_only {
                Gate::claim_standing(&gate)
            } else {
                None
            };
            let slot = Gate::acquire(&gate).await;
            let port = inner.admin(capabilities).await?;
            if status_only && standing.is_none() {
                // Transient: the identity kept, the port dropped and its
                // slot given back before the port is handed out.
                let local = port.port().clone();
                drop(port);
                drop(slot);
                return Ok(BudgetedPort {
                    kind: Kind::Transient { local, inner, gate },
                });
            }
            Ok(BudgetedPort {
                kind: Kind::Held(Held {
                    port,
                    _slot: slot,
                    _standing: standing,
                }),
            })
        }
    }
}

/// An open port and the slot it holds. Fields drop in order: the port is
/// dropped before its slot is given back. Dropping it asks the close; the
/// daemon may count the connection a moment longer, until it reads the
/// end of the stream (#814's review, R1).
struct Held<P> {
    port: P,
    _slot: Slot,
    _standing: Option<Standing>,
}

enum Kind<A: AdminBinding> {
    Held(Held<A::Admin>),
    /// A status-only port holding no connection: each read opens one.
    Transient {
        local: LocalAdminPort,
        inner: Arc<A>,
        gate: Arc<Gate>,
    },
}

/// A port opened under an [`AdminBudget`].
pub struct BudgetedPort<A: AdminBinding> {
    kind: Kind<A>,
}

/// One status read on a connection of its own, under a slot: the port is
/// dropped before the slot is given back, as in [`Held`].
async fn read_status_once<A>(inner: Arc<A>, gate: Arc<Gate>) -> Result<AdminStatus, TransportError>
where
    A: AdminBinding + Send + Sync,
    A::Admin: Send,
{
    let slot = Gate::acquire(&gate).await;
    let port = inner
        .admin(BTreeSet::from([AdminCapability::Status]))
        .await?;
    let answer = port.status().await;
    drop(port);
    drop(slot);
    answer
}

/// Delegate to the held port; a transient port holds `admin.status`
/// alone, so anything else is refused as the daemon would refuse it.
macro_rules! held {
    ($self:ident, $port:ident => $call:expr) => {
        match &$self.kind {
            Kind::Held(held) => {
                let $port = &held.port;
                Either::Left($call)
            }
            Kind::Transient { .. } => {
                Either::Right(std::future::ready(Err(TransportError::CapabilityDenied)))
            }
        }
    };
}

impl<A> AdminPort for BudgetedPort<A>
where
    A: AdminBinding + Send + Sync + 'static,
    A::Admin: Send,
{
    fn port(&self) -> &LocalAdminPort {
        match &self.kind {
            Kind::Held(held) => held.port.port(),
            Kind::Transient { local, .. } => local,
        }
    }

    /// A held port answers what the port it holds answers to its close,
    /// and gives its slot back only after that close, so the budget never
    /// lends a place the daemon may still count (`LOCAL-CLIENT.md` §5,
    /// A 2026-12-02; `a_held_ports_close_awaits_the_port_it_holds`). A
    /// transient port holds no connection: `Ok` at once.
    fn close(self) -> impl Future<Output = Result<(), TransportError>> + Send
    where
        Self: Sized,
    {
        async move {
            match self.kind {
                Kind::Held(Held {
                    port,
                    _slot: slot,
                    _standing: standing,
                }) => {
                    let answer = port.close().await;
                    drop(slot);
                    drop(standing);
                    answer
                }
                Kind::Transient { .. } => Ok(()),
            }
        }
    }

    fn status(&self) -> impl Future<Output = Result<AdminStatus, TransportError>> + Send {
        match &self.kind {
            Kind::Held(held) => Either::Left(held.port.status()),
            Kind::Transient { inner, gate, .. } => {
                Either::Right(read_status_once(Arc::clone(inner), Arc::clone(gate)))
            }
        }
    }

    fn leases(
        &self,
    ) -> impl Future<Output = Result<Vec<EndpointAdminView>, TransportError>> + Send {
        held!(self, p => p.leases())
    }

    fn revoke_endpoint(
        &self,
        endpoint: EndpointId,
    ) -> impl Future<Output = Result<(), TransportError>> + Send {
        held!(self, p => p.revoke_endpoint(endpoint))
    }

    fn set_endpoint_enabled(
        &self,
        endpoint: EndpointId,
        enabled: bool,
    ) -> impl Future<Output = Result<Option<Generation>, TransportError>> + Send {
        held!(self, p => p.set_endpoint_enabled(endpoint, enabled))
    }

    fn set_default_endpoint(
        &self,
        endpoint: Option<EndpointId>,
    ) -> impl Future<Output = Result<(), TransportError>> + Send {
        held!(self, p => p.set_default_endpoint(endpoint))
    }

    fn add_endpoint(
        &self,
        key: String,
        alias: String,
        allowed_client_kinds: Vec<String>,
    ) -> impl Future<Output = Result<EndpointAddChange, TransportError>> + Send {
        held!(self, p => p.add_endpoint(key, alias, allowed_client_kinds))
    }

    fn remove_endpoint(
        &self,
        endpoint: EndpointId,
    ) -> impl Future<Output = Result<EndpointRemoveChange, TransportError>> + Send {
        held!(self, p => p.remove_endpoint(endpoint))
    }

    fn set_endpoint_advertise(
        &self,
        endpoint: EndpointId,
        advertise: bool,
    ) -> impl Future<Output = Result<(), TransportError>> + Send {
        held!(self, p => p.set_endpoint_advertise(endpoint, advertise))
    }

    fn set_endpoint_alias(
        &self,
        endpoint: EndpointId,
        alias: String,
    ) -> impl Future<Output = Result<AliasChange, TransportError>> + Send {
        held!(self, p => p.set_endpoint_alias(endpoint, alias))
    }

    fn trust(&self) -> impl Future<Output = Result<TrustAdminView, TransportError>> + Send {
        held!(self, p => p.trust())
    }

    fn peers(&self) -> impl Future<Output = Result<Vec<PeerGateView>, TransportError>> + Send {
        held!(self, p => p.peers())
    }

    fn add_bootstrap_address(
        &self,
        address: String,
    ) -> impl Future<Output = Result<AddressChange, TransportError>> + Send {
        held!(self, p => p.add_bootstrap_address(address))
    }

    fn add_bootstrap_addresses(
        &self,
        addresses: Vec<String>,
    ) -> impl Future<Output = Result<AddressesChange, TransportError>> + Send {
        held!(self, p => p.add_bootstrap_addresses(addresses))
    }

    fn remove_bootstrap_address(
        &self,
        address: String,
    ) -> impl Future<Output = Result<AddressChange, TransportError>> + Send {
        held!(self, p => p.remove_bootstrap_address(address))
    }

    fn bootstrap_addresses(
        &self,
    ) -> impl Future<Output = Result<Vec<BootstrapAddress>, TransportError>> + Send {
        held!(self, p => p.bootstrap_addresses())
    }

    fn own_addresses(&self) -> impl Future<Output = Result<OwnAddresses, TransportError>> + Send {
        held!(self, p => p.own_addresses())
    }

    fn set_trust(
        &self,
        peer: TransportIdentity,
        allowed: bool,
    ) -> impl Future<Output = Result<TrustChange, TransportError>> + Send {
        held!(self, p => p.set_trust(peer, allowed))
    }

    fn endpoint_trust(
        &self,
        endpoint: EndpointId,
        direction: TrustDirection,
    ) -> impl Future<Output = Result<EndpointTrustView, TransportError>> + Send {
        held!(self, p => p.endpoint_trust(endpoint, direction))
    }

    fn set_endpoint_trust(
        &self,
        endpoint: EndpointId,
        peer: TransportIdentity,
        allowed: bool,
    ) -> impl Future<Output = Result<TrustChange, TransportError>> + Send {
        held!(self, p => p.set_endpoint_trust(endpoint, peer, allowed))
    }

    fn seed_endpoint_trust(
        &self,
        endpoint: EndpointId,
    ) -> impl Future<Output = Result<TrustSeed, TransportError>> + Send {
        held!(self, p => p.seed_endpoint_trust(endpoint))
    }

    fn shutdown(&self, grace: Duration) -> impl Future<Output = Result<(), TransportError>> + Send {
        held!(self, p => p.shutdown(grace))
    }
}
