// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The settings pages' six acts on a daemon that stops answering --
//! stopped with its socket still open, so a connection opens (or its
//! opening is taken) and a call is taken, and nothing comes back. Each act
//! is an owned value polled with the caller's clock: a poll returns at
//! once, `None` while the act is waited for, and the act ends at the first
//! poll at or past `ADD_WAIT_MS` from its START, not before, its answer
//! naming the stage it stopped in. Dropping it, at its end or before,
//! drops its connection.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;

use interweave_human_store::{HumanStore, StoreOptions};
use interweave_human_transport_client::{
    ADD_WAIT_MS, AddressAnswer, AddressChangeFailure, AddressOutcome, AddressProblem, ClientConfig,
    PeerAddress, TransportClient, TrustProblem, TrustSetFailure,
};
use interweave_local_client_api::{
    AddressChange, AddressesChange, AdminBinding, AdminCapability, AdminPort, AdminStatus,
    BootstrapAddress, EndpointAdminView, EndpointTrustView, Generation, LocalAdminPort,
    OwnAddresses, TrustAdminView, TrustChange, TrustDirection, TrustSeed,
};
use interweave_local_client_fake::{FakeAdmin, FakeConfig, FakeEndpoint, FakeNetwork, FakeNode};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{EndpointId, TransportError, TransportIdentity};

fn human() -> EndpointId {
    endpoint_id("human")
}

/// A call the stopped daemon takes and never answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Quiet {
    /// The opening of a connection holding `admin.trust` or `admin.peers`.
    Open,
    /// A read of one member of an identity's trust set.
    TrustRead,
    /// An identity's trust change.
    TrustSet,
    /// A one-address add.
    Add,
    /// An add of several lines.
    AddLines,
    /// A one-address remove.
    Remove,
    /// The address list.
    List,
    /// This device's own addresses.
    Own,
    /// The opening of a connection, answered only once the test releases
    /// it: the daemon answers at the bound.
    OpenAtBound,
    /// A trust or address change, answered only once the test releases
    /// it.
    ChangeAtBound,
}

/// What the stopped daemon does not answer, and what the acts did.
#[derive(Default)]
struct Silence {
    quiet: Mutex<BTreeSet<Quiet>>,
    /// Connections asked holding `admin.trust` or `admin.peers`.
    opened: AtomicUsize,
    /// Such connections dropped, once open.
    dropped: AtomicUsize,
    /// What the `*AtBound` gates wait for.
    release: AtomicBool,
    /// Trust and address changes that reached the daemon.
    changes: AtomicUsize,
    /// Reads of the trust set or the address list that reached it.
    reads: AtomicUsize,
}

impl Silence {
    fn quiet(&self, call: Quiet) -> bool {
        self.quiet.lock().unwrap().contains(&call)
    }

    /// Waits, without a waker, until the test releases it: `now_or_never`
    /// is the only poller here.
    async fn until_released(&self) {
        std::future::poll_fn(|_| {
            if self.release.load(Ordering::SeqCst) {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await;
    }
}

#[derive(Clone)]
struct Daemon {
    node: FakeNode,
    silence: Arc<Silence>,
}

/// The fake node's admin port, but for the calls the stopped daemon
/// takes and never answers.
struct Port {
    inner: FakeAdmin,
    silence: Arc<Silence>,
}

impl Drop for Port {
    fn drop(&mut self) {
        self.silence.dropped.fetch_add(1, Ordering::SeqCst);
    }
}

impl Port {
    /// Never ends if the daemon does not answer `call`.
    async fn taken(&self, call: Quiet) {
        if self.silence.quiet(call) {
            std::future::pending::<()>().await;
        }
    }

    /// A change reaching the daemon; it answers once released if so asked.
    async fn changing(&self, call: Quiet) {
        self.silence.changes.fetch_add(1, Ordering::SeqCst);
        self.taken(call).await;
        if self.silence.quiet(Quiet::ChangeAtBound) {
            self.silence.until_released().await;
        }
    }

    /// A read reaching the daemon.
    async fn reading(&self, call: Quiet) {
        self.silence.reads.fetch_add(1, Ordering::SeqCst);
        self.taken(call).await;
    }
}

impl AdminBinding for Daemon {
    type Admin = Port;

    fn admin(
        &self,
        capabilities: BTreeSet<AdminCapability>,
    ) -> impl Future<Output = Result<Port, TransportError>> + Send {
        assert!(
            !capabilities.contains(&AdminCapability::Status),
            "no status is read here"
        );
        self.silence.opened.fetch_add(1, Ordering::SeqCst);
        let node = self.node.clone();
        let silence = Arc::clone(&self.silence);
        async move {
            if silence.quiet(Quiet::Open) {
                std::future::pending::<()>().await;
            }
            if silence.quiet(Quiet::OpenAtBound) {
                silence.until_released().await;
            }
            let inner = AdminBinding::admin(&node, capabilities).await?;
            Ok(Port { inner, silence })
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
    async fn endpoint_trust(
        &self,
        endpoint: EndpointId,
        direction: TrustDirection,
    ) -> Result<EndpointTrustView, TransportError> {
        self.reading(Quiet::TrustRead).await;
        self.inner.endpoint_trust(endpoint, direction).await
    }
    async fn set_endpoint_trust(
        &self,
        endpoint: EndpointId,
        peer: TransportIdentity,
        allowed: bool,
    ) -> Result<TrustChange, TransportError> {
        self.changing(Quiet::TrustSet).await;
        self.inner.set_endpoint_trust(endpoint, peer, allowed).await
    }
    async fn seed_endpoint_trust(&self, endpoint: EndpointId) -> Result<TrustSeed, TransportError> {
        self.inner.seed_endpoint_trust(endpoint).await
    }
    async fn add_bootstrap_address(
        &self,
        address: String,
    ) -> Result<AddressChange, TransportError> {
        self.changing(Quiet::Add).await;
        self.inner.add_bootstrap_address(address).await
    }
    async fn add_bootstrap_addresses(
        &self,
        addresses: Vec<String>,
    ) -> Result<AddressesChange, TransportError> {
        self.changing(Quiet::AddLines).await;
        self.inner.add_bootstrap_addresses(addresses).await
    }
    async fn remove_bootstrap_address(
        &self,
        address: String,
    ) -> Result<AddressChange, TransportError> {
        self.changing(Quiet::Remove).await;
        self.inner.remove_bootstrap_address(address).await
    }
    async fn bootstrap_addresses(&self) -> Result<Vec<BootstrapAddress>, TransportError> {
        self.reading(Quiet::List).await;
        self.inner.bootstrap_addresses().await
    }
    async fn own_addresses(&self) -> Result<OwnAddresses, TransportError> {
        self.taken(Quiet::Own).await;
        self.inner.own_addresses().await
    }
    async fn shutdown(&self, grace: Duration) -> Result<(), TransportError> {
        self.inner.shutdown(grace).await
    }
}

type Client = TransportClient<FakeNode, Daemon>;

fn config() -> FakeConfig {
    FakeConfig {
        peer: ProfileIdentity::generate()
            .transport_identity()
            .expect("peer id"),
        endpoints: vec![FakeEndpoint::open(human(), false)],
        default_endpoint: Some(human()),
        queue_bound: 16,
    }
}

/// A daemon taking `quiet` and never answering it, and a client over it.
fn stopped(quiet: &[Quiet]) -> (Daemon, Client) {
    let node = FakeNetwork::pair(config(), config()).0;
    let daemon = Daemon {
        node: node.clone(),
        silence: Arc::new(Silence {
            quiet: Mutex::new(quiet.iter().copied().collect()),
            ..Silence::default()
        }),
    };
    let client = TransportClient::new(
        node,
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
    .expect("an empty store");
    (daemon, client)
}

fn stranger() -> TransportIdentity {
    ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id")
}

fn line(peer: &TransportIdentity) -> String {
    format!("/ip4/192.168.1.20/tcp/4001/p2p/{}", peer.as_str())
}

/// When the acts start, and when they are first polled: later, so a
/// bound measured from the first poll, or from a stage's start, would
/// end them late.
const STARTED: u64 = 1_000;
const FIRST_POLL: u64 = 6_000;

/// Poll `poll` from [`FIRST_POLL`] up to the bound, each poll answering
/// nothing, then at the bound: its answer. The connection is held, not
/// dropped, while the act is waited for.
fn ends_at_the_bound<T: std::fmt::Debug>(
    daemon: &Daemon,
    mut poll: impl FnMut(u64) -> Option<T>,
) -> T {
    let bound = STARTED + ADD_WAIT_MS;
    let mut now = FIRST_POLL;
    while now < bound {
        let early = poll(now);
        assert!(
            early.is_none(),
            "answered at {now}, before its bound: {early:?}"
        );
        now += 1_000;
    }
    let early = poll(bound - 1);
    assert!(
        early.is_none(),
        "answered a millisecond before its bound: {early:?}"
    );
    let opened = daemon.silence.opened.load(Ordering::SeqCst);
    assert_eq!(opened, 1, "one connection asked");
    let dropped = daemon.silence.dropped.load(Ordering::SeqCst);
    assert_eq!(
        dropped, 0,
        "the connection is held while the act is waited for"
    );
    let answer = poll(bound).expect("ended at its bound");
    assert!(
        poll(bound + 1).is_none(),
        "an act that ended answers no more"
    );
    answer
}

/// The connection an act opened was dropped with it, if it opened.
fn connection_dropped(daemon: &Daemon, quiet: Quiet) {
    let want = usize::from(quiet != Quiet::Open);
    assert_eq!(
        daemon.silence.dropped.load(Ordering::SeqCst),
        want,
        "the connection is dropped with the act ({quiet:?})"
    );
}

/// The trust read never answered -- at the connection's opening, or at
/// the read -- answers nothing at any poll before its bound and
/// `Unavailable` at the first at it. Mutation: the bound removed
/// (`Call::poll` never answers `NoAnswer`): no answer at the bound.
#[test]
fn a_trust_read_never_answered_holds_no_poll_and_is_unavailable_at_its_bound() {
    for quiet in [Quiet::Open, Quiet::TrustRead] {
        let (daemon, client) = stopped(&[quiet]);
        let mut act = client.start_identity_trust(STARTED);
        let answer = ends_at_the_bound(&daemon, |now| client.poll_identity_trust(&mut act, now));
        assert_eq!(answer, Err(TrustProblem::Unavailable), "{quiet:?}");
        assert!(!act.is_running());
        connection_dropped(&daemon, quiet);
    }
}

/// A trust change never answered says the stage it stopped in: not open,
/// not made; the set sent and unanswered, unconfirmed; the set made and
/// the read-back unanswered, made and not read back. Mutations: the
/// set's stage at the bound answered `NotMade` (the second case fails);
/// the read-back's answered `Unconfirmed` (the third fails).
#[test]
fn a_trust_change_never_answered_says_the_stage_it_stopped_in() {
    for (quiet, want) in [
        (
            Quiet::Open,
            TrustSetFailure::NotMade(TrustProblem::Unavailable),
        ),
        (
            Quiet::TrustSet,
            TrustSetFailure::Unconfirmed(TrustProblem::Unavailable),
        ),
        (
            Quiet::TrustRead,
            TrustSetFailure::MadeNotReadBack(TrustProblem::Unavailable),
        ),
    ] {
        let (daemon, client) = stopped(&[quiet]);
        let mut act = client.start_set_identity_trust(stranger(), true, STARTED);
        let answer =
            ends_at_the_bound(&daemon, |now| client.poll_set_identity_trust(&mut act, now));
        assert_eq!(answer, Err(want), "{quiet:?}");
        connection_dropped(&daemon, quiet);
    }
}

/// The address list and this device's own addresses, never answered,
/// are `Unavailable` at their bound and not before.
#[test]
fn an_address_read_never_answered_is_unavailable_at_its_bound() {
    for quiet in [Quiet::Open, Quiet::List] {
        let (daemon, client) = stopped(&[quiet]);
        let mut act = client.start_addresses(STARTED);
        let answer = ends_at_the_bound(&daemon, |now| act.poll(now));
        assert_eq!(answer, Err(AddressProblem::Unavailable), "{quiet:?}");
        connection_dropped(&daemon, quiet);
    }
    for quiet in [Quiet::Open, Quiet::Own] {
        let (daemon, client) = stopped(&[quiet]);
        let mut act = client.start_own_addresses(STARTED);
        let answer = ends_at_the_bound(&daemon, |now| act.poll(now));
        assert_eq!(answer, Err(AddressProblem::Unavailable), "{quiet:?}");
        connection_dropped(&daemon, quiet);
    }
}

/// An add of one line, an add of several and a remove, never answered,
/// each say the stage they stopped in: not open, not made; the change
/// sent and unanswered, unconfirmed; the change answered and the list
/// unread, the change's outcome with the list `Unavailable`. The one-line
/// add's outcome names its line's peer, as `add_address`'s does.
/// Mutations: the change's stage at the bound answered `NotMade`; the
/// read-back's dropping the outcome (`Unconfirmed`).
#[test]
fn an_address_change_never_answered_says_the_stage_it_stopped_in() {
    type Start = Box<dyn Fn(&Client) -> interweave_human_transport_client::ChangingAddresses>;
    let peer = stranger();
    let other = stranger();
    let one = line(&peer);
    let two = vec![line(&peer), line(&other)];
    let acts: Vec<(&str, Quiet, Start, AddressOutcome)> = vec![
        (
            "add one",
            Quiet::Add,
            Box::new({
                let one = one.clone();
                move |c: &Client| c.start_add_addresses(vec![one.clone()], STARTED)
            }),
            AddressOutcome::Added {
                peer: PeerAddress::peer_of(&one),
            },
        ),
        (
            "add several",
            Quiet::AddLines,
            Box::new({
                let two = two.clone();
                move |c: &Client| c.start_add_addresses(two.clone(), STARTED)
            }),
            AddressOutcome::AddedLines(
                two.iter()
                    .map(|l| interweave_human_transport_client::LineAdded {
                        added: true,
                        peer: PeerAddress::peer_of(l),
                    })
                    .collect(),
            ),
        ),
        (
            "remove",
            Quiet::Remove,
            Box::new({
                let one = one.clone();
                move |c: &Client| c.start_remove_address(one.clone(), STARTED)
            }),
            AddressOutcome::Unchanged,
        ),
    ];
    for (name, change, start, outcome) in &acts {
        for (quiet, want) in [
            (
                Quiet::Open,
                Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
            ),
            (
                *change,
                Err(AddressChangeFailure::Unconfirmed(
                    AddressProblem::Unavailable,
                )),
            ),
            (
                Quiet::List,
                Ok(AddressAnswer {
                    outcome: outcome.clone(),
                    list: Err(AddressProblem::Unavailable),
                }),
            ),
        ] {
            let (daemon, client) = stopped(&[quiet]);
            let mut act = start(&client);
            let answer = ends_at_the_bound(&daemon, |now| act.poll(now));
            assert_eq!(answer, want, "{name}, {quiet:?}");
            connection_dropped(&daemon, quiet);
        }
    }
}

/// Dropped before its end -- as a facade's close drops what it holds --
/// an act drops its connection with it.
#[test]
fn an_act_dropped_while_waited_for_drops_its_connection() {
    let (daemon, client) = stopped(&[Quiet::TrustSet]);
    let mut act = client.start_set_identity_trust(stranger(), true, STARTED);
    assert!(client.poll_set_identity_trust(&mut act, STARTED).is_none());
    assert_eq!(daemon.silence.opened.load(Ordering::SeqCst), 1);
    assert_eq!(daemon.silence.dropped.load(Ordering::SeqCst), 0);
    drop(act);
    assert_eq!(daemon.silence.dropped.load(Ordering::SeqCst), 1);
}

/// Poll `poll` once before the bound, answering nothing, then let the
/// daemon answer and poll at the bound.
fn answered_at_the_bound<T: std::fmt::Debug>(
    daemon: &Daemon,
    mut poll: impl FnMut(u64) -> Option<T>,
) -> T {
    let bound = STARTED + ADD_WAIT_MS;
    let early = poll(bound - 1);
    assert!(early.is_none(), "answered before its bound: {early:?}");
    daemon.silence.release.store(true, Ordering::SeqCst);
    poll(bound).expect("ended at its bound")
}

/// In the trust read and the changes, a connection that opens only at the
/// bound is not used: nothing more leaves past it, so no read and no
/// change reaches the daemon, and the act says what the stage it was in
/// leaves known. Mutation: the bound check removed from an act's opening
/// answer (`out_of_time` after `Answer(Ok(..))`): the act goes on to its
/// read or change, which this daemon answers in the same poll -- the
/// trust read answers its rows (`reads` is 2), a trust change
/// `MadeNotReadBack(Unavailable)` and an address change its outcome with
/// the list `Unavailable` (`changes` is 1) -- and the answer's assertion
/// fails.
#[test]
fn an_opening_answered_at_the_bound_sends_nothing() {
    let (daemon, client) = stopped(&[Quiet::OpenAtBound]);
    let mut act = client.start_identity_trust(STARTED);
    let answer = answered_at_the_bound(&daemon, |now| client.poll_identity_trust(&mut act, now));
    assert_eq!(answer, Err(TrustProblem::Unavailable));
    assert_eq!(daemon.silence.reads.load(Ordering::SeqCst), 0);

    let (daemon, client) = stopped(&[Quiet::OpenAtBound]);
    let mut act = client.start_set_identity_trust(stranger(), true, STARTED);
    let answer =
        answered_at_the_bound(&daemon, |now| client.poll_set_identity_trust(&mut act, now));
    assert_eq!(
        answer,
        Err(TrustSetFailure::NotMade(TrustProblem::Unavailable))
    );
    assert_eq!(daemon.silence.changes.load(Ordering::SeqCst), 0);

    let one = line(&stranger());
    let several = vec![line(&stranger()), line(&stranger())];
    for (name, ask) in [
        (
            "add one",
            Box::new(|c: &Client| c.start_add_addresses(vec![one.clone()], STARTED))
                as Box<dyn Fn(&Client) -> _>,
        ),
        (
            "add several",
            Box::new(|c: &Client| c.start_add_addresses(several.clone(), STARTED)),
        ),
        (
            "remove",
            Box::new(|c: &Client| c.start_remove_address(one.clone(), STARTED)),
        ),
    ] {
        let (daemon, client) = stopped(&[Quiet::OpenAtBound]);
        let mut act = ask(&client);
        let answer = answered_at_the_bound(&daemon, |now| act.poll(now));
        assert_eq!(
            answer,
            Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
            "{name}"
        );
        assert_eq!(daemon.silence.changes.load(Ordering::SeqCst), 0, "{name}");
    }
}

/// A change answered at the bound is not read back: the act says what is
/// known and asks the daemon nothing more. Mutation: the bound check
/// removed from a change's answer (`out_of_time` before the read-back's
/// start): the read-back is asked and answered in the same poll -- the
/// trust change answers its set (`reads` is 2, inbound and outbound), the
/// add its list (`reads` is 1) -- and the answer's assertion fails.
#[test]
fn a_change_answered_at_the_bound_is_not_read_back() {
    let (daemon, client) = stopped(&[Quiet::ChangeAtBound]);
    let mut act = client.start_set_identity_trust(stranger(), true, STARTED);
    let answer =
        answered_at_the_bound(&daemon, |now| client.poll_set_identity_trust(&mut act, now));
    assert_eq!(
        answer,
        Err(TrustSetFailure::MadeNotReadBack(TrustProblem::Unavailable))
    );
    assert_eq!(daemon.silence.reads.load(Ordering::SeqCst), 0);

    let one = line(&stranger());
    let (daemon, client) = stopped(&[Quiet::ChangeAtBound]);
    let mut act = client.start_add_addresses(vec![one], STARTED);
    let answer =
        answered_at_the_bound(&daemon, |now| act.poll(now)).expect("the change's own answer");
    assert_eq!(answer.list, Err(AddressProblem::Unavailable));
    assert_eq!(daemon.silence.reads.load(Ordering::SeqCst), 0);
}

/// Nothing is sent until an act's first poll: started and never polled,
/// it opens no connection.
#[test]
fn an_act_never_polled_sends_nothing() {
    let (daemon, client) = stopped(&[]);
    let act = client.start_add_addresses(vec![line(&stranger())], STARTED);
    drop(act);
    assert_eq!(daemon.silence.opened.load(Ordering::SeqCst), 0);
}

/// A daemon that answers ends every act at its first poll, with what the
/// awaited form answers on the same daemon: the polled form changes when
/// an answer is read, never what it says.
#[tokio::test]
async fn an_answering_daemon_ends_each_act_at_its_first_poll_as_the_awaited_form_answers() {
    let (_, client) = stopped(&[]);
    let peer = stranger();

    let mut act = client.start_set_identity_trust(peer.clone(), true, 0);
    let set = client
        .poll_set_identity_trust(&mut act, 0)
        .expect("answered at once")
        .expect("set");
    assert!(set.allows(&peer));
    let mut act = client.start_identity_trust(0);
    assert_eq!(
        client.poll_identity_trust(&mut act, 0),
        Some(client.identity_trust().await)
    );

    let mut act = client.start_add_addresses(vec![line(&peer)], 0);
    let added = act.poll(0).expect("answered at once").expect("added");
    assert_eq!(
        added.outcome,
        AddressOutcome::Added {
            peer: Some(peer.clone())
        }
    );
    assert_eq!(added.list, client.addresses().await);
    let mut act = client.start_addresses(0);
    assert_eq!(act.poll(0), Some(client.addresses().await));
    let mut act = client.start_own_addresses(0);
    assert_eq!(act.poll(0), Some(client.own_addresses().await));

    let lines = vec![line(&stranger()), line(&stranger())];
    let mut act = client.start_add_addresses(lines.clone(), 0);
    let several = act.poll(0).expect("answered at once").expect("added");
    assert!(matches!(several.outcome, AddressOutcome::AddedLines(_)));
    // Added already: the awaited form answers the same as a second add.
    let mut act = client.start_add_addresses(lines.clone(), 0);
    assert_eq!(act.poll(0), Some(client.add_addresses(lines).await));

    let mut act = client.start_remove_address(line(&peer), 0);
    let removed = act.poll(0).expect("answered at once").expect("removed");
    assert_eq!(removed.outcome, AddressOutcome::Removed);
    let mut act = client.start_remove_address(line(&peer), 0);
    assert_eq!(act.poll(0), Some(client.remove_address(line(&peer)).await));
}
