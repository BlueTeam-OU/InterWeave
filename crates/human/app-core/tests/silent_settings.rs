// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The settings commands -- the trust read and change, the address list,
//! the own addresses, an add, a remove -- against a daemon stopped with
//! its socket open, which takes a call and never answers. The facade side
//! starts each as an act and never awaits it: a command not answered at
//! once is told nothing by its execute, the facade's other commands and
//! turns go on, and the first turn at or past `ADD_WAIT_MS` from the
//! command tells its answer, naming the stage it stopped in, then its
//! `Done`. Each test runs on a thread of its own and is waited for with
//! `recv_timeout`, so a mutant that awaits the daemon fails rather than
//! hanging the suite.
//!
//! Every key here is TEST-ONLY (`interweave_test_support::endpoint_keys`).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use interweave_human_app_core::{
    Command, FacadeSide, Roster, RosterConfig, SETTINGS_ACT_CAP, Update,
};
use interweave_human_client_api::{
    AddressChangeFailure, AddressProblem, TrustProblem, TrustSetFailure,
};
use interweave_human_store::{HumanStore, StoreOptions};
use interweave_human_transport_client::{ADD_WAIT_MS, ClientConfig, TransportClient};
use interweave_human_ui_model::TrustChange;
use interweave_local_client_api::{
    AddressChange, AddressesChange, AdminBinding, AdminCapability, AdminPort, AdminStatus,
    BootstrapAddress, EndpointAdminView, EndpointTrustView, Generation, LocalAdminPort,
    OwnAddresses, TrustAdminView, TrustDirection, TrustSeed,
};
use interweave_local_client_fake::{FakeAdmin, FakeConfig, FakeEndpoint, FakeNetwork, FakeNode};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{EndpointId, TransportError, TransportIdentity};

const WALL: u64 = 1_786_600_000_000;

fn wall() -> u64 {
    WALL
}

fn human() -> EndpointId {
    endpoint_id("human")
}

fn second() -> EndpointId {
    endpoint_id("second")
}

/// A call the stopped daemon takes and never answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Quiet {
    /// A read of one member of an identity's trust set.
    TrustRead,
    /// An identity's trust change.
    TrustSet,
    /// The address list.
    List,
}

/// What the stopped daemon does not answer, and what was asked of it.
#[derive(Default)]
struct Silence {
    quiet: Mutex<BTreeSet<Quiet>>,
    /// Connections opened holding `admin.trust` or `admin.peers`.
    opened: AtomicUsize,
    /// Such connections dropped.
    dropped: AtomicUsize,
}

impl Silence {
    fn quiet(&self, call: Quiet) -> bool {
        self.quiet.lock().unwrap().contains(&call)
    }
}

#[derive(Clone)]
struct Daemon {
    node: FakeNode,
    silence: Arc<Silence>,
}

impl Daemon {
    fn opened(&self) -> usize {
        self.silence.opened.load(Ordering::SeqCst)
    }

    fn dropped(&self) -> usize {
        self.silence.dropped.load(Ordering::SeqCst)
    }
}

/// The fake node's admin port, but for the calls the stopped daemon
/// takes and never answers.
struct Port {
    inner: FakeAdmin,
    silence: Arc<Silence>,
    /// Whether it holds `admin.trust` or `admin.peers`: a settings act's.
    settings: bool,
}

impl Drop for Port {
    fn drop(&mut self) {
        if self.settings {
            self.silence.dropped.fetch_add(1, Ordering::SeqCst);
        }
    }
}

impl Port {
    async fn taken(&self, call: Quiet) {
        if self.silence.quiet(call) {
            std::future::pending::<()>().await;
        }
    }
}

impl AdminBinding for Daemon {
    type Admin = Port;

    fn admin(
        &self,
        capabilities: BTreeSet<AdminCapability>,
    ) -> impl Future<Output = Result<Port, TransportError>> + Send {
        let settings = capabilities.contains(&AdminCapability::Trust)
            || capabilities.contains(&AdminCapability::Peers);
        let node = self.node.clone();
        let silence = Arc::clone(&self.silence);
        async move {
            let inner = AdminBinding::admin(&node, capabilities).await?;
            if settings {
                silence.opened.fetch_add(1, Ordering::SeqCst);
            }
            Ok(Port {
                inner,
                silence,
                settings,
            })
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
    ) -> Result<interweave_local_client_api::TrustChange, TransportError> {
        self.inner.set_trust(peer, allowed).await
    }
    async fn endpoint_trust(
        &self,
        endpoint: EndpointId,
        direction: TrustDirection,
    ) -> Result<EndpointTrustView, TransportError> {
        self.taken(Quiet::TrustRead).await;
        self.inner.endpoint_trust(endpoint, direction).await
    }
    async fn set_endpoint_trust(
        &self,
        endpoint: EndpointId,
        peer: TransportIdentity,
        allowed: bool,
    ) -> Result<interweave_local_client_api::TrustChange, TransportError> {
        self.taken(Quiet::TrustSet).await;
        self.inner.set_endpoint_trust(endpoint, peer, allowed).await
    }
    async fn seed_endpoint_trust(&self, endpoint: EndpointId) -> Result<TrustSeed, TransportError> {
        self.inner.seed_endpoint_trust(endpoint).await
    }
    async fn add_bootstrap_address(
        &self,
        address: String,
    ) -> Result<AddressChange, TransportError> {
        self.inner.add_bootstrap_address(address).await
    }
    async fn add_bootstrap_addresses(
        &self,
        addresses: Vec<String>,
    ) -> Result<AddressesChange, TransportError> {
        self.inner.add_bootstrap_addresses(addresses).await
    }
    async fn remove_bootstrap_address(
        &self,
        address: String,
    ) -> Result<AddressChange, TransportError> {
        self.inner.remove_bootstrap_address(address).await
    }
    async fn bootstrap_addresses(&self) -> Result<Vec<BootstrapAddress>, TransportError> {
        self.taken(Quiet::List).await;
        self.inner.bootstrap_addresses().await
    }
    async fn own_addresses(&self) -> Result<OwnAddresses, TransportError> {
        self.inner.own_addresses().await
    }
    async fn shutdown(&self, grace: Duration) -> Result<(), TransportError> {
        self.inner.shutdown(grace).await
    }
}

fn peer() -> TransportIdentity {
    ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id")
}

/// A node holding `endpoints`, and a daemon over it taking `quiet` and
/// never answering it.
fn stopped(endpoints: &[EndpointId], quiet: &[Quiet]) -> (FakeNode, Daemon) {
    let config = || FakeConfig {
        peer: peer(),
        endpoints: endpoints
            .iter()
            .map(|e| FakeEndpoint::open(e.clone(), false))
            .collect(),
        default_endpoint: endpoints.first().cloned(),
        queue_bound: 16,
    };
    let node = FakeNetwork::pair(config(), config()).0;
    let daemon = Daemon {
        node: node.clone(),
        silence: Arc::new(Silence {
            quiet: Mutex::new(quiet.iter().copied().collect()),
            ..Silence::default()
        }),
    };
    (node, daemon)
}

fn side(node: &FakeNode, daemon: &Daemon) -> FacadeSide<FakeNode, Daemon> {
    let client = TransportClient::new(
        node.clone(),
        daemon.clone(),
        HumanStore::open_in_memory(&human(), StoreOptions::default()).expect("store"),
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![human()],
            channels: Vec::new(),
            max_payload_bytes: 49_152,
        },
        Box::new(wall),
        0,
    )
    .expect("an empty store");
    FacadeSide::new(client, wall)
}

/// Run `body` on a thread of its own, on a runtime of its own, and wait
/// for it: a body that waits for the stopped daemon never ends, and the
/// wait says so.
fn within<F: Future<Output = ()>>(body: impl FnOnce() -> F + Send + 'static) {
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        runtime.block_on(body());
        let _ = done.send(());
    });
    finished
        .recv_timeout(Duration::from_secs(60))
        .expect("nothing waited for the stopped daemon");
}

/// Whether `updates` tell anything of `command`: its answer, its `Done`
/// or its `Failed`.
fn tells(updates: &[Update], command: &Command) -> bool {
    updates.iter().any(|u| match u {
        Update::Done(c) | Update::Failed { command: c, .. } => c == command,
        Update::TrustRead(_) => *command == Command::ReadTrust,
        Update::TrustSet { change, .. } => *command == Command::SetTrust(change.clone()),
        Update::AddressesRead(_) => *command == Command::ReadAddresses,
        _ => false,
    })
}

/// What of `updates` is the settings commands' answers and `Done`s, in
/// order.
fn settings_told(updates: &[Update]) -> Vec<Update> {
    updates
        .iter()
        .filter(|u| {
            matches!(
                u,
                Update::TrustRead(_)
                    | Update::TrustSet { .. }
                    | Update::AddressesRead(_)
                    | Update::OwnAddressesRead(_)
                    | Update::AddressesAdded { .. }
                    | Update::AddressRemoved { .. }
                    | Update::Done(
                        Command::ReadTrust
                            | Command::SetTrust(_)
                            | Command::ReadAddresses
                            | Command::ReadOwnAddresses
                            | Command::AddAddresses(_)
                            | Command::RemoveAddress(_)
                    )
            )
        })
        .cloned()
        .collect()
}

/// When the commands are carried out.
const ASKED: u64 = 1_000;

/// A trust read and an address list the daemon takes and never answers
/// hold no command and no turn: their execute tells nothing of them,
/// another command is carried out and answered meanwhile, and each turn
/// before the bound tells nothing of them either; the first turn at
/// `ADD_WAIT_MS` from the commands tells each answer, `Unavailable`, then
/// its `Done`, in the order they were carried out -- the list, queued
/// behind the read until its own bound, as not sent. Mutations: the
/// commands awaited inside execute, as before (the wait runs out); the
/// held acts never polled by the turn (nothing told at the bound).
#[test]
fn a_settings_command_never_answered_holds_nothing_and_ends_at_its_bound() {
    within(|| async {
        let (node, daemon) = stopped(&[human()], &[Quiet::TrustRead, Quiet::List]);
        let mut side = side(&node, &daemon);
        let _ = side.start().expect("a start");
        let _ = side.turn(0).await;
        let trust = side.execute(Command::ReadTrust, ASKED).await;
        assert!(!tells(&trust, &Command::ReadTrust), "{trust:?}");
        let list = side.execute(Command::ReadAddresses, ASKED).await;
        assert!(!tells(&list, &Command::ReadAddresses), "{list:?}");
        assert_eq!(daemon.opened(), 1, "the premise: the read was asked");
        assert_eq!(side.settings_acts_held(), 2, "the list queued behind it");
        // Other work goes on.
        let other = side.execute(Command::RecheckStorage, ASKED + 1).await;
        assert_eq!(other.last(), Some(&Update::Done(Command::RecheckStorage)));
        let bound = ASKED + ADD_WAIT_MS;
        let mut now = ASKED + 1_000;
        while now < bound {
            let turned = side.turn(now).await;
            assert_eq!(settings_told(&turned), [], "told at {now}");
            now += 1_000;
        }
        let turned = side.turn(bound - 1).await;
        assert_eq!(settings_told(&turned), [], "told a millisecond early");
        assert_eq!(daemon.dropped(), 0, "the connections held while waited for");
        let turned = side.turn(bound).await;
        assert_eq!(
            settings_told(&turned),
            [
                Update::TrustRead(Err(TrustProblem::Unavailable)),
                Update::Done(Command::ReadTrust),
                Update::AddressesRead(Err(AddressProblem::Unavailable)),
                Update::Done(Command::ReadAddresses),
            ]
        );
        assert_eq!(
            (daemon.opened(), daemon.dropped()),
            (1, 1),
            "the read's connection dropped with it; none opened for the list"
        );
        let later = side.turn(bound + 1_000).await;
        assert_eq!(settings_told(&later), [], "told once");
    });
}

/// A trust change sent and never answered is told `Unconfirmed` at its
/// bound -- it may have reached the daemon -- then its `Done`. Mutation:
/// the set's stage answered `NotMade` at the bound.
#[test]
fn a_trust_change_sent_and_never_answered_is_unconfirmed_at_its_bound() {
    within(|| async {
        let (node, daemon) = stopped(&[human()], &[Quiet::TrustSet]);
        let mut side = side(&node, &daemon);
        let _ = side.start().expect("a start");
        let change = TrustChange {
            peer: peer(),
            allowed: true,
        };
        let command = Command::SetTrust(change.clone());
        let executed = side.execute(command.clone(), ASKED).await;
        assert!(!tells(&executed, &command), "{executed:?}");
        let early = side.turn(ASKED + ADD_WAIT_MS - 1).await;
        assert!(!tells(&early, &command), "{early:?}");
        let turned = side.turn(ASKED + ADD_WAIT_MS).await;
        assert_eq!(
            settings_told(&turned),
            [
                Update::TrustSet {
                    change,
                    answer: Err(TrustSetFailure::Unconfirmed(TrustProblem::Unavailable)),
                },
                Update::Done(command),
            ]
        );
    });
}

/// A daemon that answers at once is told by the execute itself, the
/// answer then its `Done`, as before the acts were polled; nothing is
/// held for a turn.
#[test]
fn a_settings_command_answered_at_once_is_told_by_its_execute_with_its_done() {
    within(|| async {
        let (node, daemon) = stopped(&[human()], &[]);
        let mut side = side(&node, &daemon);
        let _ = side.start().expect("a start");
        let executed = side.execute(Command::ReadAddresses, ASKED).await;
        let told = settings_told(&executed);
        assert!(
            matches!(
                told.as_slice(),
                [
                    Update::AddressesRead(Ok(_)),
                    Update::Done(Command::ReadAddresses)
                ]
            ),
            "{told:?}"
        );
        assert_eq!(executed.last(), Some(&Update::Done(Command::ReadAddresses)));
        assert_eq!(daemon.dropped(), 1, "its connection closed with the answer");
        let turned = side.turn(ASKED + ADD_WAIT_MS).await;
        assert_eq!(settings_told(&turned), [], "nothing held");
    });
}

/// Past `SETTINGS_ACT_CAP` acts held, a settings command sends nothing
/// and is answered at once as not sent, with its `Done`: a change
/// `NotMade(Unavailable)`, a read `Unavailable`. Mutation: the cap
/// removed (the ninth act is queued, nothing answered, nine held); each
/// of the six arms of `not_sent` answering another class. The cap counts
/// the queued acts with the running one: one connection is open for all
/// of them, which `opened` checks as a premise, not as the cap.
#[test]
fn past_the_cap_a_settings_command_sends_nothing_and_is_answered_not_sent() {
    within(|| async {
        let (node, daemon) = stopped(&[human()], &[Quiet::TrustSet, Quiet::List]);
        let mut side = side(&node, &daemon);
        let _ = side.start().expect("a start");
        for _ in 0..SETTINGS_ACT_CAP {
            let command = Command::SetTrust(TrustChange {
                peer: peer(),
                allowed: true,
            });
            let executed = side.execute(command.clone(), ASKED).await;
            assert!(!tells(&executed, &command), "held: {executed:?}");
        }
        assert_eq!(side.settings_acts_held(), SETTINGS_ACT_CAP, "the premise");
        assert_eq!(
            daemon.opened(),
            1,
            "the premise: one running, the rest queued"
        );
        let change = TrustChange {
            peer: peer(),
            allowed: true,
        };
        let past = side.execute(Command::SetTrust(change.clone()), ASKED).await;
        assert_eq!(
            settings_told(&past),
            [
                Update::TrustSet {
                    change: change.clone(),
                    answer: Err(TrustSetFailure::NotMade(TrustProblem::Unavailable)),
                },
                Update::Done(Command::SetTrust(change)),
            ]
        );
        let read = side.execute(Command::ReadAddresses, ASKED).await;
        assert_eq!(
            settings_told(&read),
            [
                Update::AddressesRead(Err(AddressProblem::Unavailable)),
                Update::Done(Command::ReadAddresses),
            ]
        );
        let lines = vec!["/ip4/192.168.1.20/tcp/4001".to_owned()];
        let add = side
            .execute(Command::AddAddresses(lines.clone()), ASKED)
            .await;
        assert_eq!(
            settings_told(&add),
            [
                Update::AddressesAdded {
                    lines: lines.clone(),
                    answer: Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
                },
                Update::Done(Command::AddAddresses(lines)),
            ]
        );
        let trust = side.execute(Command::ReadTrust, ASKED).await;
        assert_eq!(
            settings_told(&trust),
            [
                Update::TrustRead(Err(TrustProblem::Unavailable)),
                Update::Done(Command::ReadTrust),
            ]
        );
        let own = side.execute(Command::ReadOwnAddresses, ASKED).await;
        assert_eq!(
            settings_told(&own),
            [
                Update::OwnAddressesRead(Err(AddressProblem::Unavailable)),
                Update::Done(Command::ReadOwnAddresses),
            ]
        );
        let address = "/ip4/192.168.1.20/tcp/4001".to_owned();
        let removed = side
            .execute(Command::RemoveAddress(address.clone()), ASKED)
            .await;
        assert_eq!(
            settings_told(&removed),
            [
                Update::AddressRemoved {
                    address: address.clone(),
                    answer: Err(AddressChangeFailure::NotMade(AddressProblem::Unavailable)),
                },
                Update::Done(Command::RemoveAddress(address)),
            ]
        );
        assert_eq!(
            daemon.opened(),
            1,
            "the premise: only the running act holds a connection"
        );
        assert_eq!(
            side.settings_acts_held(),
            SETTINGS_ACT_CAP,
            "none past it held"
        );
    });
}

/// A Remove's close drops every settings act held too, as a close does.
/// Mutation: `close_for_remove` stops clearing them (none dropped).
#[test]
fn a_close_for_remove_drops_the_settings_acts_held() {
    within(|| async {
        let (node, daemon) = stopped(&[human()], &[Quiet::TrustRead, Quiet::List]);
        let mut side = side(&node, &daemon);
        let _ = side.start().expect("a start");
        let _ = side.execute(Command::ReadTrust, ASKED).await;
        let _ = side.execute(Command::ReadAddresses, ASKED).await;
        assert_eq!((daemon.opened(), daemon.dropped()), (1, 0));
        assert_eq!(side.settings_acts_held(), 2, "one running, one queued");
        side.close_for_remove().await;
        assert_eq!(daemon.dropped(), 1, "dropped with the close for remove");
        assert_eq!(side.settings_acts_held(), 0, "the queued one too");
    });
}

/// A close drops every settings act held, closing its connection, and
/// tells nothing of it. Mutation: the close leaves them held (no
/// connection dropped).
#[test]
fn a_close_drops_the_settings_acts_held() {
    within(|| async {
        let (node, daemon) = stopped(&[human()], &[Quiet::TrustRead, Quiet::List]);
        let mut side = side(&node, &daemon);
        let _ = side.start().expect("a start");
        let _ = side.execute(Command::ReadTrust, ASKED).await;
        let _ = side.execute(Command::ReadAddresses, ASKED).await;
        assert_eq!((daemon.opened(), daemon.dropped()), (1, 0));
        assert_eq!(side.settings_acts_held(), 2, "one running, one queued");
        side.close().await;
        assert_eq!(daemon.dropped(), 1, "dropped with the close");
        assert_eq!(side.settings_acts_held(), 0, "the queued one too");
    });
}

/// A facade runs one settings act at a time: a trust read never answered
/// and an address list behind it open one connection between them until
/// the read ends at its bound; that turn then starts the list, which the
/// daemon answers at once, and tells both, in the order asked. The daemon
/// admits few administrative connections, and acts held at once crowded
/// out an add on CI (#802). Mutation: every held act polled at each turn,
/// as before (a second connection at the first turn, the list told
/// before the read).
#[test]
fn settings_acts_run_one_at_a_time_in_the_order_asked() {
    within(|| async {
        let (node, daemon) = stopped(&[human()], &[Quiet::TrustRead]);
        let mut side = side(&node, &daemon);
        let _ = side.start().expect("a start");
        let _ = side.turn(0).await;
        let trust = side.execute(Command::ReadTrust, ASKED).await;
        assert_eq!(settings_told(&trust), [], "the read held");
        let list = side.execute(Command::ReadAddresses, ASKED + 1).await;
        assert_eq!(settings_told(&list), [], "the list queued");
        assert_eq!(daemon.opened(), 1, "one connection after both executes");
        let bound = ASKED + ADD_WAIT_MS;
        let mut now = ASKED + 1_000;
        while now < bound {
            let turned = side.turn(now).await;
            assert_eq!(settings_told(&turned), [], "told at {now}");
            assert_eq!(daemon.opened(), 1, "a second connection at {now}");
            now += 1_000;
        }
        let turned = side.turn(bound).await;
        let told = settings_told(&turned);
        assert!(
            matches!(
                told.as_slice(),
                [
                    Update::TrustRead(Err(TrustProblem::Unavailable)),
                    Update::Done(Command::ReadTrust),
                    Update::AddressesRead(Ok(_)),
                    Update::Done(Command::ReadAddresses),
                ]
            ),
            "{told:?}"
        );
        assert_eq!(
            (daemon.opened(), daemon.dropped()),
            (2, 2),
            "the list's connection opened once the read's was dropped"
        );
        assert_eq!(side.settings_acts_held(), 0);
    });
}

/// An act queued behind one that holds the line until past the queued
/// act's own bound is answered not sent at the turn the line clears --
/// a change `NotMade(Unavailable)` -- with its `Done`, and never polled:
/// no connection is opened for it. Its bound runs from its command, not
/// from when it reaches the front. Mutation: the queued act polled on
/// its turn whatever its bound (a second connection opened).
#[test]
fn a_queued_act_whose_bound_passed_in_line_is_answered_not_sent() {
    within(|| async {
        let (node, daemon) = stopped(&[human()], &[Quiet::TrustRead, Quiet::TrustSet]);
        let mut side = side(&node, &daemon);
        let _ = side.start().expect("a start");
        let _ = side.turn(0).await;
        let _ = side.execute(Command::ReadTrust, ASKED).await;
        let change = TrustChange {
            peer: peer(),
            allowed: true,
        };
        let set = side
            .execute(Command::SetTrust(change.clone()), ASKED + 5)
            .await;
        assert_eq!(settings_told(&set), [], "queued");
        assert_eq!(daemon.opened(), 1, "the premise: the read alone opened");
        // The first turn comes late: past the read's bound and the set's.
        let turned = side.turn(ASKED + 5 + ADD_WAIT_MS + 10).await;
        assert_eq!(
            settings_told(&turned),
            [
                Update::TrustRead(Err(TrustProblem::Unavailable)),
                Update::Done(Command::ReadTrust),
                Update::TrustSet {
                    change: change.clone(),
                    answer: Err(TrustSetFailure::NotMade(TrustProblem::Unavailable)),
                },
                Update::Done(Command::SetTrust(change)),
            ]
        );
        assert_eq!(daemon.opened(), 1, "nothing opened for the set");
        assert_eq!(side.settings_acts_held(), 0);
    });
}

/// Whether `update` is `command`'s answer.
fn answers(update: &Update, command: &Command) -> bool {
    match (update, command) {
        (Update::TrustRead(_), Command::ReadTrust)
        | (Update::AddressesRead(_), Command::ReadAddresses)
        | (Update::OwnAddressesRead(_), Command::ReadOwnAddresses) => true,
        (Update::TrustSet { change, .. }, Command::SetTrust(asked)) => change == asked,
        (Update::AddressesAdded { lines, .. }, Command::AddAddresses(asked)) => lines == asked,
        (Update::AddressRemoved { address, .. }, Command::RemoveAddress(asked)) => address == asked,
        _ => false,
    }
}

/// A daemon that answers at once: a burst of every settings command,
/// carried out at one moment, is told in the order carried out, each
/// command's answer then its `Done`, by its execute or by the turn after,
/// and nothing is left held. Mutation: an act within its bound answered
/// not sent (the bound check inverted).
#[test]
fn a_burst_answered_at_once_is_told_in_order_by_execute_or_the_next_turn() {
    within(|| async {
        let (node, daemon) = stopped(&[human()], &[]);
        let mut side = side(&node, &daemon);
        let _ = side.start().expect("a start");
        let _ = side.turn(0).await;
        let address = "/ip4/192.168.1.20/tcp/4001".to_owned();
        let commands = [
            Command::ReadTrust,
            Command::SetTrust(TrustChange {
                peer: peer(),
                allowed: true,
            }),
            Command::ReadAddresses,
            Command::AddAddresses(vec![address.clone()]),
            Command::ReadOwnAddresses,
            Command::RemoveAddress(address),
            Command::ReadTrust,
        ];
        let mut told = Vec::new();
        for command in &commands {
            told.extend(settings_told(&side.execute(command.clone(), ASKED).await));
        }
        told.extend(settings_told(&side.turn(ASKED + 1).await));
        assert_eq!(side.settings_acts_held(), 0, "nothing held: {told:?}");
        assert_eq!(told.len(), 2 * commands.len(), "{told:?}");
        for (command, pair) in commands.iter().zip(told.chunks(2)) {
            assert!(answers(&pair[0], command), "{command:?}: {pair:?}");
            assert!(
                matches!(
                    &pair[0],
                    Update::TrustRead(Ok(_))
                        | Update::TrustSet { answer: Ok(_), .. }
                        | Update::AddressesRead(Ok(_))
                        | Update::AddressesAdded { answer: Ok(_), .. }
                        | Update::OwnAddressesRead(Ok(_))
                        | Update::AddressRemoved { answer: Ok(_), .. }
                ),
                "sent and answered: {pair:?}"
            );
            assert_eq!(pair[1], Update::Done(command.clone()), "{told:?}");
        }
        assert_eq!(daemon.opened(), daemon.dropped(), "every connection closed");
    });
}

/// Through the roster, as the desktop and Android drive it: a settings
/// command of an identity not in front, never answered, is told nothing
/// by its execute while the front identity's command is answered at once
/// to the front, and the first turn at its bound routes its answer and
/// its `Done` to that identity and to no other.
#[test]
fn through_the_roster_a_held_act_is_told_to_its_own_identity() {
    within(|| async {
        let (node, daemon) = stopped(&[human(), second()], &[Quiet::TrustRead]);
        let mut roster = Roster::new(
            RosterConfig {
                client_kind: "human-client".to_owned(),
                endpoints: vec![human(), second()],
                channels: Vec::new(),
                max_payload_bytes: 49_152,
                others: vec![second()],
                default: Some(human()),
                aliases: BTreeMap::new(),
            },
            HumanStore::open_in_memory(&human(), StoreOptions::default()).expect("store"),
            |_| (node.clone(), daemon.clone()),
            wall,
            0,
        )
        .expect("a roster");
        assert_eq!(roster.front(), &human());
        let _ = roster.turn(0).await;
        let routed = roster
            .execute(&second(), Command::ReadTrust, ASKED)
            .await
            .expect("held");
        for (_, updates) in &routed {
            assert!(!tells(updates, &Command::ReadTrust), "{routed:?}");
        }
        let front = roster
            .execute(&human(), Command::ReadAddresses, ASKED)
            .await
            .expect("held");
        let told: Vec<(EndpointId, Vec<Update>)> = front
            .into_iter()
            .map(|(identity, updates)| (identity, settings_told(&updates)))
            .filter(|(_, told)| !told.is_empty())
            .collect();
        assert!(
            matches!(
                told.as_slice(),
                [(identity, updates)] if *identity == human() && matches!(
                    updates.as_slice(),
                    [Update::AddressesRead(Ok(_)), Update::Done(Command::ReadAddresses)]
                )
            ),
            "{told:?}"
        );
        let early = roster.turn(ASKED + ADD_WAIT_MS - 1).await;
        for (_, updates) in &early {
            assert!(!tells(updates, &Command::ReadTrust), "{early:?}");
        }
        let turned = roster.turn(ASKED + ADD_WAIT_MS).await;
        let told: Vec<(EndpointId, Vec<Update>)> = turned
            .into_iter()
            .map(|(identity, updates)| (identity, settings_told(&updates)))
            .filter(|(_, told)| !told.is_empty())
            .collect();
        assert_eq!(
            told,
            [(
                second(),
                vec![
                    Update::TrustRead(Err(TrustProblem::Unavailable)),
                    Update::Done(Command::ReadTrust),
                ]
            )]
        );
    });
}

/// A hold file of this process's own, made or not by the test.
fn peers_hold_file(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "interweave-peers-hold-{}-{name}",
        std::process::id()
    ))
}

/// What of `updates` is the settings answers and every `Done`, in order.
fn change_told(updates: &[Update]) -> Vec<Update> {
    updates
        .iter()
        .filter(|u| {
            matches!(
                u,
                Update::AddressesRead(_)
                    | Update::OwnAddressesRead(_)
                    | Update::AddressesAdded { .. }
                    | Update::AddressRemoved { .. }
                    | Update::Done(_)
            )
        })
        .cloned()
        .collect()
}

/// A side over an answering daemon, holding address answers while
/// `file` exists.
fn holding_side(file: &std::path::Path) -> (Daemon, FacadeSide<FakeNode, Daemon>) {
    let (node, daemon) = stopped(&[human()], &[]);
    let mut side = side(&node, &daemon);
    let _ = side.start().expect("a start");
    side.hold_peers_answers_while(Some(file.to_path_buf()));
    (daemon, side)
}

/// The run both change cases share: with the file there, `change` is sent
/// and answered by the daemon but told nothing, nor its `Done`, by its
/// execute or any turn; a read behind it is not started (no connection
/// opens for it, nothing told); once the file is gone the next turn tells
/// the change's answer then its `Done`, then the read's, in that turn.
async fn a_held_change_waits_for_its_file(
    name: &str,
    change: Command,
    held_is: fn(&Update) -> bool,
) {
    let file = peers_hold_file(name);
    std::fs::write(&file, b"").expect("a hold file");
    let (daemon, mut side) = holding_side(&file);
    let executed = side.execute(change.clone(), ASKED).await;
    assert_eq!(change_told(&executed), [], "held at execute: {executed:?}");
    let opened = daemon.opened();
    assert_eq!(opened, 1, "the write was sent on one connection");
    let read = side.execute(Command::ReadAddresses, ASKED).await;
    assert_eq!(change_told(&read), [], "the read waits behind: {read:?}");
    assert_eq!(daemon.opened(), opened, "the read is not started");
    for at in [ASKED + 1, ASKED + ADD_WAIT_MS - 2] {
        let turned = side.turn(at).await;
        assert_eq!(change_told(&turned), [], "held at {at}: {turned:?}");
    }
    assert_eq!(side.settings_acts_held(), 2);
    std::fs::remove_file(&file).expect("the file removed");
    let turned = side.turn(ASKED + ADD_WAIT_MS - 1).await;
    let told = change_told(&turned);
    assert_eq!(told.len(), 4, "{told:?}");
    assert!(held_is(&told[0]), "{told:?}");
    assert_eq!(told[1], Update::Done(change), "{told:?}");
    assert!(matches!(told[2], Update::AddressesRead(Ok(_))), "{told:?}");
    assert_eq!(told[3], Update::Done(Command::ReadAddresses), "{told:?}");
    assert_eq!(side.settings_acts_held(), 0);
    assert_eq!(daemon.opened(), daemon.dropped(), "every connection closed");
}

/// A Remove's answer is held while the hook's file exists, its write sent
/// once and a read queued behind it not started; the file removed, the
/// answer, its `Done` and the read are told. Mutations: the hold never
/// released; the hold ignoring the file; the Remove arm left out.
#[test]
fn a_held_remove_tells_nothing_and_blocks_what_is_behind_until_the_file_goes() {
    within(|| async {
        a_held_change_waits_for_its_file(
            "remove",
            Command::RemoveAddress("/ip4/192.168.1.20/tcp/4001".to_owned()),
            |u| matches!(u, Update::AddressRemoved { .. }),
        )
        .await;
    });
}

/// The same for an add. Mutation: the Add arm left out of the hold.
#[test]
fn a_held_add_tells_nothing_and_blocks_what_is_behind_until_the_file_goes() {
    within(|| async {
        a_held_change_waits_for_its_file(
            "add",
            Command::AddAddresses(vec!["/ip4/192.168.1.20/tcp/4001".to_owned()]),
            |u| matches!(u, Update::AddressesAdded { .. }),
        )
        .await;
    });
}

/// A read is never held: answered by its execute with the file there.
/// Mutation: the hold applied to every settings act.
#[test]
fn a_read_is_answered_at_once_with_the_hold_file_there() {
    within(|| async {
        let file = peers_hold_file("read");
        std::fs::write(&file, b"").expect("a hold file");
        let (_daemon, mut side) = holding_side(&file);
        for command in [
            Command::ReadAddresses,
            Command::ReadOwnAddresses,
            Command::ReadTrust,
        ] {
            let executed = side.execute(command.clone(), ASKED).await;
            assert_eq!(
                executed.last(),
                Some(&Update::Done(command)),
                "{executed:?}"
            );
        }
        std::fs::remove_file(&file).expect("the file removed");
    });
}

/// No file there, or none named: a change is told at once, as without
/// the hook. Mutation: a named file's absence counted as held.
#[test]
fn with_no_hold_file_present_an_address_change_is_answered_at_once() {
    within(|| async {
        let address = "/ip4/192.168.1.20/tcp/4001".to_owned();
        let absent = peers_hold_file("absent");
        let (_daemon, mut side) = holding_side(&absent);
        let add = Command::AddAddresses(vec![address.clone()]);
        let executed = side.execute(add.clone(), ASKED).await;
        assert_eq!(executed.last(), Some(&Update::Done(add)));
        side.hold_peers_answers_while(None);
        let remove = Command::RemoveAddress(address);
        let removed = side.execute(remove.clone(), ASKED).await;
        assert_eq!(removed.last(), Some(&Update::Done(remove)));
    });
}

/// Past `PEERS_ANSWER_HOLD_LIMIT` from the answer, the file still there,
/// the next turn releases the answer and `Done`. Mutation: the limit
/// ignored (held on forever).
#[test]
fn a_held_answer_is_released_past_the_limit_with_the_file_still_there() {
    within(|| async {
        let file = peers_hold_file("limit");
        std::fs::write(&file, b"").expect("a hold file");
        let (_daemon, mut side) = holding_side(&file);
        let command = Command::AddAddresses(vec!["/ip4/192.168.1.20/tcp/4001".to_owned()]);
        let _ = side.execute(command.clone(), ASKED).await;
        let limit = u64::try_from(
            interweave_human_app_core::test_hooks::PEERS_ANSWER_HOLD_LIMIT.as_millis(),
        )
        .expect("fits");
        let early = side.turn(ASKED + limit - 1).await;
        assert_eq!(change_told(&early), [], "{early:?}");
        let turned = side.turn(ASKED + limit).await;
        let told = change_told(&turned);
        assert!(matches!(told[0], Update::AddressesAdded { .. }), "{told:?}");
        assert_eq!(told[1], Update::Done(command));
        std::fs::remove_file(&file).expect("the file removed");
    });
}
