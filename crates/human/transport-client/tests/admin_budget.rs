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
use std::time::Duration;

use futures::FutureExt as _;
use interweave_human_store::{HumanStore, StoreOptions};
use interweave_human_transport_client::{
    AdminBudget, BUDGET_WHEN_UNKNOWN, ClientConfig, Connectivity, TransportClient, budget_for,
};
use interweave_local_client_api::{
    AdminBinding, AdminCapability, AdminPort, AdminStatus, EndpointAdminView, Generation,
    LocalAdminPort, TrustAdminView, TrustChange,
};
use interweave_local_client_fake::{FakeAdmin, FakeConfig, FakeEndpoint, FakeNetwork, FakeNode};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{EndpointId, TransportError, TransportIdentity};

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
}

impl Drop for Port {
    fn drop(&mut self) {
        self.count.live.fetch_sub(1, Ordering::SeqCst);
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
            Ok(Port { inner, count })
        }
    }
}

impl AdminPort for Port {
    fn port(&self) -> &LocalAdminPort {
        self.inner.port()
    }
    async fn status(&self) -> Result<AdminStatus, TransportError> {
        self.inner.status().await
    }
    async fn leases(&self) -> Result<Vec<EndpointAdminView>, TransportError> {
        self.inner.leases().await
    }
    async fn revoke_endpoint(&self, endpoint: EndpointId) -> Result<(), TransportError> {
        self.inner.revoke_endpoint(endpoint).await
    }
    async fn set_endpoint_enabled(
        &self,
        endpoint: EndpointId,
        enabled: bool,
    ) -> Result<Option<Generation>, TransportError> {
        self.inner.set_endpoint_enabled(endpoint, enabled).await
    }
    async fn set_default_endpoint(
        &self,
        endpoint: Option<EndpointId>,
    ) -> Result<(), TransportError> {
        self.inner.set_default_endpoint(endpoint).await
    }
    async fn set_endpoint_advertise(
        &self,
        endpoint: EndpointId,
        advertise: bool,
    ) -> Result<(), TransportError> {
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
    async fn close(self) -> Result<(), TransportError> {
        self.count.closes.fetch_add(1, Ordering::SeqCst);
        let hold = self.count.hold_close.lock().unwrap().clone();
        if let Some(hold) = hold {
            hold.notified().await;
            return Err(TransportError::Timeout);
        }
        Ok(())
    }
}

/// A facade over `daemon` whose admin side is `budget`.
fn facade(
    daemon: &Counting,
    budget: &AdminBudget<Counting>,
) -> TransportClient<FakeNode, AdminBudget<Counting>> {
    TransportClient::new(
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
    .expect("an empty store")
}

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
        AdminBudget::new(counting(), 0).budget(),
        1,
        "never below one"
    );
}

/// A held port's close awaits the close of the port it holds and answers
/// what that close answered, and its slot is given back only after: while
/// the held port's close runs, an open waits for the one slot. A
/// transient port's close answers `Ok` and closes nothing. Mutation: the
/// trait's default close (`Ok` at once, the held port's close never
/// asked).
#[tokio::test]
async fn a_held_ports_close_awaits_the_port_it_holds() {
    let daemon = counting();
    let release = Arc::new(tokio::sync::Notify::new());
    *daemon.count.hold_close.lock().unwrap() = Some(Arc::clone(&release));
    let budget = AdminBudget::new(daemon.clone(), 1);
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
    let budget = AdminBudget::new(daemon.clone(), 2);
    let standing = budget.admin(status()).await.expect("the standing port");
    let transient = budget.admin(status()).await.expect("a transient port");
    let before = daemon.count.closes.load(Ordering::SeqCst);
    assert_eq!(transient.close().await, Ok(()));
    assert_eq!(
        daemon.count.closes.load(Ordering::SeqCst),
        before,
        "a transient port closes nothing"
    );
    assert_eq!(
        standing.close().await,
        Ok(()),
        "the control: a held one does"
    );
    assert_eq!(daemon.count.closes.load(Ordering::SeqCst), before + 1);
}

/// Many opens at once, each holding its port across several polls, then
/// closing it: no more ports are ever open at once than the budget, the
/// budget is used in full, and every open is answered. Mutation: a free slot taken
/// without counting it down (the peak passes three).
#[tokio::test]
async fn never_more_ports_open_at_once_than_the_budget() {
    let daemon = counting();
    let budget = AdminBudget::new(daemon.clone(), 3);
    let calls = (0..24).map(|_| {
        let budget = budget.clone();
        async move {
            let port = budget.admin(endpoints()).await.expect("opened");
            for _ in 0..3 {
                tokio::task::yield_now().await;
            }
            port.close().await.expect("closed");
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
    let budget = AdminBudget::new(daemon.clone(), 1);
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
    let budget = AdminBudget::new(daemon.clone(), 1);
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
    let budget = AdminBudget::new(daemon.clone(), 1);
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
    let budget = AdminBudget::new(daemon.clone(), 1);
    daemon.count.fail_next.store(true, Ordering::SeqCst);
    let refused = open(&budget, endpoints()).now_or_never().expect("answered");
    assert!(matches!(refused, Err(TransportError::BackendUnavailable)));
    let _port = open(&budget, endpoints())
        .now_or_never()
        .expect("the slot is free again")
        .expect("opened");
}

/// At a budget of one the status port holds no slot between reads: its
/// opening hands back a port whose connection is closed already, another
/// call opens meanwhile, and a read waits for that call's slot, then
/// opens, asks and closes. Mutation: a status port allowed to stand at a
/// budget of one (the other call waits, and a connection stays open).
#[test]
fn at_one_the_status_port_holds_no_slot_between_reads() {
    let daemon = counting();
    let budget = AdminBudget::new(daemon.clone(), 1);
    let reader = open(&budget, status())
        .now_or_never()
        .expect("a free slot")
        .expect("opened");
    assert_eq!(reader.port().capabilities(), &status(), "its own identity");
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
/// first stands, reads transiently; once the first is closed, the next
/// status port stands again. Mutations: the standing mark never taken (a
/// second standing port holds a second slot); the mark never cleared (no
/// port stands after the first).
#[test]
fn one_status_port_stands_and_a_second_reads_transiently() {
    let daemon = counting();
    let budget = AdminBudget::new(daemon.clone(), 2);
    let standing = open(&budget, status())
        .now_or_never()
        .expect("a free slot")
        .expect("opened");
    assert_eq!(daemon.live(), 1, "the standing connection is held");
    let second = open(&budget, status())
        .now_or_never()
        .expect("a free slot")
        .expect("opened");
    assert_eq!(daemon.live(), 1, "the second holds none");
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
    standing
        .close()
        .now_or_never()
        .expect("closed")
        .expect("closed");
    assert_eq!(daemon.live(), 0);
    let _next = open(&budget, status())
        .now_or_never()
        .expect("a free slot")
        .expect("opened");
    assert_eq!(daemon.live(), 1, "the next stands once the first is gone");
}

/// The facade's own status reader at a budget of one: it reads status,
/// and between reads holds no connection, so another call of the same
/// client opens at once. Mutation: as above, a status port allowed to
/// stand at one (a connection held between reads).
#[tokio::test]
async fn the_clients_status_reader_at_one_holds_no_connection_between_reads() {
    let daemon = counting();
    let budget = AdminBudget::new(daemon.clone(), 1);
    let mut client = facade(&daemon, &budget);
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

/// A held port's close dropped before it ended, and a held port dropped
/// without its close, keep the slot until the port's close ends -- it
/// answered, or its wait ran out (`Timeout` here) -- and the close goes
/// on under the budget, polled by the wait for the slot. The rule for a
/// close dropped part-way (architect-cto's request 01a23a45 item 3).
/// Positive control: with the close answered, the same wait opens.
/// Mutations: the dropped close's slot given back in its drop (the
/// first wait opens at once); the dropped port's slot given back in its
/// drop (the second wait opens at once).
#[test]
fn a_dropped_close_keeps_its_slot_until_the_close_ends() {
    let daemon = counting();
    let release = Arc::new(tokio::sync::Notify::new());
    *daemon.count.hold_close.lock().unwrap() = Some(Arc::clone(&release));
    let budget = AdminBudget::new(daemon.clone(), 1);

    // The close asked, then dropped part-way.
    let port = open(&budget, endpoints())
        .now_or_never()
        .expect("a free slot")
        .expect("opened");
    let mut closing = Box::pin(port.close());
    assert!(closing.as_mut().now_or_never().is_none(), "the close runs");
    drop(closing);
    assert_eq!(daemon.count.closes.load(Ordering::SeqCst), 1);
    let mut next = open(&budget, endpoints());
    assert!(
        next.as_mut().now_or_never().is_none(),
        "the slot stays held while the dropped close runs"
    );
    assert_eq!(daemon.live(), 1, "its port is not dropped either");
    release.notify_one();
    let held = next
        .as_mut()
        .now_or_never()
        .expect("the close ended: the slot is the wait's")
        .expect("opened");
    assert_eq!(daemon.live(), 1, "the closed port gone, the new one open");

    // The port dropped without its close: the close is the budget's.
    drop(held);
    let mut after = open(&budget, endpoints());
    assert!(
        after.as_mut().now_or_never().is_none(),
        "the slot stays held while the dropped port's close runs"
    );
    assert_eq!(
        daemon.count.closes.load(Ordering::SeqCst),
        2,
        "asked by the wait"
    );
    release.notify_one();
    let _opened = after
        .as_mut()
        .now_or_never()
        .expect("the close ended: the slot is the wait's")
        .expect("opened");
    assert_eq!(daemon.opened(), 3);
}

/// A wait in a task is woken when a close the budget holds on ends: the
/// close's own waker is the budget's, which wakes every waiter, so the
/// slot is taken without any other poll. Mutation: the held-on closes
/// polled with the polling waiter's waker alone, once before it queues
/// (the task waits until its bound).
#[tokio::test]
async fn a_close_held_on_wakes_the_wait_when_it_ends() {
    let daemon = counting();
    let release = Arc::new(tokio::sync::Notify::new());
    *daemon.count.hold_close.lock().unwrap() = Some(Arc::clone(&release));
    let budget = AdminBudget::new(daemon.clone(), 1);
    let port = budget.admin(endpoints()).await.expect("opened");
    drop(port);
    let waiting = tokio::spawn(open(&budget, endpoints()));
    for _ in 0..8 {
        tokio::task::yield_now().await;
    }
    assert!(!waiting.is_finished(), "the slot is the close's");
    release.notify_one();
    tokio::time::timeout(Duration::from_secs(5), waiting)
        .await
        .expect("woken when the close ended")
        .expect("the task")
        .expect("opened");
}

/// An admin call through the facade ends its port: the close is asked
/// with the answer, the answer is the call's whatever the close answers
/// -- here a close that has not answered, then answers `Timeout` -- and
/// the slot stays held until the close ends. The control is the same
/// call with the close answered at once: the same answer. Mutations: the
/// call's port dropped and not closed (no close reaches the daemon with
/// the answer); the close awaited before the answer (no answer while the
/// close runs).
#[tokio::test]
async fn a_calls_answer_is_its_own_whatever_its_close_answers() {
    let daemon = counting();
    let budget = AdminBudget::new(daemon.clone(), 1);
    let client = facade(&daemon, &budget);
    let control = format!("{:?}", client.addresses().await);
    assert_eq!(daemon.count.closes.load(Ordering::SeqCst), 1, "closed");

    let release = Arc::new(tokio::sync::Notify::new());
    *daemon.count.hold_close.lock().unwrap() = Some(Arc::clone(&release));
    let answer = client
        .addresses()
        .now_or_never()
        .expect("answered while its close runs");
    assert_eq!(format!("{answer:?}"), control, "the call's own answer");
    assert_eq!(
        daemon.count.closes.load(Ordering::SeqCst),
        2,
        "the close asked with the answer"
    );
    let mut next = open(&budget, endpoints());
    assert!(
        next.as_mut().now_or_never().is_none(),
        "the slot is held until the close ends"
    );
    release.notify_one();
    let _opened = next.await.expect("opened once the close answered Timeout");
}
