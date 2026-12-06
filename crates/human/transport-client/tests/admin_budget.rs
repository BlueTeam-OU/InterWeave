// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The client-wide admin-connection budget (architect-cto's ruling A for
//! j172): over the fake node's admin side, counted -- how many ports are
//! open now, the most ever open at once, and how many opens reached it.
//!
//! What this does NOT prove: a real daemon's `ipc.max_admin_clients`
//! refusal (nothing here answers `Overloaded` for a count), the roster's
//! calls together (`crates/human/app-core/tests/admin_budget.rs`).
//!
//! Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::FutureExt as _;
use interweave_human_store::{HumanStore, StoreOptions};
use interweave_human_transport_client::{
    ADD_WAIT_MS, AddressChangeFailure, AdminBudget, BUDGET_WHEN_UNKNOWN, ClientConfig,
    Connectivity, CopyEnd, DefaultChange, EnabledChange, EndpointsRead, FirstSeed, OPEN_WAIT_MS,
    ReadingOthers, STATUS_WAIT_MS, SeedAsk, SessionState, TransportClient, TrustCopy,
    TrustSetFailure, budget_for,
};
use interweave_local_client_api::{
    AddressChange, AddressesChange, AdminBinding, AdminCapability, AdminPort, AdminStatus,
    BootstrapAddress, EndpointAdminView, EndpointTrustView, Generation, LocalAdminPort,
    OwnAddresses, TrustAdminView, TrustChange, TrustDirection, TrustSeed,
};
use interweave_local_client_fake::{FakeAdmin, FakeConfig, FakeEndpoint, FakeNetwork, FakeNode};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{EndpointId, Health, TransportError, TransportIdentity};

fn human() -> EndpointId {
    endpoint_id("human")
}

/// What reached the daemon's admin side.
#[derive(Default)]
struct Count {
    /// Ports open now.
    live: AtomicUsize,
    /// The most ports ever open at once.
    peak: AtomicUsize,
    /// Opens that reached the daemon, answered or refused.
    opened: AtomicUsize,
    /// The next open is refused `BackendUnavailable`.
    fail_next: AtomicBool,
    /// The capabilities of each open that reached the daemon, in order.
    asked: Mutex<Vec<BTreeSet<AdminCapability>>>,
    /// Port closes that reached the daemon's side.
    closes: AtomicUsize,
    /// When set, a port's close waits for it and then answers `Timeout`.
    hold_close: Mutex<Option<Arc<tokio::sync::Notify>>>,
    /// When set, a port's close answers `Ok` after this long.
    close_late: Mutex<Option<Duration>>,
    /// `hold_close` holds only the closes from this one on, counted by
    /// `closes` from zero.
    hold_from: AtomicUsize,
    /// When set, a status read waits for it before it answers.
    hold_status: Mutex<Option<Arc<tokio::sync::Notify>>>,
    /// Ports dropped without their close.
    unclosed: AtomicUsize,
    /// While set, every call on an open port answers `BackendUnavailable`
    /// (its close still answers).
    fail_calls: AtomicBool,
    /// Calls made on open ports, counted from zero.
    calls: AtomicUsize,
    /// When set, every call from this one on (by `calls`) answers
    /// `BackendUnavailable`, as `fail_calls` does.
    fail_from: Mutex<Option<usize>>,
}

/// The fake node's admin side, counted.
#[derive(Clone)]
struct Counting {
    node: FakeNode,
    count: Arc<Count>,
}

impl Counting {
    fn live(&self) -> usize {
        self.count.live.load(Ordering::SeqCst)
    }
    fn peak(&self) -> usize {
        self.count.peak.load(Ordering::SeqCst)
    }
    fn opened(&self) -> usize {
        self.count.opened.load(Ordering::SeqCst)
    }
    fn asked(&self) -> Vec<BTreeSet<AdminCapability>> {
        self.count.asked.lock().unwrap().clone()
    }
}

struct Port {
    inner: FakeAdmin,
    count: Arc<Count>,
    /// Set by its close, so its drop counts the ports dropped unclosed.
    closed: bool,
}

impl Port {
    /// A call's first step: refused while the daemon fails calls.
    fn answering(&self) -> Result<(), TransportError> {
        let call = self.count.calls.fetch_add(1, Ordering::SeqCst);
        let from = *self.count.fail_from.lock().unwrap();
        if self.count.fail_calls.load(Ordering::SeqCst) || from.is_some_and(|from| call >= from) {
            return Err(TransportError::BackendUnavailable);
        }
        Ok(())
    }
}

impl Drop for Port {
    fn drop(&mut self) {
        self.count.live.fetch_sub(1, Ordering::SeqCst);
        if !self.closed {
            self.count.unclosed.fetch_add(1, Ordering::SeqCst);
        }
    }
}

impl AdminBinding for Counting {
    type Admin = Port;

    fn admin(
        &self,
        capabilities: BTreeSet<AdminCapability>,
    ) -> impl Future<Output = Result<Port, TransportError>> + Send {
        let node = self.node.clone();
        let count = Arc::clone(&self.count);
        async move {
            count.opened.fetch_add(1, Ordering::SeqCst);
            count.asked.lock().unwrap().push(capabilities.clone());
            if count.fail_next.swap(false, Ordering::SeqCst) {
                return Err(TransportError::BackendUnavailable);
            }
            let inner = AdminBinding::admin(&node, capabilities).await?;
            let live = count.live.fetch_add(1, Ordering::SeqCst) + 1;
            count.peak.fetch_max(live, Ordering::SeqCst);
            Ok(Port {
                inner,
                count,
                closed: false,
            })
        }
    }
}

impl AdminPort for Port {
    fn port(&self) -> &LocalAdminPort {
        self.inner.port()
    }
    async fn status(&self) -> Result<AdminStatus, TransportError> {
        self.answering()?;
        let hold = self.count.hold_status.lock().unwrap().clone();
        if let Some(hold) = hold {
            hold.notified().await;
        }
        self.inner.status().await
    }
    async fn leases(&self) -> Result<Vec<EndpointAdminView>, TransportError> {
        self.answering()?;
        self.inner.leases().await
    }
    async fn endpoint_trust(
        &self,
        endpoint: EndpointId,
        direction: TrustDirection,
    ) -> Result<EndpointTrustView, TransportError> {
        self.answering()?;
        self.inner.endpoint_trust(endpoint, direction).await
    }
    async fn set_endpoint_trust(
        &self,
        endpoint: EndpointId,
        peer: TransportIdentity,
        allowed: bool,
    ) -> Result<TrustChange, TransportError> {
        self.answering()?;
        self.inner.set_endpoint_trust(endpoint, peer, allowed).await
    }
    async fn seed_endpoint_trust(&self, endpoint: EndpointId) -> Result<TrustSeed, TransportError> {
        self.answering()?;
        self.inner.seed_endpoint_trust(endpoint).await
    }
    async fn bootstrap_addresses(&self) -> Result<Vec<BootstrapAddress>, TransportError> {
        self.answering()?;
        self.inner.bootstrap_addresses().await
    }
    async fn add_bootstrap_address(
        &self,
        address: String,
    ) -> Result<AddressChange, TransportError> {
        self.answering()?;
        self.inner.add_bootstrap_address(address).await
    }
    async fn add_bootstrap_addresses(
        &self,
        addresses: Vec<String>,
    ) -> Result<AddressesChange, TransportError> {
        self.answering()?;
        self.inner.add_bootstrap_addresses(addresses).await
    }
    async fn remove_bootstrap_address(
        &self,
        address: String,
    ) -> Result<AddressChange, TransportError> {
        self.answering()?;
        self.inner.remove_bootstrap_address(address).await
    }
    async fn own_addresses(&self) -> Result<OwnAddresses, TransportError> {
        self.answering()?;
        self.inner.own_addresses().await
    }
    async fn revoke_endpoint(&self, endpoint: EndpointId) -> Result<(), TransportError> {
        self.inner.revoke_endpoint(endpoint).await
    }
    async fn set_endpoint_enabled(
        &self,
        endpoint: EndpointId,
        enabled: bool,
    ) -> Result<Option<Generation>, TransportError> {
        self.answering()?;
        self.inner.set_endpoint_enabled(endpoint, enabled).await
    }
    async fn set_default_endpoint(
        &self,
        endpoint: Option<EndpointId>,
    ) -> Result<(), TransportError> {
        self.answering()?;
        self.inner.set_default_endpoint(endpoint).await
    }
    async fn set_endpoint_advertise(
        &self,
        endpoint: EndpointId,
        advertise: bool,
    ) -> Result<(), TransportError> {
        self.answering()?;
        self.inner.set_endpoint_advertise(endpoint, advertise).await
    }
    async fn trust(&self) -> Result<TrustAdminView, TransportError> {
        self.inner.trust().await
    }
    async fn set_trust(
        &self,
        peer: TransportIdentity,
        allowed: bool,
    ) -> Result<TrustChange, TransportError> {
        self.inner.set_trust(peer, allowed).await
    }
    async fn shutdown(&self, grace: Duration) -> Result<(), TransportError> {
        self.inner.shutdown(grace).await
    }
    async fn close(mut self) -> Result<(), TransportError> {
        self.closed = true;
        let this = self.count.closes.fetch_add(1, Ordering::SeqCst);
        let hold = self.count.hold_close.lock().unwrap().clone();
        if let Some(hold) = hold.filter(|_| this >= self.count.hold_from.load(Ordering::SeqCst)) {
            hold.notified().await;
            return Err(TransportError::Timeout);
        }
        let late = *self.count.close_late.lock().unwrap();
        if let Some(late) = late {
            tokio::time::sleep(late).await;
        }
        Ok(())
    }
}

/// The budget's close wait where the test is not about it: this fake's
/// daemon stops counting a connection when its port is dropped (`Port`'s
/// drop), so nothing is counted after a drop.
const NO_CLOSE_WAIT: Duration = Duration::ZERO;

/// The close wait of the tests about it: long enough to tell from at
/// once, short enough to wait out.
const CLOSE_WAIT: Duration = Duration::from_millis(300);

/// How long an open that must get the slot after the close wait is
/// given: far past it, so a slot never given back fails the test rather
/// than hanging it.
const GIVEN_BACK_WITHIN: Duration = Duration::from_secs(5);

fn node() -> FakeNode {
    let config = || FakeConfig {
        peer: ProfileIdentity::generate()
            .transport_identity()
            .expect("peer id"),
        endpoints: vec![FakeEndpoint::open(human(), false)],
        default_endpoint: Some(human()),
        queue_bound: 16,
    };
    FakeNetwork::pair(config(), config()).0
}

fn counting() -> Counting {
    Counting {
        node: node(),
        count: Arc::default(),
    }
}

fn endpoints() -> BTreeSet<AdminCapability> {
    BTreeSet::from([AdminCapability::Endpoints])
}

fn status() -> BTreeSet<AdminCapability> {
    BTreeSet::from([AdminCapability::Status])
}

type Open = std::pin::Pin<
    Box<
        dyn Future<Output = Result<<AdminBudget<Counting> as AdminBinding>::Admin, TransportError>>
            + Send,
    >,
>;

fn open(budget: &AdminBudget<Counting>, capabilities: BTreeSet<AdminCapability>) -> Open {
    let budget = budget.clone();
    Box::pin(async move { budget.admin(capabilities).await })
}

/// The budget is one less than the profile's limit from three up, the
/// limit itself at one and two, never below one, and three with no value
/// known. Mutations: `limit - 1` at every limit (one and two read 0 and
/// 1, then 1 by the floor); the floor removed (zero reads 0); the
/// unknown value changed (it reads it).
#[test]
fn the_budget_follows_the_profiles_limit() {
    let table = [
        (Some(0), 1),
        (Some(1), 1),
        (Some(2), 2),
        (Some(3), 2),
        (Some(4), 3),
        (Some(16), 15),
        (None, 3),
    ];
    for (limit, budget) in table {
        assert_eq!(budget_for(limit), budget, "{limit:?}");
    }
    assert_eq!(BUDGET_WHEN_UNKNOWN, 3);
    assert_eq!(
        AdminBudget::new(counting(), 0, NO_CLOSE_WAIT).budget(),
        1,
        "never below one"
    );
}

/// A held port's close awaits the close of the port it holds and answers
/// what that close answered, and its slot is given back only after: while
/// the held port's close runs, an open waits for the one slot. A
/// transient port's close answers `Ok` and closes nothing once its first
/// read took the opening's connection, and closes that connection when
/// no read has. Mutations: the trait's default close (`Ok` at once, the
/// held port's close never asked); a transient port's close closing
/// nothing whatever it holds (the unread one's count falls short).
#[tokio::test]
async fn a_held_ports_close_awaits_the_port_it_holds() {
    let daemon = counting();
    let release = Arc::new(tokio::sync::Notify::new());
    *daemon.count.hold_close.lock().unwrap() = Some(Arc::clone(&release));
    let budget = AdminBudget::new(daemon.clone(), 1, NO_CLOSE_WAIT);
    let port = budget.admin(endpoints()).await.expect("opened");
    let mut closing = Box::pin(port.close());
    assert!(
        closing.as_mut().now_or_never().is_none(),
        "waits on the held port's close"
    );
    assert_eq!(daemon.count.closes.load(Ordering::SeqCst), 1);
    let mut next = open(&budget, endpoints());
    assert!(
        next.as_mut().now_or_never().is_none(),
        "the slot is held while the close runs"
    );
    release.notify_one();
    assert_eq!(closing.await, Err(TransportError::Timeout));
    let held = next.await.expect("the slot, given back after the close");
    drop(held);

    *daemon.count.hold_close.lock().unwrap() = None;
    let budget = AdminBudget::new(daemon.clone(), 2, NO_CLOSE_WAIT);
    let standing = budget.admin(status()).await.expect("the standing port");
    let transient = budget.admin(status()).await.expect("a transient port");
    transient.status().await.expect("its first read");
    let before = daemon.count.closes.load(Ordering::SeqCst);
    assert_eq!(transient.close().await, Ok(()));
    assert_eq!(
        daemon.count.closes.load(Ordering::SeqCst),
        before,
        "a transient port closes nothing after its first read"
    );
    let unread = budget.admin(status()).await.expect("a transient port");
    let before = daemon.count.closes.load(Ordering::SeqCst);
    assert_eq!(unread.close().await, Ok(()));
    assert_eq!(
        daemon.count.closes.load(Ordering::SeqCst),
        before + 1,
        "one closed before any read closes the opening's connection"
    );
    assert_eq!(
        standing.close().await,
        Ok(()),
        "the control: a held one does"
    );
    assert_eq!(daemon.count.closes.load(Ordering::SeqCst), before + 2);
}

/// Many opens at once, each holding its port across several polls: no
/// more ports are ever open at once than the budget, the budget is used
/// in full, and every open is answered. Mutation: a free slot taken
/// without counting it down (the peak passes three).
#[tokio::test]
async fn never_more_ports_open_at_once_than_the_budget() {
    let daemon = counting();
    let budget = AdminBudget::new(daemon.clone(), 3, NO_CLOSE_WAIT);
    let calls = (0..24).map(|_| {
        let budget = budget.clone();
        async move {
            let port = budget.admin(endpoints()).await.expect("opened");
            for _ in 0..3 {
                tokio::task::yield_now().await;
            }
            drop(port);
        }
    });
    futures::future::join_all(calls).await;
    assert_eq!(daemon.opened(), 24, "every open answered");
    assert_eq!(daemon.peak(), 3, "the budget, in full and no more");
    assert_eq!(daemon.live(), 0);
}

/// With every slot held, opens wait in the order they asked, whatever
/// order they are polled in afterwards: a slot given back goes to the
/// oldest. Mutation: a release handing its slot to the newest waiter
/// (C opens first).
#[test]
fn slots_are_handed_out_in_the_order_asked() {
    let daemon = counting();
    let budget = AdminBudget::new(daemon.clone(), 1, NO_CLOSE_WAIT);
    let first = open(&budget, endpoints())
        .now_or_never()
        .expect("a free slot")
        .expect("opened");
    let mut a = open(&budget, endpoints());
    let mut b = open(&budget, endpoints());
    let mut c = open(&budget, endpoints());
    for waiter in [&mut a, &mut b, &mut c] {
        assert!(waiter.as_mut().now_or_never().is_none(), "waits");
    }
    assert_eq!(daemon.opened(), 1, "a waiter sends nothing");
    drop(first);
    assert!(c.as_mut().now_or_never().is_none(), "C is not the oldest");
    assert!(b.as_mut().now_or_never().is_none(), "B is not the oldest");
    let a_port = a
        .as_mut()
        .now_or_never()
        .expect("A's turn")
        .expect("opened");
    drop(a_port);
    assert!(c.as_mut().now_or_never().is_none(), "C is behind B");
    let b_port = b
        .as_mut()
        .now_or_never()
        .expect("B's turn")
        .expect("opened");
    drop(b_port);
    let _c_port = c
        .as_mut()
        .now_or_never()
        .expect("C's turn")
        .expect("opened");
    assert_eq!(daemon.opened(), 4);
}

/// A waiter its caller drops at its bound leaves the queue and has sent
/// nothing: the next waiter takes the slot it would have, and no open of
/// the dropped one ever reaches the daemon. Mutation: the drop leaves its
/// entry queued (the slot goes to the dropped ticket; B waits forever).
#[test]
fn a_dropped_waiter_leaves_the_queue_and_opens_nothing() {
    let daemon = counting();
    let budget = AdminBudget::new(daemon.clone(), 1, NO_CLOSE_WAIT);
    let held = open(&budget, endpoints())
        .now_or_never()
        .expect("a free slot")
        .expect("opened");
    let mut a = open(&budget, BTreeSet::from([AdminCapability::Trust]));
    let mut b = open(&budget, endpoints());
    assert!(a.as_mut().now_or_never().is_none());
    assert!(b.as_mut().now_or_never().is_none());
    drop(a);
    drop(held);
    let _b = b
        .as_mut()
        .now_or_never()
        .expect("B's turn")
        .expect("opened");
    assert_eq!(daemon.opened(), 2);
    assert!(
        !daemon
            .asked()
            .contains(&BTreeSet::from([AdminCapability::Trust])),
        "the dropped waiter's open never reached the daemon"
    );
}

/// A slot handed to a waiter that is dropped before it took it goes on
/// to the next waiter. Mutation: the dropped holder of a handed slot
/// leaves without giving it on (B waits forever).
#[test]
fn a_slot_handed_to_a_dropped_waiter_goes_to_the_next() {
    let daemon = counting();
    let budget = AdminBudget::new(daemon.clone(), 1, NO_CLOSE_WAIT);
    let held = open(&budget, endpoints())
        .now_or_never()
        .expect("a free slot")
        .expect("opened");
    let mut a = open(&budget, endpoints());
    let mut b = open(&budget, endpoints());
    assert!(a.as_mut().now_or_never().is_none());
    assert!(b.as_mut().now_or_never().is_none());
    drop(held);
    drop(a);
    let _b = b
        .as_mut()
        .now_or_never()
        .expect("B's turn")
        .expect("opened");
    assert_eq!(daemon.opened(), 2);
}

/// An open the daemon refuses gives its slot back: the next open goes at
/// once. Mutation: the slot forgotten on the error (the next open waits).
#[test]
fn a_failed_open_gives_its_slot_back() {
    let daemon = counting();
    let budget = AdminBudget::new(daemon.clone(), 1, NO_CLOSE_WAIT);
    daemon.count.fail_next.store(true, Ordering::SeqCst);
    let refused = open(&budget, endpoints()).now_or_never().expect("answered");
    assert!(matches!(refused, Err(TransportError::BackendUnavailable)));
    let _port = open(&budget, endpoints())
        .now_or_never()
        .expect("the slot is free again")
        .expect("opened");
}

/// At a budget of one the status port holds no slot between reads: its
/// opening keeps its connection for the first read, which asks on it and
/// closes it; then another call opens meanwhile, and a later read waits
/// for that call's slot, then opens, asks and closes. Mutation: a status
/// port allowed to stand at a budget of one (the other call waits, and a
/// connection stays open).
#[test]
fn at_one_the_status_port_holds_no_slot_between_reads() {
    let daemon = counting();
    let budget = AdminBudget::new(daemon.clone(), 1, NO_CLOSE_WAIT);
    let reader = open(&budget, status())
        .now_or_never()
        .expect("a free slot")
        .expect("opened");
    assert_eq!(reader.port().capabilities(), &status(), "its own identity");
    assert_eq!(daemon.live(), 1, "the opening's connection kept for a read");
    reader
        .status()
        .now_or_never()
        .expect("asked on the kept connection, no slot waited for")
        .expect("answered");
    assert_eq!(daemon.opened(), 1, "the first read opened nothing");
    assert_eq!(daemon.live(), 0, "no connection held between reads");
    let other = open(&budget, endpoints())
        .now_or_never()
        .expect("the slot is free")
        .expect("opened");
    let mut read = Box::pin(reader.status());
    assert!(read.as_mut().now_or_never().is_none(), "waits for the slot");
    drop(other);
    read.as_mut()
        .now_or_never()
        .expect("its turn")
        .expect("answered");
    assert_eq!(daemon.live(), 0, "closed with the answer");
    let _again = open(&budget, endpoints())
        .now_or_never()
        .expect("the slot is free after the read")
        .expect("opened");
    // A transient port holds `admin.status` alone, as the daemon's would.
    assert!(matches!(
        reader.leases().now_or_never().expect("answered"),
        Err(TransportError::CapabilityDenied)
    ));
}

/// From a budget of two, one status port stands, holding its slot and
/// its connection between reads; a second status-only port, while the
/// first stands, reads transiently; once the first is dropped, the next
/// status port stands again. Mutations: the standing mark never taken (a
/// second standing port holds a second slot); the mark never cleared (no
/// port stands after the first).
#[test]
fn one_status_port_stands_and_a_second_reads_transiently() {
    let daemon = counting();
    let budget = AdminBudget::new(daemon.clone(), 2, NO_CLOSE_WAIT);
    let standing = open(&budget, status())
        .now_or_never()
        .expect("a free slot")
        .expect("opened");
    assert_eq!(daemon.live(), 1, "the standing connection is held");
    let second = open(&budget, status())
        .now_or_never()
        .expect("a free slot")
        .expect("opened");
    assert_eq!(daemon.live(), 2, "the second's opening kept for its read");
    second
        .status()
        .now_or_never()
        .expect("asked on the kept connection")
        .expect("answered");
    assert_eq!(daemon.live(), 1, "the second holds none between reads");
    let other = open(&budget, endpoints())
        .now_or_never()
        .expect("the last slot is the others'")
        .expect("opened");
    assert_eq!(daemon.live(), 2);
    drop(other);
    second
        .status()
        .now_or_never()
        .expect("a free slot")
        .expect("answered");
    assert_eq!(daemon.live(), 1, "the second read closed with its answer");
    drop(standing);
    assert_eq!(daemon.live(), 0);
    let next = open(&budget, status())
        .now_or_never()
        .expect("a free slot")
        .expect("opened");
    next.status()
        .now_or_never()
        .expect("answered")
        .expect("answered");
    assert_eq!(daemon.live(), 1, "the next stands once the first is gone");
}

/// The facade's own status reader at a budget of one: it reads status,
/// and between reads holds no connection, so another call of the same
/// client opens at once, however long the budget's close wait: each
/// read's connection was closed, not dropped. Mutations: as above, a
/// status port allowed to stand at one (a connection held between
/// reads); a transient connection dropped rather than closed (its slot
/// held for the close wait, so the other call waits).
#[tokio::test]
async fn the_clients_status_reader_at_one_holds_no_connection_between_reads() {
    let daemon = counting();
    let budget = AdminBudget::new(daemon.clone(), 1, Duration::from_secs(600));
    let mut client = TransportClient::new(
        daemon.node.clone(),
        budget.clone(),
        HumanStore::open_in_memory(&human(), StoreOptions::default()).expect("store"),
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![human()],
            channels: Vec::new(),
            max_payload_bytes: 49_152,
        },
        Box::new(|| 1_786_600_000_000),
        0,
    )
    .expect("an empty store");
    let mut now = 0;
    while client.connectivity() == Connectivity::Unknown {
        client.tick(now).await;
        now += 100;
        assert!(now < 10_000, "status read");
    }
    while client.next_event().is_some() {}
    assert!(
        daemon.asked().contains(&status()),
        "the premise: status was read"
    );
    assert_eq!(daemon.live(), 0, "no connection held between reads");
    let _port = open(&budget, endpoints())
        .now_or_never()
        .expect("the slot is free")
        .expect("opened");
}

/// The next open of `budget` (of one) waits while the close wait from
/// `since` runs, and gets the slot once it is out: not before `since` +
/// [`CLOSE_WAIT`], and well within [`GIVEN_BACK_WITHIN`]. `since` is
/// taken just before the drop or the close it stands for, so the wait
/// measured from it is never longer than the budget's.
async fn slot_given_back_after_the_close_wait(budget: &AdminBudget<Counting>, since: Instant) {
    let mut next = open(budget, endpoints());
    assert!(
        next.as_mut().now_or_never().is_none(),
        "the slot is held while the connection may be counted"
    );
    let port = tokio::time::timeout(GIVEN_BACK_WITHIN, next)
        .await
        .expect("the slot, given back after the close wait")
        .expect("opened");
    let waited = since.elapsed();
    assert!(waited >= CLOSE_WAIT, "given back after {waited:?}");
    drop(port);
}

/// A close dropped before the port it holds answered -- its caller's
/// bound ran out -- leaves a connection the daemon may still count: the
/// slot is given back no sooner than the close wait after the close
/// began, and is given back then, whether the held close would never
/// have answered or would have answered later than the wait. Mutation:
/// `Closing`'s drop giving the place back at once (the next open gets
/// the slot at once).
#[tokio::test]
async fn a_close_dropped_midway_holds_its_slot_for_the_close_wait() {
    let daemon = counting();
    let never = Arc::new(tokio::sync::Notify::new());
    *daemon.count.hold_close.lock().unwrap() = Some(Arc::clone(&never));
    let budget = AdminBudget::new(daemon.clone(), 1, CLOSE_WAIT);
    let port = budget.admin(endpoints()).await.expect("opened");
    let began = Instant::now();
    let mut closing = Box::pin(port.close());
    assert!(closing.as_mut().now_or_never().is_none(), "never answers");
    drop(closing);
    slot_given_back_after_the_close_wait(&budget, began).await;

    *daemon.count.hold_close.lock().unwrap() = None;
    *daemon.count.close_late.lock().unwrap() = Some(CLOSE_WAIT * 4);
    let port = budget.admin(endpoints()).await.expect("opened");
    let began = Instant::now();
    let mut closing = Box::pin(port.close());
    assert!(closing.as_mut().now_or_never().is_none(), "answers late");
    drop(closing);
    slot_given_back_after_the_close_wait(&budget, began).await;
    assert!(
        began.elapsed() < CLOSE_WAIT * 4,
        "the slot followed the wait, not the late close"
    );
}

/// A port dropped without its close -- held across a caller's turns and
/// dropped at its bound -- leaves a connection the daemon may count
/// until it reads the end of the stream: its slot is given back no
/// sooner than the close wait after the drop, and is given back then.
/// The standing status port's mark is kept as long: a status port
/// opened in the wait reads transiently, and one opened after it stands.
/// Mutation: `Held`'s drop giving the place back at once (the next open
/// gets the slot at once; the status port opened in the wait stands).
#[tokio::test]
async fn a_port_dropped_unclosed_holds_its_slot_for_the_close_wait() {
    let daemon = counting();
    let budget = AdminBudget::new(daemon.clone(), 1, CLOSE_WAIT);
    let port = budget.admin(endpoints()).await.expect("opened");
    let dropped = Instant::now();
    drop(port);
    slot_given_back_after_the_close_wait(&budget, dropped).await;

    let budget = AdminBudget::new(daemon.clone(), 2, CLOSE_WAIT);
    let standing = budget.admin(status()).await.expect("the standing port");
    assert_eq!(daemon.live(), 1, "the premise: it stands");
    let dropped = Instant::now();
    drop(standing);
    let during = budget.admin(status()).await.expect("opened in the wait");
    during.status().await.expect("its first read");
    assert!(dropped.elapsed() < CLOSE_WAIT, "the premise: in the wait");
    assert_eq!(daemon.live(), 0, "the mark is kept: this one is transient");
    drop(during);
    tokio::time::sleep(CLOSE_WAIT * 2).await;
    let after = budget.admin(status()).await.expect("opened after the wait");
    after.status().await.expect("its first read");
    assert_eq!(daemon.live(), 1, "the mark given back with the slot");
    assert_eq!(after.close().await, Ok(()));
}

/// A close that answered gives the slot back at once, whatever it
/// answered -- `Ok`, or the port's own `Timeout` -- however long the
/// close wait: the close is what the wait stands in for. Mutation: a
/// completed close giving its place back after the close wait (the next
/// open waits).
#[tokio::test]
async fn a_completed_close_gives_the_slot_back_at_once() {
    let daemon = counting();
    let budget = AdminBudget::new(daemon.clone(), 1, Duration::from_secs(600));
    let port = budget.admin(endpoints()).await.expect("opened");
    assert_eq!(port.close().await, Ok(()));
    let port = open(&budget, endpoints())
        .now_or_never()
        .expect("the slot is free at once after Ok")
        .expect("opened");

    let release = Arc::new(tokio::sync::Notify::new());
    *daemon.count.hold_close.lock().unwrap() = Some(Arc::clone(&release));
    let mut closing = Box::pin(port.close());
    assert!(closing.as_mut().now_or_never().is_none());
    release.notify_one();
    assert_eq!(closing.await, Err(TransportError::Timeout));
    let _port = open(&budget, endpoints())
        .now_or_never()
        .expect("the slot is free at once after an error")
        .expect("opened");
}

/// A transient status port closes every connection it opens -- the one
/// its opening opens to answer its identity, which its first read asks
/// on, and each later read's -- and, the close answered, gives the slot
/// back at once, however long the close wait. One dropped before any
/// read drops the opening's connection, its slot kept for the close
/// wait. Mutations: the first read's port dropped rather than closed;
/// a later read's port dropped rather than closed (in both, the close
/// count falls short and the next open waits out the close wait).
#[tokio::test]
async fn a_transient_port_closes_what_it_opens() {
    let daemon = counting();
    let budget = AdminBudget::new(daemon.clone(), 1, Duration::from_secs(600));
    let reader = budget.admin(status()).await.expect("opened");
    assert_eq!(daemon.opened(), 1);
    assert_eq!(daemon.count.closes.load(Ordering::SeqCst), 0);
    reader.status().await.expect("answered");
    assert_eq!(daemon.opened(), 1, "the first read asks on the opening's");
    assert_eq!(
        daemon.count.closes.load(Ordering::SeqCst),
        1,
        "the opening's connection closed with the first read"
    );
    let other = open(&budget, endpoints())
        .now_or_never()
        .expect("the slot is free at once")
        .expect("opened");
    assert_eq!(other.close().await, Ok(()));
    reader.status().await.expect("answered");
    assert_eq!(daemon.opened(), 3);
    assert_eq!(
        daemon.count.closes.load(Ordering::SeqCst),
        3,
        "the later read's connection closed"
    );
    let other = open(&budget, endpoints())
        .now_or_never()
        .expect("the slot is free at once after the read")
        .expect("opened");
    assert_eq!(other.close().await, Ok(()));

    let unread = budget.admin(status()).await.expect("opened");
    drop(unread);
    assert!(
        open(&budget, endpoints()).now_or_never().is_none(),
        "dropped before any read: its slot kept for the close wait"
    );
}

/// The budget's own closes are not waited for: a transient status port's
/// first read asks on the opening's connection and answers as soon as
/// the daemon has, against a daemon that never ends a closed stream, and
/// the slot stays with the parked close -- not lent while its connection
/// is open. The facade's status reader at a budget of one, whose first
/// read's close never answers, reads connectivity inside its bound.
/// Mutations: the opening's close parked and the first read opening a
/// connection of its own (it waits for the parked close's slot, and
/// connectivity stays unknown); the read's close awaited in line (the
/// read never answers); the parked close's slot given back at once (the
/// waiter opens).
#[tokio::test]
async fn a_transient_status_read_answers_before_its_close_does() {
    let daemon = counting();
    let never = Arc::new(tokio::sync::Notify::new());
    *daemon.count.hold_close.lock().unwrap() = Some(Arc::clone(&never));
    let budget = AdminBudget::new(daemon.clone(), 1, Duration::from_secs(600));
    let reader = open(&budget, status())
        .now_or_never()
        .expect("a free slot")
        .expect("opened");
    reader
        .status()
        .now_or_never()
        .expect("answered with its close parked")
        .expect("answered");
    assert_eq!(
        daemon.count.closes.load(Ordering::SeqCst),
        1,
        "its close asked"
    );
    assert_eq!(
        daemon.live(),
        1,
        "the premise: its connection is still open"
    );
    let mut other = open(&budget, endpoints());
    assert!(
        other.as_mut().now_or_never().is_none(),
        "the slot stays with the parked close"
    );
    drop((other, reader));

    let daemon = counting();
    *daemon.count.hold_close.lock().unwrap() = Some(Arc::clone(&never));
    // Closes in order: the advertise assertion's, then the first read's
    // on the opening's connection -- held from there on.
    daemon.count.hold_from.store(1, Ordering::SeqCst);
    let budget = AdminBudget::new(daemon.clone(), 1, Duration::from_secs(600));
    let mut client = TransportClient::new(
        daemon.node.clone(),
        budget,
        HumanStore::open_in_memory(&human(), StoreOptions::default()).expect("store"),
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![human()],
            channels: Vec::new(),
            max_payload_bytes: 49_152,
        },
        Box::new(|| 1_786_600_000_000),
        0,
    )
    .expect("an empty store");
    let mut now = 0;
    while client.connectivity() == Connectivity::Unknown {
        client.tick(now).await;
        now += 100;
        assert!(now < STATUS_WAIT_MS, "status read inside its bound");
    }
    assert!(
        daemon.asked().contains(&endpoints()),
        "the premise: the assertion's close came first"
    );
    assert_eq!(
        daemon.count.closes.load(Ordering::SeqCst),
        2,
        "the premise: the read's close was asked, and never answers"
    );
}

/// A waiter queued while a transient read holds the slot is woken when
/// the read parks its close, polls that close with its own waker, does
/// not get the slot while the close has not answered, and gets it when
/// the close answers -- under an executor that runs each only when woken.
/// Mutations: `Acquire` not driving the parked closes; parking not
/// waking the waiters; the parked close's slot given back at once (in
/// the first two the waiter is never woken, in the third it opens early).
#[tokio::test]
async fn a_waiter_behind_a_parked_close_gets_the_slot_when_it_answers() {
    let daemon = counting();
    let budget = AdminBudget::new(daemon.clone(), 1, Duration::from_secs(600));
    let reader = budget.admin(status()).await.expect("opened");
    let answer = Arc::new(tokio::sync::Notify::new());
    let close = Arc::new(tokio::sync::Notify::new());
    *daemon.count.hold_status.lock().unwrap() = Some(Arc::clone(&answer));
    *daemon.count.hold_close.lock().unwrap() = Some(Arc::clone(&close));
    let read = tokio::spawn(async move { reader.status().await.is_ok() });
    for _ in 0..4 {
        tokio::task::yield_now().await;
    }
    let waiter = {
        let budget = budget.clone();
        tokio::spawn(async move { budget.admin(endpoints()).await.is_ok() })
    };
    for _ in 0..4 {
        tokio::task::yield_now().await;
    }
    assert!(
        !waiter.is_finished(),
        "the premise: it waits behind the read"
    );
    answer.notify_one();
    let read = tokio::time::timeout(GIVEN_BACK_WITHIN, read)
        .await
        .expect("the read answers with its close parked")
        .expect("joined");
    assert!(read, "the status it read");
    for _ in 0..4 {
        tokio::task::yield_now().await;
    }
    assert!(!waiter.is_finished(), "no slot while the parked close runs");
    close.notify_one();
    let opened = tokio::time::timeout(GIVEN_BACK_WITHIN, waiter)
        .await
        .expect("woken when the parked close answered")
        .expect("joined");
    assert!(opened);
}

// Every caller closes the connection it opened.
//
// Over the counted daemon without a budget: whatever a call answers --
// the daemon's answer, or `BackendUnavailable` while it fails calls --
// every connection it opened is closed, none dropped unclosed. A port
// dropped instead keeps its budget slot for the close wait
// (`a_port_dropped_unclosed_holds_its_slot_for_the_close_wait`), so a
// caller that dropped would lend its slot late, not early.

/// How the daemon's connections have ended so far: opened, closed, and
/// dropped unclosed.
fn ends(daemon: &Counting) -> (usize, usize, usize) {
    (
        daemon.opened(),
        daemon.count.closes.load(Ordering::SeqCst),
        daemon.count.unclosed.load(Ordering::SeqCst),
    )
}

/// Since `before`, at least one connection opened, each one opened was
/// closed, and none was dropped unclosed.
fn closed_every_one(daemon: &Counting, before: (usize, usize, usize), what: &str) {
    let (opened, closed, unclosed) = ends(daemon);
    assert!(opened > before.0, "{what}: the premise, it opened one");
    assert_eq!(
        closed - before.1,
        opened - before.0,
        "{what}: each connection it opened closed"
    );
    assert_eq!(unclosed, before.2, "{what}: none dropped unclosed");
}

/// The identity acts' calls (`admin_call.rs`: the endpoint list, the
/// default's change, an endpoint turned on or off; `identity_add.rs`: the
/// add form's seed) close their connection, answered or failed.
/// Mutations: `Keep::closing` dropping its port rather than closing it;
/// `SeedAsk`'s call dropping its port rather than `keep.closing` it
/// (each: a connection dropped unclosed).
#[test]
fn the_identity_acts_calls_close_their_connection_answered_or_failed() {
    let daemon = counting();
    let binding = Arc::new(daemon.clone());
    for fail in [false, true] {
        daemon.count.fail_calls.store(fail, Ordering::SeqCst);
        let before = ends(&daemon);
        assert!(EndpointsRead::new(&binding, 0).poll(0).is_some());
        closed_every_one(&daemon, before, &format!("list, failing {fail}"));
        let before = ends(&daemon);
        assert!(
            DefaultChange::new(Arc::clone(&binding), human(), 0)
                .poll(0)
                .is_some()
        );
        closed_every_one(&daemon, before, &format!("default, failing {fail}"));
        let before = ends(&daemon);
        assert!(
            EnabledChange::new(Arc::clone(&binding), human(), true, 0)
                .poll(0)
                .is_some()
        );
        closed_every_one(&daemon, before, &format!("enabled, failing {fail}"));
        let before = ends(&daemon);
        assert_eq!(
            SeedAsk::new(&binding, &FirstSeed::new(human()), 0).poll(0),
            Some(!fail)
        );
        closed_every_one(&daemon, before, &format!("seed, failing {fail}"));
    }
}

fn client_over(daemon: &Counting) -> TransportClient<FakeNode, Counting> {
    TransportClient::new(
        daemon.node.clone(),
        daemon.clone(),
        HumanStore::open_in_memory(&human(), StoreOptions::default()).expect("store"),
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![human()],
            channels: Vec::new(),
            max_payload_bytes: 49_152,
        },
        Box::new(|| 1_786_600_000_000),
        0,
    )
    .expect("an empty store")
}

fn stranger() -> TransportIdentity {
    ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id")
}

const ADDRESS: &str = "/ip4/203.0.113.7/tcp/4001";
const ANOTHER: &str = "/ip4/203.0.113.8/tcp/4001";

/// The facade's awaited admin calls -- the address list, the own
/// addresses, an address added, several added, one removed, the trust
/// read and its change -- close their connection, answered or failed.
/// Mutation: each call's `closed` (or the trust port's close) taken out
/// (a connection dropped unclosed).
#[tokio::test]
async fn the_facades_admin_calls_close_their_connection_answered_or_failed() {
    let daemon = counting();
    let client = client_over(&daemon);
    for fail in [false, true] {
        daemon.count.fail_calls.store(fail, Ordering::SeqCst);
        let before = ends(&daemon);
        assert_eq!(client.addresses().await.is_ok(), !fail);
        closed_every_one(&daemon, before, &format!("addresses, failing {fail}"));
        let before = ends(&daemon);
        assert_eq!(client.own_addresses().await.is_ok(), !fail);
        closed_every_one(&daemon, before, &format!("own, failing {fail}"));
        let before = ends(&daemon);
        let _ = client.add_address(ADDRESS.to_owned()).await;
        closed_every_one(&daemon, before, &format!("add one, failing {fail}"));
        let before = ends(&daemon);
        let _ = client
            .add_addresses(vec![ADDRESS.to_owned(), ANOTHER.to_owned()])
            .await;
        closed_every_one(&daemon, before, &format!("add two, failing {fail}"));
        let before = ends(&daemon);
        let _ = client.remove_address(ADDRESS.to_owned()).await;
        closed_every_one(&daemon, before, &format!("remove, failing {fail}"));
        let before = ends(&daemon);
        assert_eq!(client.identity_trust().await.is_ok(), !fail);
        closed_every_one(&daemon, before, &format!("trust, failing {fail}"));
        let before = ends(&daemon);
        assert_eq!(
            client.set_identity_trust(stranger(), true).await.is_ok(),
            !fail
        );
        closed_every_one(&daemon, before, &format!("trust set, failing {fail}"));
    }
}

/// The facade's status reader and its final close: a read that failed
/// closes the connection it asked on before the next read opens anew,
/// and the final close closes the standing connection it holds; the
/// advertise assertion before the lease closes its own. Over the run,
/// every connection opened is closed, none dropped unclosed. Mutations:
/// the failed read handing its connection back unclosed (dropped by the
/// tick); `close_finally` dropping the standing connection; the
/// assertion dropping its port rather than `keep.closing` it (each: a
/// connection dropped unclosed).
#[tokio::test]
async fn the_status_reader_and_the_final_close_close_their_connection() {
    let daemon = counting();
    let mut client = client_over(&daemon);
    let mut now = 0;
    while client.connectivity() == Connectivity::Unknown {
        client.tick(now).await;
        now += 100;
        assert!(now < 10_000, "status read");
    }
    assert!(
        daemon.asked().contains(&endpoints()),
        "the premise: the advertise assertion was made"
    );
    assert_eq!(daemon.live(), 1, "the premise: a status connection stands");
    daemon.count.fail_calls.store(true, Ordering::SeqCst);
    let before = ends(&daemon);
    while client.connectivity() != Connectivity::Unknown {
        client.tick(now).await;
        now += 100;
        assert!(now < 60_000, "a failed status read");
    }
    let (_, closed, unclosed) = ends(&daemon);
    assert!(closed > before.1, "the failed read closed its connection");
    assert_eq!(unclosed, before.2, "none dropped unclosed");
    assert_eq!(daemon.live(), 0, "no status connection is held");
    daemon.count.fail_calls.store(false, Ordering::SeqCst);
    while client.connectivity() == Connectivity::Unknown {
        client.tick(now).await;
        now += 100;
        assert!(now < 120_000, "status read again");
    }
    assert_eq!(daemon.live(), 1, "the premise: a status connection stands");
    client.close().await;
    let (opened, closed, unclosed) = ends(&daemon);
    assert_eq!(daemon.live(), 0, "the final close closed it");
    assert_eq!(closed, opened, "every connection opened was closed");
    assert_eq!(unclosed, 0, "none dropped unclosed");
}

/// The settings acts, owned and polled, close their connection,
/// answered or failed, in the stage that answers. Mutations: each stage's
/// close taken out (a connection dropped unclosed).
#[test]
fn the_settings_acts_close_their_connection_answered_or_failed() {
    let daemon = counting();
    let client = client_over(&daemon);
    for fail in [false, true] {
        daemon.count.fail_calls.store(fail, Ordering::SeqCst);
        let before = ends(&daemon);
        assert!(client.start_addresses(0).poll(0).is_some());
        closed_every_one(&daemon, before, &format!("addresses, failing {fail}"));
        let before = ends(&daemon);
        assert!(client.start_own_addresses(0).poll(0).is_some());
        closed_every_one(&daemon, before, &format!("own, failing {fail}"));
        for lines in [
            vec![ADDRESS.to_owned()],
            vec![ADDRESS.to_owned(), ANOTHER.to_owned()],
        ] {
            let before = ends(&daemon);
            assert!(client.start_add_addresses(lines, 0).poll(0).is_some());
            closed_every_one(&daemon, before, &format!("add, failing {fail}"));
        }
        let before = ends(&daemon);
        assert!(
            client
                .start_remove_address(ADDRESS.to_owned(), 0)
                .poll(0)
                .is_some()
        );
        closed_every_one(&daemon, before, &format!("remove, failing {fail}"));
        let before = ends(&daemon);
        let mut read = client.start_identity_trust(0);
        assert_eq!(
            client.poll_identity_trust(&mut read, 0).map(|r| r.is_ok()),
            Some(!fail)
        );
        closed_every_one(&daemon, before, &format!("trust, failing {fail}"));
        let before = ends(&daemon);
        let mut set = client.start_set_identity_trust(stranger(), true, 0);
        assert_eq!(
            client
                .poll_set_identity_trust(&mut set, 0)
                .map(|r| r.is_ok()),
            Some(!fail)
        );
        closed_every_one(&daemon, before, &format!("trust set, failing {fail}"));
    }
}

/// A Replace's trust copy and the read of the other identities close
/// their one connection, however the copy ends: copied with nothing to
/// write, copied after its last write, stopped by the old identity's
/// failed read, stopped by the new identity's failed read after the old
/// one's answered; and the read answered or failed. Mutations: the
/// plan's, the last write's or either failed read's close taken out; the
/// others' read's close taken out (a connection dropped unclosed).
#[test]
fn a_trust_copy_and_the_others_read_close_their_connection_however_they_end() {
    let config = |endpoints| FakeConfig {
        peer: ProfileIdentity::generate()
            .transport_identity()
            .expect("peer id"),
        endpoints,
        default_endpoint: Some(human()),
        queue_bound: 16,
    };
    let second = endpoint_id("second");
    let node = FakeNetwork::pair(
        config(vec![
            FakeEndpoint::open(human(), false),
            FakeEndpoint::open(second.clone(), false),
        ]),
        config(vec![FakeEndpoint::open(human(), false)]),
    )
    .0;
    let daemon = Counting {
        node,
        count: Arc::default(),
    };
    let binding = Arc::new(daemon.clone());

    let before = ends(&daemon);
    let copied = TrustCopy::new(&binding, human(), human(), None, 0).poll(0);
    assert_eq!(copied, Some(CopyEnd::Copied { copied: 0 }));
    closed_every_one(&daemon, before, "nothing to copy");

    let port = AdminBinding::admin(&daemon, BTreeSet::from([AdminCapability::Trust]))
        .now_or_never()
        .expect("answered")
        .expect("opened");
    for endpoint in [human(), second.clone()] {
        assert!(
            port.seed_endpoint_trust(endpoint)
                .now_or_never()
                .expect("answered")
                .is_ok()
        );
    }
    assert_eq!(
        port.set_endpoint_trust(human(), stranger(), true)
            .now_or_never()
            .expect("answered"),
        Ok(TrustChange::Set)
    );
    assert_eq!(port.close().now_or_never().expect("answered"), Ok(()));
    let before = ends(&daemon);
    let copied = TrustCopy::new(&binding, human(), second, None, 0).poll(0);
    assert_eq!(copied, Some(CopyEnd::Copied { copied: 1 }));
    closed_every_one(&daemon, before, "copied after its last write");

    daemon.count.fail_calls.store(true, Ordering::SeqCst);
    let before = ends(&daemon);
    let stopped = TrustCopy::new(&binding, human(), human(), None, 0).poll(0);
    assert!(
        matches!(stopped, Some(CopyEnd::Stopped { .. })),
        "{stopped:?}"
    );
    closed_every_one(&daemon, before, "stopped by a failed read");

    // The old identity's two reads answer, the new one's first fails.
    daemon.count.fail_calls.store(false, Ordering::SeqCst);
    daemon.count.calls.store(0, Ordering::SeqCst);
    *daemon.count.fail_from.lock().unwrap() = Some(2);
    let before = ends(&daemon);
    let stopped = TrustCopy::new(&binding, human(), human(), None, 0).poll(0);
    assert!(
        matches!(stopped, Some(CopyEnd::Stopped { .. })),
        "{stopped:?}"
    );
    assert_eq!(
        daemon.count.calls.load(Ordering::SeqCst),
        3,
        "the premise: the old identity read, the new one's read failed"
    );
    closed_every_one(&daemon, before, "stopped by the new identity's failed read");
    *daemon.count.fail_from.lock().unwrap() = None;

    for fail in [false, true] {
        daemon.count.fail_calls.store(fail, Ordering::SeqCst);
        let before = ends(&daemon);
        let read = ReadingOthers::new(&binding, vec![(human(), true)], None, 0).poll(0);
        assert_eq!(read.map(|r| r.is_some()), Some(!fail));
        closed_every_one(&daemon, before, &format!("others, failing {fail}"));
    }
}

/// A polled call the daemon answered, whose close never answers, is
/// waited for inside its bound and is its answer at the bound -- not no
/// answer: the answer is kept before the close is awaited. The endpoint
/// list, the add form's seed, the settings acts' address read and trust
/// change, a Replace's trust copy and the others' read. Mutation: `Call`
/// answering `NoAnswer` at the bound whatever it kept (each reads as no
/// answer).
#[tokio::test]
async fn a_call_answered_before_its_bound_whose_close_never_answers_is_its_answer() {
    let daemon = counting();
    let never = Arc::new(tokio::sync::Notify::new());
    *daemon.count.hold_close.lock().unwrap() = Some(Arc::clone(&never));
    let binding = Arc::new(daemon.clone());
    let client = client_over(&daemon);
    let bound = ADD_WAIT_MS;

    let mut read = EndpointsRead::new(&binding, 0);
    assert_eq!(read.poll(0), None, "closing: still waited for");
    assert_eq!(read.poll(bound - 1), None, "inside the bound");
    assert!(
        matches!(read.poll(bound), Some(Ok(views)) if !views.is_empty()),
        "the list it answered"
    );

    let mut seed = SeedAsk::new(&binding, &FirstSeed::new(human()), 0);
    assert_eq!(seed.poll(0), None);
    assert_eq!(seed.poll(bound), Some(true), "the seed it answered");

    let mut addresses = client.start_addresses(0);
    assert!(addresses.poll(0).is_none());
    assert!(
        matches!(addresses.poll(bound), Some(Ok(_))),
        "the address list it answered"
    );

    let mut set = client.start_set_identity_trust(stranger(), true, 0);
    assert!(client.poll_set_identity_trust(&mut set, 0).is_none());
    assert!(
        matches!(client.poll_set_identity_trust(&mut set, bound), Some(Ok(_))),
        "made and read back, not unconfirmed"
    );

    let mut copy = TrustCopy::new(&binding, human(), human(), None, 0);
    assert_eq!(copy.poll(0), None);
    assert_eq!(copy.poll(bound), Some(CopyEnd::Copied { copied: 0 }));

    let mut others = ReadingOthers::new(&binding, vec![(human(), true)], None, 0);
    assert_eq!(others.poll(0), None);
    assert!(matches!(others.poll(bound), Some(Some(read)) if read.len() == 1));
}

/// The advertise assertion the daemon answered `Ok`, whose close never
/// answers, is waited for inside `OPEN_WAIT_MS` and is its `Ok` at the
/// bound: the lease is taken then, not refused as a timeout. Mutation:
/// the tick reading `NoAnswer` at the bound whatever the assertion kept
/// (the session stays `Reconnecting`).
#[tokio::test]
async fn an_assertion_answered_before_its_bound_whose_close_never_answers_is_its_answer() {
    let daemon = counting();
    let never = Arc::new(tokio::sync::Notify::new());
    *daemon.count.hold_close.lock().unwrap() = Some(Arc::clone(&never));
    let mut client = client_over(&daemon);
    client.tick(0).await;
    assert!(
        daemon.asked().contains(&endpoints()),
        "the premise: the assertion was asked"
    );
    assert_eq!(
        daemon.count.closes.load(Ordering::SeqCst),
        1,
        "the premise: its close was asked, and never answers"
    );
    client.tick(OPEN_WAIT_MS - 1).await;
    assert!(
        matches!(client.session_state(), SessionState::Reconnecting { .. }),
        "still waited for inside the bound: {:?}",
        client.session_state()
    );
    client.tick(OPEN_WAIT_MS).await;
    client.tick(OPEN_WAIT_MS).await;
    assert!(
        matches!(client.session_state(), SessionState::Ready { .. }),
        "the lease taken on the kept Ok: {:?}",
        client.session_state()
    );
}

/// A trust change or an address change that was not made ends with its
/// own failure: its read-back -- a placeholder that would answer
/// `Internal` -- is never asked. Mutation: the trust act going on to its
/// read-back after a failed change (it answers `MadeNotReadBack`).
#[test]
fn a_change_not_made_asks_no_read_back() {
    let daemon = counting();
    let client = client_over(&daemon);
    daemon.count.fail_calls.store(true, Ordering::SeqCst);
    let mut set = client.start_set_identity_trust(stranger(), true, 0);
    let answer = client.poll_set_identity_trust(&mut set, 0);
    assert!(
        matches!(
            answer,
            Some(Err(
                TrustSetFailure::NotMade(_) | TrustSetFailure::Unconfirmed(_)
            ))
        ),
        "the change's own failure: {answer:?}"
    );
    let mut change = client.start_add_addresses(vec![ADDRESS.to_owned()], 0);
    let answer = change.poll(0);
    assert!(
        matches!(
            answer,
            Some(Err(
                AddressChangeFailure::NotMade(_) | AddressChangeFailure::Unconfirmed(_)
            ))
        ),
        "the change's own failure: {answer:?}"
    );
}

/// A parked close the daemon never answers keeps its slot only for the
/// budget's close wait from its park: a waiter that polls after that gets
/// the slot -- a slot is never lost for good. Before the wait is out the
/// waiter waits. Mutation: `drive_parked` keeping a parked close past
/// the close wait (the waiter never gets the slot).
#[tokio::test]
async fn a_parked_close_past_the_close_wait_gives_its_slot_back() {
    let daemon = counting();
    let never = Arc::new(tokio::sync::Notify::new());
    *daemon.count.hold_close.lock().unwrap() = Some(Arc::clone(&never));
    let budget = AdminBudget::new(daemon.clone(), 1, CLOSE_WAIT);
    let reader = budget.admin(status()).await.expect("opened");
    let parked = Instant::now();
    reader.status().await.expect("answered, its close parked");
    let mut next = open(&budget, endpoints());
    assert!(
        next.as_mut().now_or_never().is_none(),
        "the slot stays with the parked close inside the wait"
    );
    tokio::time::sleep(CLOSE_WAIT * 2).await;
    let port = next
        .as_mut()
        .now_or_never()
        .expect("polled past the wait: the slot is back")
        .expect("opened");
    assert!(parked.elapsed() >= CLOSE_WAIT);
    drop(port);
}

/// The facade's status reader at a budget of one against a daemon that
/// never ends a closed stream: after the first read lands, a later read
/// -- which needs the slot the earlier read's parked close holds -- lands
/// inside its own bound once that close's wait is out, so connectivity
/// keeps following the daemon. Mutation: as above, a parked close kept
/// past the close wait (the later read never lands; connectivity stays
/// as first read).
#[tokio::test]
async fn a_later_status_read_lands_behind_a_parked_close_that_never_answers() {
    let daemon = counting();
    let never = Arc::new(tokio::sync::Notify::new());
    *daemon.count.hold_close.lock().unwrap() = Some(Arc::clone(&never));
    // Closes in order: the advertise assertion's, then every read's --
    // held from the first read on.
    daemon.count.hold_from.store(1, Ordering::SeqCst);
    let budget = AdminBudget::new(daemon.clone(), 1, CLOSE_WAIT);
    let mut client = client_over_budget(&daemon, budget);
    let mut now = 0;
    while client.connectivity() == Connectivity::Unknown {
        client.tick(now).await;
        now += 100;
        assert!(now < STATUS_WAIT_MS, "the first read inside its bound");
    }
    assert_ne!(client.connectivity(), Connectivity::Offline);
    daemon.node.set_health(Health::Unavailable);
    let first = now;
    // A tick every 100 ms of the caller's clock, 10 ms of the wall's: the
    // close wait (300 ms) is out well inside the read's bound.
    while client.connectivity() != Connectivity::Offline {
        client.tick(now).await;
        now += 100;
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert!(
            now - first < 5_000 + STATUS_WAIT_MS,
            "a later read inside its bound: {:?}",
            client.connectivity()
        );
    }
    assert!(
        daemon.count.closes.load(Ordering::SeqCst) >= 3,
        "the premise: the later read's close was asked too, after the \
         assertion's and the first read's"
    );
}

fn client_over_budget(
    daemon: &Counting,
    budget: AdminBudget<Counting>,
) -> TransportClient<FakeNode, AdminBudget<Counting>> {
    TransportClient::new(
        daemon.node.clone(),
        budget,
        HumanStore::open_in_memory(&human(), StoreOptions::default()).expect("store"),
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![human()],
            channels: Vec::new(),
            max_payload_bytes: 49_152,
        },
        Box::new(|| 1_786_600_000_000),
        0,
    )
    .expect("an empty store")
}

/// Two waiters behind one parked close, under an executor that runs each
/// only when woken: the parked close keeps the waker of the last waiter
/// that polled it, and that waiter is dropped -- at its caller's bound --
/// before the close answers. The other waiter is woken by the drop,
/// polls the close with its own waker, and gets the slot when the close
/// answers. Mutation: a waiter's drop not waking the others while closes
/// stay parked (the remaining waiter is never woken).
#[tokio::test]
async fn a_waiter_left_behind_a_parked_close_is_woken_when_it_answers() {
    let daemon = counting();
    let budget = AdminBudget::new(daemon.clone(), 1, Duration::from_secs(600));
    let reader = budget.admin(status()).await.expect("opened");
    let close = Arc::new(tokio::sync::Notify::new());
    *daemon.count.hold_close.lock().unwrap() = Some(Arc::clone(&close));
    let spawn = || {
        let budget = budget.clone();
        tokio::spawn(async move { budget.admin(endpoints()).await.is_ok() })
    };
    let first = spawn();
    let last = spawn();
    for _ in 0..4 {
        tokio::task::yield_now().await;
    }
    assert!(!first.is_finished() && !last.is_finished(), "both wait");
    reader.status().await.expect("answered, its close parked");
    for _ in 0..4 {
        tokio::task::yield_now().await;
    }
    assert!(!first.is_finished(), "no slot while the close runs");
    last.abort();
    assert!(last.await.is_err(), "the premise: the last poller is gone");
    for _ in 0..4 {
        tokio::task::yield_now().await;
    }
    close.notify_one();
    let opened = tokio::time::timeout(GIVEN_BACK_WITHIN, first)
        .await
        .expect("woken when the parked close answered")
        .expect("joined");
    assert!(opened);
}

/// Two waiters behind a parked close: a released slot is handed to the
/// first, which polls the parked close on its way -- so the close now
/// holds the first's waker -- and goes. The second, left behind, is woken
/// as the first takes its slot, polls the close with its own waker, and
/// gets the parked close's slot when it answers. Mutation: a waiter
/// handed a slot not waking the others while closes stay parked (the
/// second is never woken).
#[tokio::test]
async fn a_waiter_handed_a_slot_wakes_the_one_left_behind_a_parked_close() {
    let daemon = counting();
    let budget = AdminBudget::new(daemon.clone(), 3, Duration::from_secs(600));
    let standing = budget.admin(status()).await.expect("the standing port");
    let held = budget.admin(endpoints()).await.expect("a held port");
    let reader = budget.admin(status()).await.expect("a transient port");
    let close = Arc::new(tokio::sync::Notify::new());
    *daemon.count.hold_close.lock().unwrap() = Some(Arc::clone(&close));
    reader.status().await.expect("answered, its close parked");
    // Only the parked close is held: the held port's close answers.
    *daemon.count.hold_close.lock().unwrap() = None;
    let spawn = || {
        let budget = budget.clone();
        tokio::spawn(async move { budget.admin(endpoints()).await.is_ok() })
    };
    let first = spawn();
    let second = spawn();
    for _ in 0..4 {
        tokio::task::yield_now().await;
    }
    assert!(!first.is_finished() && !second.is_finished(), "both wait");
    assert_eq!(held.close().await, Ok(()));
    let opened = tokio::time::timeout(GIVEN_BACK_WITHIN, first)
        .await
        .expect("the first is handed the held port's slot")
        .expect("joined");
    assert!(opened);
    for _ in 0..4 {
        tokio::task::yield_now().await;
    }
    assert!(!second.is_finished(), "no slot while the close runs");
    close.notify_one();
    let opened = tokio::time::timeout(GIVEN_BACK_WITHIN, second)
        .await
        .expect("woken when the parked close answered")
        .expect("joined");
    assert!(opened);
    drop(standing);
}
