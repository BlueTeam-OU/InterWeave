// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The roster's admin connections under one client-wide budget
//! (architect-cto's ruling A for j172): every identity's admin side and
//! the add factory's are clones of one `AdminBudget`, over a counted
//! daemon whose every admin open and call takes a fixed time of the wall
//! clock to answer -- so calls overlap, and a budget that did not hold
//! would show in the most connections ever open at once. The roster is
//! turned on the wall clock in milliseconds, so each act's bound is
//! measured on the same clock as the daemon's answers.
//!
//! What this does NOT prove: a real daemon's answer times (the fake's
//! latency is a parameter, not a measurement of the daemon) or its
//! `Overloaded` past `ipc.max_admin_clients`.
//!
//! Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`,
//! or generated into a temporary directory).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::Poll;
use std::time::{Duration, Instant};

use interweave_human_app_core::{
    AddAct, AddFactory, AddTold, Command, Roster, RosterConfig, Update,
};
use interweave_human_store::identity_key::FilesystemCustody;
use interweave_human_store::{HumanStore, StoreOptions};
use interweave_human_transport_client::{ADD_WAIT_MS, AddOutcome, AdminBudget, budget_for};
use interweave_local_client_api::{
    AdminBinding, AdminCapability, AdminPort, AdminStatus, EndpointAddChange, EndpointAdminView,
    EndpointTrustView, Generation, LocalAdminPort, TrustAdminView, TrustChange, TrustDirection,
    TrustSeed,
};
use interweave_local_client_fake::{FakeAdmin, FakeConfig, FakeEndpoint, FakeNetwork, FakeNode};
use interweave_profile_config::paths::ProfilePaths;
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{EndpointId, TransportError, TransportIdentity};

const WALL: u64 = 1_786_600_000_000;

fn wall() -> u64 {
    WALL
}

/// The held identities: the first, then `n - 1` more.
fn identities(n: usize) -> Vec<EndpointId> {
    (0..n)
        .map(|i| endpoint_id(&format!("identity-{i}")))
        .collect()
}

/// Ready once `latency` of the wall clock has passed since its first
/// poll. Wakes no one: the roster polls on each turn.
async fn answered_after(latency: Duration) {
    let until = Instant::now() + latency;
    std::future::poll_fn(|_| {
        if Instant::now() >= until {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
}

/// What reached the daemon's admin side.
#[derive(Default)]
struct Count {
    live: AtomicUsize,
    peak: AtomicUsize,
    opened: AtomicUsize,
}

/// The fake node's admin side, counted, each open and call answered
/// after `latency`; an add, a seed and an advertise answered as the
/// contract says, as `tests/adding.rs` scripts them.
#[derive(Clone)]
struct Daemon {
    node: FakeNode,
    latency: Duration,
    count: Arc<Count>,
}

impl Daemon {
    fn peak(&self) -> usize {
        self.count.peak.load(Ordering::SeqCst)
    }
    fn opened(&self) -> usize {
        self.count.opened.load(Ordering::SeqCst)
    }
}

/// The budget's close wait over this daemon: none, since it stops
/// counting a connection when its port is dropped (`Port`'s drop), so a
/// port ended without a completed close is counted no longer than one
/// closed.
const NO_CLOSE_WAIT: Duration = Duration::ZERO;

struct Port {
    inner: FakeAdmin,
    latency: Duration,
    count: Arc<Count>,
}

impl Drop for Port {
    fn drop(&mut self) {
        self.count.live.fetch_sub(1, Ordering::SeqCst);
    }
}

impl AdminBinding for Daemon {
    type Admin = Port;

    fn admin(
        &self,
        capabilities: BTreeSet<AdminCapability>,
    ) -> impl Future<Output = Result<Port, TransportError>> + Send {
        let node = self.node.clone();
        let count = Arc::clone(&self.count);
        let latency = self.latency;
        async move {
            count.opened.fetch_add(1, Ordering::SeqCst);
            let inner = AdminBinding::admin(&node, capabilities).await?;
            // Counted from before the hello is answered: the daemon holds
            // the connection from its accept.
            let live = count.live.fetch_add(1, Ordering::SeqCst) + 1;
            count.peak.fetch_max(live, Ordering::SeqCst);
            let port = Port {
                inner,
                latency,
                count,
            };
            answered_after(latency).await;
            Ok(port)
        }
    }
}

impl AdminPort for Port {
    fn port(&self) -> &LocalAdminPort {
        self.inner.port()
    }
    async fn status(&self) -> Result<AdminStatus, TransportError> {
        answered_after(self.latency).await;
        self.inner.status().await
    }
    async fn leases(&self) -> Result<Vec<EndpointAdminView>, TransportError> {
        answered_after(self.latency).await;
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
    async fn add_endpoint(
        &self,
        key: String,
        _alias: String,
        _allowed_client_kinds: Vec<String>,
    ) -> Result<EndpointAddChange, TransportError> {
        answered_after(self.latency).await;
        let id = interweave_profile_config::endpoint_key::parse_key_file_name(&key)
            .expect("a key file's name");
        Ok(EndpointAddChange::Added(id))
    }
    async fn set_endpoint_advertise(
        &self,
        _endpoint: EndpointId,
        _advertise: bool,
    ) -> Result<(), TransportError> {
        answered_after(self.latency).await;
        Ok(())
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
    async fn endpoint_trust(
        &self,
        endpoint: EndpointId,
        direction: TrustDirection,
    ) -> Result<EndpointTrustView, TransportError> {
        answered_after(self.latency).await;
        self.inner.endpoint_trust(endpoint, direction).await
    }
    async fn seed_endpoint_trust(
        &self,
        _endpoint: EndpointId,
    ) -> Result<TrustSeed, TransportError> {
        answered_after(self.latency).await;
        Ok(TrustSeed::Seeded)
    }
    async fn shutdown(&self, grace: Duration) -> Result<(), TransportError> {
        self.inner.shutdown(grace).await
    }
}

/// One test's device: the node over `held`, its counted daemon, and a
/// private profile directory for the add's key.
struct Device {
    node: FakeNode,
    daemon: Daemon,
    _dir: tempfile::TempDir,
    paths: ProfilePaths,
}

impl Device {
    fn new(held: &[EndpointId], latency: Duration) -> Self {
        let config = || FakeConfig {
            peer: ProfileIdentity::generate()
                .transport_identity()
                .expect("peer id"),
            endpoints: held
                .iter()
                .map(|e| FakeEndpoint::open(e.clone(), false))
                .collect(),
            default_endpoint: held.first().cloned(),
            queue_bound: 16,
        };
        let node = FakeNetwork::pair(config(), config()).0;
        let dir = common::private_tempdir();
        let paths = ProfilePaths::resolve_embedded(
            "default",
            interweave_profile_config::TrustBoundary::new(dir.path()).expect("a boundary"),
        )
        .expect("paths");
        Self {
            daemon: Daemon {
                node: node.clone(),
                latency,
                count: Arc::default(),
            },
            node,
            _dir: dir,
            paths,
        }
    }

    /// The roster over `held`, every identity's admin side and the add
    /// factory's a clone of `budget`, as the desktop composes them.
    fn roster(
        &self,
        held: &[EndpointId],
        budget: &AdminBudget<Daemon>,
    ) -> Roster<FakeNode, AdminBudget<Daemon>> {
        let store = HumanStore::open_in_memory(&held[0], StoreOptions::default()).expect("store");
        let (node, admin) = (self.node.clone(), budget.clone());
        let (add_node, add_admin) = (self.node.clone(), budget.clone());
        Roster::new(
            RosterConfig {
                client_kind: "human-client".to_owned(),
                endpoints: held.to_vec(),
                channels: Vec::new(),
                max_payload_bytes: 49_152,
                others: held[1..].to_vec(),
                default: Some(held[0].clone()),
                aliases: BTreeMap::new(),
            },
            store,
            move |_| (node.clone(), admin.clone()),
            wall,
            0,
        )
        .expect("a roster")
        .adding(AddFactory {
            bindings: Box::new(move |_| (add_node.clone(), add_admin.clone())),
            admin: Arc::new(budget.clone()),
            paths: self.paths.clone(),
            cipher: Arc::new(FilesystemCustody),
        })
    }
}

/// The trust read's answer in `routed`, by identity.
fn trust_answers(routed: &[(EndpointId, Vec<Update>)]) -> Vec<(EndpointId, bool)> {
    routed
        .iter()
        .flat_map(|(identity, updates)| {
            updates.iter().filter_map(move |u| match u {
                Update::TrustRead(answer) => Some((identity.clone(), answer.is_ok())),
                _ => None,
            })
        })
        .collect()
}

/// The milliseconds since `start`, the roster's clock.
fn since(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// Turn the roster until every held identity's trust read is answered
/// and, if `add` is set, an add form's Create has ended Created; the
/// commands are given after the first turn, so every identity's
/// start-up is queued ahead of them. Returns each read's answer with
/// the milliseconds it took, and the add's outcome.
async fn run(
    roster: &mut Roster<FakeNode, AdminBudget<Daemon>>,
    held: &[EndpointId],
    add: bool,
) -> (BTreeMap<EndpointId, (bool, u64)>, Option<AddOutcome>) {
    let start = Instant::now();
    let _ = roster.turn(since(start)).await;
    let asked = since(start);
    let mut answers = BTreeMap::new();
    for identity in held {
        let routed = roster
            .execute(identity, Command::ReadTrust, asked)
            .await
            .expect("held");
        for (who, ok) in trust_answers(&routed) {
            answers.insert(who, (ok, since(start) - asked));
        }
    }
    let mut outcome = None;
    let mut created = false;
    if add {
        roster.add(AddAct::Opened, asked);
    }
    loop {
        let now = since(start);
        assert!(now < asked + 2 * ADD_WAIT_MS, "the run ended: {answers:?}");
        let routed = roster.turn(now).await;
        for (who, ok) in trust_answers(&routed) {
            answers.insert(who, (ok, since(start) - asked));
        }
        for told in roster.take_add_told() {
            match told {
                AddTold::Offered if !created => {
                    created = true;
                    roster.add(
                        AddAct::Create {
                            name: "Anna".to_owned(),
                            surname: None,
                            photo: None,
                        },
                        now,
                    );
                }
                AddTold::Ended { outcome: o, .. } => outcome = Some(o),
                _ => {}
            }
        }
        if answers.len() == held.len() && (!add || outcome.is_some()) {
            return (answers, outcome);
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Four identities over one budget of `budget_for(Some(4))` = 3, every
/// identity's start-up, its trust read and an add in flight together:
/// no more than three admin connections are ever open at once, and
/// every read and the add are answered. The same run over a budget of
/// sixty-four opens more than three at once: the premise that the calls
/// overlap. Mutation: `AdminBudget`'s clone given a queue of its own
/// rather than sharing one (the peak passes three).
#[tokio::test]
async fn four_identities_and_an_add_never_open_more_than_the_budget() {
    let held = identities(4);
    let budget = budget_for(Some(4));
    assert_eq!(budget, 3);
    let mut peaks = Vec::new();
    for k in [budget, 64] {
        let device = Device::new(&held, Duration::from_millis(20));
        let mut roster = device.roster(
            &held,
            &AdminBudget::new(device.daemon.clone(), k, NO_CLOSE_WAIT),
        );
        let (answers, outcome) = run(&mut roster, &held, true).await;
        assert!(
            answers.values().all(|(ok, _)| *ok),
            "every read answered: {answers:?}"
        );
        assert!(
            matches!(outcome, Some(AddOutcome::Created { .. })),
            "{outcome:?}"
        );
        peaks.push(device.daemon.peak());
        roster.close().await;
    }
    assert!(
        peaks[1] > budget,
        "the premise, the calls overlap: {peaks:?}"
    );
    assert!(peaks[0] <= budget, "{peaks:?}");
    assert_eq!(peaks[0], budget, "the budget used in full: {peaks:?}");
}

/// The measurement the ruling asks for: sixty-four identities start at
/// once under the default profile's budget (`budget_for(Some(4))` = 3,
/// one slot of it the first identity's standing status connection),
/// each identity's advertise assertion queued for a slot, and a trust
/// read given after the first turn, behind all of them, is answered --
/// not dropped at its bound as `Unavailable` -- inside `ADD_WAIT_MS`.
/// The fake answers each open and each call after `LATENCY`; the time
/// each read took is printed. Measured 2026-12-02 (debug build, this
/// fake): at 10 ms the first identity's read took 727 ms and the
/// slowest of the 64 reads 2,099 ms; at 100 ms, 6,838 ms and 19,363 ms;
/// at 200 ms the reads queued last ended `Unavailable` at the bound --
/// which is this test failing, as it should. Mutations: `LATENCY` at
/// 200 ms (as just said); `AdminBudget`'s clone given a queue of its own
/// (the peak passes three).
#[tokio::test]
async fn a_settings_read_behind_sixty_four_start_ups_is_answered_inside_its_bound() {
    const LATENCY: Duration = Duration::from_millis(10);
    let held = identities(64);
    let device = Device::new(&held, LATENCY);
    let budget = AdminBudget::new(device.daemon.clone(), budget_for(Some(4)), NO_CLOSE_WAIT);
    let mut roster = device.roster(&held, &budget);
    let (answers, _) = run(&mut roster, &held, false).await;
    let refused = answers.values().filter(|(ok, _)| !ok).count();
    assert_eq!(
        refused, 0,
        "every read answered, none at its bound: {answers:?}"
    );
    let slowest = answers.values().map(|(_, ms)| *ms).max().expect("answers");
    let front = answers[&held[0]].1;
    eprintln!(
        "64 identities, budget 3, latency {LATENCY:?}: first identity's read {front} ms, \
         slowest read {slowest} ms, {} admin opens, peak {}",
        device.daemon.opened(),
        device.daemon.peak(),
    );
    assert!(slowest < ADD_WAIT_MS, "{slowest} ms");
    assert!(device.daemon.peak() <= 3);
    roster.close().await;
}
