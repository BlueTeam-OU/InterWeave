// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! One budget of administrative connections for a whole graphical client
//! (architect-cto's ruling A for j172): every admin open of one desktop
//! client -- each identity's advertise assertion, trust, peers and
//! settings acts, the roster's list, remove, default, add and settle, and
//! the standing status connection -- takes a slot of one shared budget
//! before it opens, and gives it back once the daemon can no longer
//! count the connection. Each of those calls is limited per identity
//! already; together, N identities could open more connections than the
//! daemon's `ipc.max_admin_clients`, past which it closes the newest with
//! `Overloaded`.
//!
//! When that is depends on how the port ends. A close that answered --
//! `Ok`, or an error such as the port's own `Timeout` -- gives the slot
//! back at once: over IPC an `Ok` means the daemon freed the place, and
//! an error means the port's own wait for that ran out
//! (`a_completed_close_gives_the_slot_back_at_once`). A port dropped
//! without its close, or a close dropped before it answered, leaves a
//! connection the daemon may count until it reads the end of the stream,
//! later: its slot is given back no sooner than the budget's close wait
//! after the drop, or after the close began
//! (`a_port_dropped_unclosed_holds_its_slot_for_the_close_wait`,
//! `a_close_dropped_midway_holds_its_slot_for_the_close_wait`). The
//! composition root passes the port's own close wait
//! (`interweave_ipc_client::CLOSE_WAIT`), so a slot is not lent while the
//! connection it stood for may still be counted. The wait is a thread's
//! sleep, not a runtime timer (below).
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
//! status-only port is transient: its first read asks on the connection
//! its opening kept, and each later read opens, asks and closes one of
//! its own under a slot
//! (`at_one_the_status_port_holds_no_slot_between_reads`,
//! `the_clients_status_reader_at_one_holds_no_connection_between_reads`).
//! At a budget of one the opening of a status-only port still opens a
//! connection, to answer the port's identity, and keeps it, under its
//! slot, for the port's first read: one slot and one connection serve the
//! opening and that read. Each later read opens a connection of its own.
//! Every read closes the connection it asked on
//! (`a_transient_port_closes_what_it_opens`); a transient port dropped
//! before its first read drops the connection it kept, its slot
//! following [`Held`]'s drop.
//!
//! Those closes are the budget's own, and a read does not wait for its
//! close: it answers as soon as the daemon has. So the FIRST read of a
//! transient port, which asks on the opening's connection and needs no
//! slot of its own, answers inside its caller's bound against a daemon
//! that never ends a closed stream
//! (`a_transient_status_read_answers_before_its_close_does`). A LATER read
//! needs the slot the earlier read's close still holds, and waits until
//! that close answers or its close wait is out, below. With the facade's
//! five-second status interval and a ten-second close wait, a read that
//! starts five seconds after the last waits about five seconds for the
//! slot, inside its own ten-second bound
//! (`a_later_status_read_lands_behind_a_parked_close_that_never_answers`).
//!
//! The close is parked in the gate still holding its slot, which it gives
//! back when it answers; a parked close is driven by whoever asks for a
//! slot -- each waiter polls the parked closes with its own waker before
//! it looks at the queue, parking one wakes every waiter so each does,
//! and a waiter handed a slot, or leaving, while closes stay parked wakes
//! the others, so one of them goes on polling them
//! (`a_waiter_behind_a_parked_close_gets_the_slot_when_it_answers`,
//! `a_waiter_left_behind_a_parked_close_is_woken_when_it_answers`,
//! `a_waiter_handed_a_slot_wakes_the_one_left_behind_a_parked_close`). A
//! parked close has the budget's close wait from its park: a waiter that
//! finds it past that drops it, and its slot comes back, as for any close
//! dropped mid-way (`a_parked_close_past_the_close_wait_gives_its_slot_back`).
//! Nothing wakes a waiter at that moment, so the slot comes back at the
//! next poll after it; the facade polls on every tick. Over IPC the
//! port's own close wait ends such a close at about the same time. A
//! [`BudgetedPort`]'s own close is not parked: its caller awaits it, as
//! its contract says.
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
use std::time::{Duration, Instant};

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
/// order, and who was handed one and has not taken it yet; and how long a
/// connection ended without a completed close may still be counted.
struct Gate {
    budget: usize,
    close_wait: Duration,
    queue: Mutex<Queue>,
    /// The budget's own closes, each still holding its place, that no
    /// call waits for: driven by the waiters ([`Gate::drive_parked`]).
    /// Locked before `queue` whenever both are, never after it: a close
    /// that answers gives its slot back, which takes `queue`.
    parked: Mutex<Vec<(Instant, ParkedClose)>>,
}

/// A close the budget parked: it owns the port and its place. Kept beside
/// when it was parked.
type ParkedClose = Pin<Box<dyn Future<Output = ()> + Send>>;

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
    fn new(budget: usize, close_wait: Duration) -> Self {
        let budget = budget.max(1);
        Self {
            budget,
            close_wait,
            queue: Mutex::new(Queue {
                free: budget,
                next_ticket: 0,
                waiting: VecDeque::new(),
                granted: Vec::new(),
                standing: false,
            }),
            parked: Mutex::new(Vec::new()),
        }
    }

    /// Poll every parked close with `cx`, dropping each that answered --
    /// which gave its slot back -- and each parked longer than the close
    /// wait, which gives its slot back then: its [`Closing`] dropped, the
    /// wait measured from the close's start, which was its park. Called
    /// with no lock of the gate held.
    fn drive_parked(&self, cx: &mut Context<'_>) {
        let mut parked = self.parked.lock().unwrap_or_else(PoisonError::into_inner);
        parked.retain_mut(|(since, close)| {
            close.as_mut().poll(cx).is_pending() && since.elapsed() < self.close_wait
        });
    }

    /// Wake every waiter while closes stay parked: called by a waiter
    /// that stops polling them -- it was handed a slot, or it is dropped -- so
    /// that another polls them, and is woken when one answers. Called
    /// with no lock of the gate held.
    fn hand_on_parked(&self) {
        if self
            .parked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
        {
            return;
        }
        let waiting: Vec<Waker> = self.lock().waiting.iter().map(|(_, w)| w.clone()).collect();
        for waker in waiting {
            waker.wake();
        }
    }

    /// Park `close`: polled once with `cx`, kept if it has not answered,
    /// and every waiter woken so each polls it with its own waker
    /// ([`Acquire`]) and is woken when it answers.
    fn park(&self, mut close: ParkedClose, cx: &mut Context<'_>) {
        let since = Instant::now();
        if close.as_mut().poll(cx).is_ready() {
            return;
        }
        self.parked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((since, close));
        let waiting: Vec<Waker> = self.lock().waiting.iter().map(|(_, w)| w.clone()).collect();
        for waker in waiting {
            waker.wake();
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

/// What one open connection holds of the budget: its slot and, for the
/// standing status port, the mark. Dropped, both are given back at once;
/// [`Place::release_from`] gives them back later.
struct Place {
    slot: Slot,
    _standing: Option<Standing>,
}

impl Place {
    /// Given back no sooner than the budget's close wait after `since`,
    /// for a connection that ended at `since` without a completed close,
    /// which the daemon may count until it reads the end of the stream
    /// (`a_port_dropped_unclosed_holds_its_slot_for_the_close_wait`).
    /// A named thread sleeps the rest of the wait out and drops the
    /// place: not a runtime timer, the facade reaching no runtime
    /// (`check_human_layering.sh` rule 5), as `client.rs`'s `deadline`.
    /// A thread that cannot be started drops its closure, and the place
    /// with it, so the slot is given back at once: that is resource
    /// exhaustion, and keeping the slot instead would shrink the budget
    /// for the rest of the client's life.
    fn release_from(self, since: Instant) {
        let wait = self.slot.0.close_wait.saturating_sub(since.elapsed());
        if wait.is_zero() {
            return;
        }
        let _ = std::thread::Builder::new()
            .name("admin-slot-release".to_owned())
            .spawn(move || {
                std::thread::sleep(wait);
                drop(self);
            });
    }
}

/// A place whose connection's close has begun: given back at once when
/// the close answers ([`Closing::answered`]), and from the close's start
/// ([`Place::release_from`]) if the close is dropped before it answered
/// (`a_close_dropped_midway_holds_its_slot_for_the_close_wait`).
struct Closing {
    place: Option<Place>,
    since: Instant,
}

impl Closing {
    fn answered(mut self) {
        drop(self.place.take());
    }
}

impl Drop for Closing {
    fn drop(&mut self) {
        if let Some(place) = self.place.take() {
            place.release_from(self.since);
        }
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
        // First the parked closes, with this waiter's waker: one that
        // answers gives its slot back, maybe to this waiter, and one that
        // has not will wake this waiter when it can go on.
        this.gate.drive_parked(cx);
        let mut queue = this.gate.lock();
        match this.ticket {
            None => {
                // Behind anyone waiting, whatever is free: first come,
                // first served (`slots_are_handed_out_in_the_order_asked`).
                if queue.free > 0 && queue.waiting.is_empty() {
                    queue.free -= 1;
                    // No one waits behind it, so it hands nothing on.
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
                    this.gate.hand_on_parked();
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
            drop(queue);
        }
        self.gate.hand_on_parked();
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
    /// `inner` under a budget of `budget` connections, at least one. A
    /// connection ended without a completed close keeps its slot for
    /// `close_wait` -- the longest `inner`'s ports wait for the daemon to
    /// end the stream (over IPC `interweave_ipc_client::CLOSE_WAIT`), so
    /// the daemon has read the end of it by then.
    #[must_use]
    pub fn new(inner: A, budget: usize, close_wait: Duration) -> Self {
        Self {
            inner: Arc::new(inner),
            gate: Arc::new(Gate::new(budget, close_wait)),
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
    /// its close has answered (`a_held_ports_close_awaits_the_port_it_holds`),
    /// or for the close wait after it was dropped unclosed
    /// (`a_port_dropped_unclosed_holds_its_slot_for_the_close_wait`), so
    /// no more ports are open at once than the budget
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
            let transient = status_only && standing.is_none();
            let held = Held::new(port, slot, standing);
            if transient {
                // Transient: the opening's connection kept, under its
                // slot, for the port's first read.
                let local = held.local.clone();
                return Ok(BudgetedPort {
                    kind: Kind::Transient {
                        local,
                        inner,
                        gate,
                        first: Mutex::new(Some(held)),
                    },
                });
            }
            Ok(BudgetedPort {
                kind: Kind::Held(held),
            })
        }
    }
}

/// An open port and the place it holds, `None` once [`Held::close`] has
/// taken them, beside the port's identity. Dropped unclosed, the port is
/// dropped -- which over IPC aborts the connection's tasks, and the
/// daemon counts the connection until it reads the end of the stream --
/// and its place is given back after the close wait
/// ([`Place::release_from`]).
struct Held<P> {
    local: LocalAdminPort,
    open: Option<(P, Place)>,
}

impl<P: AdminPort> Held<P> {
    fn new(port: P, slot: Slot, standing: Option<Standing>) -> Self {
        Self {
            local: port.port().clone(),
            open: Some((
                port,
                Place {
                    slot,
                    _standing: standing,
                },
            )),
        }
    }

    fn port(&self) -> Option<&P> {
        self.open.as_ref().map(|(port, _)| port)
    }

    /// The port's close, awaited under its place: the place is given back
    /// once the close answered, whatever it answered, or from the close's
    /// start if this is dropped first ([`Closing`]).
    async fn close(mut self) -> Result<(), TransportError> {
        let Some((port, place)) = self.open.take() else {
            return Ok(());
        };
        let closing = Closing {
            place: Some(place),
            since: Instant::now(),
        };
        let answer = port.close().await;
        closing.answered();
        answer
    }
}

impl<P> Drop for Held<P> {
    fn drop(&mut self) {
        if let Some((port, place)) = self.open.take() {
            drop(port);
            place.release_from(Instant::now());
        }
    }
}

enum Kind<A: AdminBinding> {
    Held(Held<A::Admin>),
    /// A status-only port holding no connection between reads: its first
    /// read asks on the opening's connection, kept for it, and each later
    /// read opens one of its own.
    Transient {
        local: LocalAdminPort,
        inner: Arc<A>,
        gate: Arc<Gate>,
        /// The opening's connection and its slot, until the first read
        /// takes them.
        first: Mutex<Option<Held<A::Admin>>>,
    },
}

/// A port opened under an [`AdminBudget`].
pub struct BudgetedPort<A: AdminBinding> {
    kind: Kind<A>,
}

/// `held`'s close parked in `gate` ([`Gate::park`]): this returns at
/// once, and the close goes on under its place.
async fn park<P: AdminPort + Send + 'static>(gate: &Gate, held: Held<P>) {
    let mut close: Option<ParkedClose> = Some(Box::pin(async move {
        let _ = held.close().await;
    }));
    std::future::poll_fn(|cx| {
        if let Some(close) = close.take() {
            gate.park(close, cx);
        }
        Poll::Ready(())
    })
    .await;
}

/// One status read, on `first` -- the opening's connection, kept for the
/// first read -- or on a connection of its own under a slot; its close
/// parked ([`park`]), so the read answers as soon as the daemon has.
/// Dropped before then, the slot follows [`Held`]'s drop.
async fn read_status_once<A>(
    inner: Arc<A>,
    gate: Arc<Gate>,
    first: Option<Held<A::Admin>>,
) -> Result<AdminStatus, TransportError>
where
    A: AdminBinding + Send + Sync,
    A::Admin: Send + 'static,
{
    let held = if let Some(held) = first {
        held
    } else {
        let slot = Gate::acquire(&gate).await;
        let port = inner
            .admin(BTreeSet::from([AdminCapability::Status]))
            .await?;
        Held::new(port, slot, None)
    };
    let answer = match held.port() {
        Some(port) => port.status().await,
        None => Err(TransportError::BackendUnavailable),
    };
    park(&gate, held).await;
    answer
}

/// Delegate to the held port; a transient port holds `admin.status`
/// alone, so anything else is refused as the daemon would refuse it.
macro_rules! held {
    ($self:ident, $port:ident => $call:expr) => {
        match $self.held_port() {
            Some($port) => Either::Left($call),
            None => Either::Right(std::future::ready(Err(TransportError::CapabilityDenied))),
        }
    };
}

impl<A: AdminBinding> BudgetedPort<A> {
    /// The port held for these calls, if any: a transient port holds none
    /// for them (the connection its opening kept serves its first status
    /// read alone), and a held one has one until its close takes it.
    fn held_port(&self) -> Option<&A::Admin> {
        match &self.kind {
            Kind::Held(held) => held.port(),
            Kind::Transient { .. } => None,
        }
    }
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
    /// and gives its slot back only after that close, so the budget never
    /// lends a place the daemon may still count (`LOCAL-CLIENT.md` §5,
    /// A 2026-12-02; `a_held_ports_close_awaits_the_port_it_holds`); a
    /// close dropped before it answered gives it back after the close
    /// wait ([`Closing`]). A transient port closes the opening's
    /// connection if no read has taken it, as a held one does, and
    /// otherwise holds none: `Ok` at once.
    async fn close(self) -> Result<(), TransportError> {
        match self.kind {
            Kind::Held(held) => held.close().await,
            Kind::Transient { first, .. } => {
                match first.into_inner().unwrap_or_else(PoisonError::into_inner) {
                    Some(held) => held.close().await,
                    None => Ok(()),
                }
            }
        }
    }

    fn status(&self) -> impl Future<Output = Result<AdminStatus, TransportError>> + Send {
        match &self.kind {
            Kind::Held(held) => Either::Left(match held.port() {
                Some(port) => Either::Left(port.status()),
                None => Either::Right(std::future::ready(Err(TransportError::BackendUnavailable))),
            }),
            Kind::Transient {
                inner, gate, first, ..
            } => {
                let first = first.lock().unwrap_or_else(PoisonError::into_inner).take();
                Either::Right(read_status_once(Arc::clone(inner), Arc::clone(gate), first))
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
