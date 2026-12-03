// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! One budget of administrative connections for a whole graphical client
//! (architect-cto's ruling A for j172): every admin open of one desktop
//! client -- each identity's advertise assertion, trust, peers and
//! settings acts, the roster's list, remove, default, add and settle, and
//! the standing status connection -- takes a slot of one shared budget
//! before it opens, and gives it back once its port's close has ended:
//! awaited by the caller, or, for a port dropped without its close or a
//! close dropped part-way, held on by the budget, which polls it at each
//! wait for a slot and at each standing status read. Each of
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
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::task::{Context, Poll, Wake, Waker};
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

/// A port's close, boxed so the budget can hold it on past the future
/// that asked it.
type CloseFuture = Pin<Box<dyn Future<Output = Result<(), TransportError>> + Send>>;

/// The close of `port`, boxed: made where the port's type is known to be
/// `Send` and `'static`, and kept as a function in [`Held`], whose drop
/// needs it with no bound on the port.
fn boxed_close<P>(port: P) -> CloseFuture
where
    P: AdminPort + Send + 'static,
{
    Box::pin(port.close())
}

/// The shared queue: how many slots are free, who waits for one, in
/// order, and who was handed one and has not taken it yet.
struct Gate {
    budget: usize,
    queue: Mutex<Queue>,
    /// Closes whose asker went before they ended: a held port dropped
    /// without its close, or its close dropped part-way. Each keeps its
    /// slot -- and the standing mark, if it was the standing port's --
    /// until it ends, and is polled by each wait for a slot
    /// (`a_dropped_close_keeps_its_slot_until_the_close_ends`).
    unfinished: Mutex<Vec<Unfinished>>,
}

/// A close the budget holds on: its slot is counted taken until it ends.
struct Unfinished {
    close: CloseFuture,
    standing: bool,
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
            unfinished: Mutex::new(Vec::new()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_unfinished(&self) -> MutexGuard<'_, Vec<Unfinished>> {
        self.unfinished
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn release(&self) {
        let woken = self.lock().release();
        if let Some(waker) = woken {
            waker.wake();
        }
    }

    /// Wake every waiter: each polls the unfinished closes when it runs.
    fn wake_waiting(&self) {
        let wakers: Vec<Waker> = self.lock().waiting.iter().map(|(_, w)| w.clone()).collect();
        for waker in wakers {
            waker.wake();
        }
    }

    /// Hold `close` on with what its port held: the slot -- and the
    /// standing mark -- stay taken until the close ends. Nothing is
    /// polled here, so a drop outside any task holds it on as well; the
    /// waiters are woken to poll it.
    fn hold_on(&self, close: CloseFuture, ends: Ends) {
        let Ends { slot, standing } = ends;
        slot.keep();
        let standing = standing.map(Standing::keep).is_some();
        self.lock_unfinished().push(Unfinished { close, standing });
        self.wake_waiting();
    }

    /// Poll each unfinished close once; one that ended gives its slot
    /// back, and its mark. One that has not is left with a waker that
    /// wakes every waiter, so whichever runs next polls it again.
    fn drive(gate: &Arc<Self>) {
        let mut taken = std::mem::take(&mut *gate.lock_unfinished());
        if taken.is_empty() {
            return;
        }
        let waker = Waker::from(Arc::new(WakeWaiting(Arc::downgrade(gate))));
        let mut cx = Context::from_waker(&waker);
        taken.retain_mut(|unfinished| {
            if unfinished.close.as_mut().poll(&mut cx).is_pending() {
                return true;
            }
            if unfinished.standing {
                gate.lock().standing = false;
            }
            gate.release();
            false
        });
        gate.lock_unfinished().append(&mut taken);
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
        Some(Standing(Some(Arc::clone(gate))))
    }
}

/// The waker an unfinished close is polled with: weak, so a close the
/// gate holds does not hold the gate.
struct WakeWaiting(Weak<Gate>);

impl Wake for WakeWaiting {
    fn wake(self: Arc<Self>) {
        if let Some(gate) = self.0.upgrade() {
            gate.wake_waiting();
        }
    }
}

/// A slot held: given back when dropped, unless kept for a close the
/// budget holds on.
struct Slot(Option<Arc<Gate>>);

impl Slot {
    /// Leave the slot taken: the gate gives it back when the close it
    /// was kept for ends ([`Gate::drive`]).
    fn keep(mut self) {
        self.0 = None;
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        if let Some(gate) = self.0.take() {
            gate.release();
        }
    }
}

/// The mark of the one standing status-only port: cleared when dropped,
/// unless kept as [`Slot::keep`] keeps a slot.
struct Standing(Option<Arc<Gate>>);

impl Standing {
    fn keep(mut self) {
        self.0 = None;
    }
}

impl Drop for Standing {
    fn drop(&mut self) {
        if let Some(gate) = self.0.take() {
            gate.lock().standing = false;
        }
    }
}

/// What a held port gives back once its close has ended.
struct Ends {
    slot: Slot,
    standing: Option<Standing>,
}

/// A wait for a slot. Dropped before it took one, it leaves the queue,
/// and a slot already handed to it goes on to the next waiter
/// (`a_dropped_waiter_leaves_the_queue_and_opens_nothing`,
/// `a_slot_handed_to_a_dropped_waiter_goes_to_the_next`). Each poll
/// polls the closes the budget holds on, before it looks for a slot and
/// again once it is queued, so a close that ends after that wakes it.
struct Acquire {
    gate: Arc<Gate>,
    ticket: Option<u64>,
}

impl Acquire {
    /// A slot if one is this wait's now; otherwise queued, its waker kept.
    fn take(&mut self, cx: &Context<'_>) -> Option<Slot> {
        let mut queue = self.gate.lock();
        match self.ticket {
            None => {
                // Behind anyone waiting, whatever is free: first come,
                // first served (`slots_are_handed_out_in_the_order_asked`).
                if queue.free > 0 && queue.waiting.is_empty() {
                    queue.free -= 1;
                    drop(queue);
                    return Some(Slot(Some(Arc::clone(&self.gate))));
                }
                let ticket = queue.next_ticket;
                queue.next_ticket = queue.next_ticket.wrapping_add(1);
                queue.waiting.push_back((ticket, cx.waker().clone()));
                self.ticket = Some(ticket);
                None
            }
            Some(ticket) => {
                if let Some(at) = queue.granted.iter().position(|&t| t == ticket) {
                    queue.granted.swap_remove(at);
                    drop(queue);
                    self.ticket = None;
                    return Some(Slot(Some(Arc::clone(&self.gate))));
                }
                if let Some((_, waker)) = queue.waiting.iter_mut().find(|(t, _)| *t == ticket) {
                    waker.clone_from(cx.waker());
                }
                None
            }
        }
    }
}

impl Future for Acquire {
    type Output = Slot;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Slot> {
        let this = &mut *self;
        Gate::drive(&this.gate);
        if let Some(slot) = this.take(cx) {
            return Poll::Ready(slot);
        }
        // Queued now: a close that ends from here on wakes this wait.
        Gate::drive(&this.gate);
        this.take(cx).map_or(Poll::Pending, Poll::Ready)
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
    /// its close has ended, whether awaited or held on after a drop
    /// (`a_held_ports_close_awaits_the_port_it_holds`,
    /// `a_dropped_close_keeps_its_slot_until_the_close_ends`), so no more
    /// ports are open at once than the budget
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
            let held = Held::new(port, Ends { slot, standing }, &gate);
            if status_only
                && held
                    .ends
                    .as_ref()
                    .is_some_and(|ends| ends.standing.is_none())
            {
                // Transient: the identity kept, the port's close asked
                // before the port is handed out, its slot held until that
                // close ends.
                let local = held.local.clone();
                held.closing().ask().await;
                return Ok(BudgetedPort {
                    kind: Kind::Transient { local, inner, gate },
                });
            }
            Ok(BudgetedPort {
                kind: Kind::Held(held),
            })
        }
    }
}

/// An open port and what it gives back once its close has ended. Closed,
/// it closes the port it holds ([`Closing`]); dropped without a close,
/// it hands the port's close to the budget, which keeps the slot until
/// that close ends: the daemon counts the connection until it reads the
/// end of the stream, and frees it before it ends the stream in turn
/// (`LOCAL-CLIENT.md` §5, A 2026-12-02), so a slot given on at the drop
/// would lend a place the daemon may still count (#814's review, R1).
/// The drop polls nothing: a port may be dropped outside any task.
struct Held<P> {
    /// `None` only once taken by [`Held::closing`].
    port: Option<P>,
    /// `None` only once taken by [`Held::closing`].
    ends: Option<Ends>,
    /// The port's identity, kept to answer [`AdminPort::port`].
    local: LocalAdminPort,
    close: fn(P) -> CloseFuture,
    gate: Arc<Gate>,
}

impl<P> Held<P> {
    fn new(port: P, ends: Ends, gate: &Arc<Gate>) -> Self
    where
        P: AdminPort + Send + 'static,
    {
        Self {
            local: port.port().clone(),
            port: Some(port),
            ends: Some(ends),
            close: boxed_close::<P>,
            gate: Arc::clone(gate),
        }
    }

    /// The port: there until [`Held::closing`] takes it, which consumes
    /// the held port, so never `None` where a caller can ask.
    fn port(&self) -> Option<&P> {
        self.port.as_ref()
    }

    /// The port's close, with what it gives back when it ends.
    fn closing(mut self) -> Closing {
        Closing {
            close: self.port.take().map(self.close),
            ends: self.ends.take(),
            gate: Arc::clone(&self.gate),
        }
    }
}

impl<P> Drop for Held<P> {
    fn drop(&mut self) {
        if let (Some(port), Some(ends)) = (self.port.take(), self.ends.take()) {
            self.gate.hold_on((self.close)(port), ends);
        }
    }
}

/// A held port's close on its way. Ended, it gives the slot back -- and
/// the standing mark -- and answers what the port's close answered;
/// dropped before it ended, the close goes on under the budget, which
/// keeps them until it ends (the rule of
/// `a_dropped_close_keeps_its_slot_until_the_close_ends`).
struct Closing {
    close: Option<CloseFuture>,
    ends: Option<Ends>,
    gate: Arc<Gate>,
}

impl Closing {
    /// Poll the close once, here, and hand what is left to the budget:
    /// the close is asked in the caller's task -- over IPC the end of the
    /// client's stream is sent -- and the caller does not wait for its
    /// answer, while the slot stays held until it comes.
    async fn ask(mut self) {
        std::future::poll_fn(|cx| {
            let _ = Pin::new(&mut self).poll(cx);
            Poll::Ready(())
        })
        .await;
    }
}

impl Future for Closing {
    type Output = Result<(), TransportError>;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let Some(close) = self.close.as_mut() else {
            // Polled after it ended: nothing is left to close.
            return Poll::Ready(Ok(()));
        };
        let answer = std::task::ready!(close.as_mut().poll(cx));
        self.close = None;
        self.ends = None;
        Poll::Ready(answer)
    }
}

impl Drop for Closing {
    fn drop(&mut self) {
        if let (Some(close), Some(ends)) = (self.close.take(), self.ends.take()) {
            self.gate.hold_on(close, ends);
        }
    }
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

/// One status read on a connection of its own, under a slot: the answer
/// taken, the port's close asked and held on as a held port's is.
async fn read_status_once<A>(inner: Arc<A>, gate: Arc<Gate>) -> Result<AdminStatus, TransportError>
where
    A: AdminBinding + Send + Sync,
    A::Admin: Send + 'static,
{
    let slot = Gate::acquire(&gate).await;
    let port = inner
        .admin(BTreeSet::from([AdminCapability::Status]))
        .await?;
    let held = Held::new(
        port,
        Ends {
            slot,
            standing: None,
        },
        &gate,
    );
    let answer = match held.port() {
        Some(port) => port.status().await,
        None => Err(TransportError::BackendUnavailable),
    };
    held.closing().ask().await;
    answer
}

/// The held port; a transient port holds `admin.status` alone, so
/// anything else is refused as the daemon would refuse it.
macro_rules! held {
    ($self:ident, $port:ident => $call:expr) => {
        match &$self.kind {
            Kind::Held(Held {
                port: Some($port), ..
            }) => Either::Left($call),
            _ => Either::Right(std::future::ready(Err(TransportError::CapabilityDenied))),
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
            Kind::Held(held) => &held.local,
            Kind::Transient { local, .. } => local,
        }
    }

    /// A held port answers what the port it holds answers to its close,
    /// and gives its slot back only after that close has ended -- the
    /// close dropped before it ended goes on under the budget, the slot
    /// held -- so the budget never lends a place the daemon may still
    /// count (`LOCAL-CLIENT.md` §5, A 2026-12-02;
    /// `a_held_ports_close_awaits_the_port_it_holds`,
    /// `a_dropped_close_keeps_its_slot_until_the_close_ends`). A
    /// transient port holds no connection: `Ok` at once.
    fn close(self) -> impl Future<Output = Result<(), TransportError>> + Send {
        match self.kind {
            Kind::Held(held) => Either::Left(held.closing()),
            Kind::Transient { .. } => Either::Right(std::future::ready(Ok(()))),
        }
    }

    /// A held port's read polls, first, the closes the budget holds on:
    /// the standing status port reads on its interval, so a close held
    /// on is seen to end even while no open waits for a slot.
    fn status(&self) -> impl Future<Output = Result<AdminStatus, TransportError>> + Send {
        match &self.kind {
            Kind::Held(held) => {
                let gate = Arc::clone(&held.gate);
                let read = held!(self, p => p.status());
                Either::Left(async move {
                    Gate::drive(&gate);
                    read.await
                })
            }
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
