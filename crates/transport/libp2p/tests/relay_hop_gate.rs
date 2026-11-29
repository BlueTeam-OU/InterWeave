// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! `RELAY.md` §8's served-address gate over real sockets, with the
//! PRODUCTION server field (`relay_server_driver::build_behaviour`) in a
//! bare Swarm and the crate's own relay client as the requester.
//!
//! Why a bare Swarm and not the runtime: the gate opens on a confirmed
//! direct external address or a declared one, and the runtime's only
//! source of the first is the AutoNAT verdict -- which loopback and a
//! private range can never produce (`is_probeable_address` takes a
//! public literal only). Here the Swarm is told the address directly,
//! exactly as the AutoNAT adapter's `publish` tells it, and the
//! withheld set as the adapter's `sync_withheld` tells it, so the gate
//! is driven through the inputs it reads.
//! `tests/connectivity/tests/relay_server.rs` pins the runtime's side:
//! retention, and the gate SHUT on loopback with nothing declared.
//!
//! Proved here:
//! - shut with no external address: a reservation is refused as an
//!   unsupported protocol (`ReserveError::Unsupported`), the server
//!   never sees the request, and Identify advertises no hop;
//! - a relay-derived circuit address does not open it;
//! - a direct address opens it: advertised to a client ALREADY
//!   connected with no traffic of its own (Identify's address-change
//!   notification polls the connection; `hop_gate`'s module note), and the reservation granted carries that address --
//!   the control for every refusal above;
//! - expiring it shuts the gate PER REQUEST: the renewal on the
//!   connection opened while it was open is refused, the connection
//!   kept;
//! - with the gate open, the per-peer and global ceilings are exact and
//!   a peer in no trust set is offered nothing;
//! - the gate's SECOND reading: a hop stream negotiated while the gate
//!   was open, whose RESERVE arrives after it shut, is answered nothing
//!   and counted in `refused_late` -- beside the same request on an
//!   open gate, answered with a status (the control);
//! - an operator-DECLARED address (ADR-0035, A 2026-11-29) opens the
//!   gate from start with no confirmed address and rides the grant, is
//!   none of the Swarm's external addresses and in no Identify listen
//!   address the client receives, is reported `Declared` and never
//!   `Verified`, shuts the gate while withheld and reopens it when
//!   released, and opens nothing for a stranger.

#![allow(clippy::expect_used, clippy::panic)]

use std::collections::{BTreeSet, HashSet};
use std::time::Duration;

use futures::StreamExt as _;
use interweave_transport_api::TransportIdentity;
use interweave_transport_libp2p::hop_gate::{HopCounters, Served, ServedSource};
use interweave_transport_libp2p::runtime::relay_server_driver::{
    RelayServerSettings, ServerField, build_behaviour, hop_counters, served, set_withheld,
};
use interweave_transport_runtime::{ConnectionManager, ConnectionPolicy, TrustSources};
use interweave_trust_api::{InfrastructureSet, PeerTrustPolicy};
use libp2p::multiaddr::Protocol;
use libp2p::swarm::{NetworkBehaviour, SwarmEvent};
use libp2p::{Multiaddr, PeerId, identify, identity, relay};
use tokio::sync::mpsc;

const PATIENCE: Duration = Duration::from_secs(20);
const HOP: &str = "/libp2p/circuit/relay/0.2.0/hop";

#[derive(NetworkBehaviour)]
struct ServerBehaviour {
    identify: identify::Behaviour,
    relay: ServerField,
}

#[derive(NetworkBehaviour)]
struct ClientBehaviour {
    identify: identify::Behaviour,
    relay: relay::client::Behaviour,
}

/// What the test tells the server task to do to its external set.
enum External {
    Add(Multiaddr),
    Remove(Multiaddr),
    Counters(tokio::sync::oneshot::Sender<HopCounters>),
    Withhold(HashSet<Multiaddr>),
    Served(tokio::sync::oneshot::Sender<(bool, Vec<Served>, Vec<Multiaddr>)>),
}

/// A server running on its own task: the external set is changed by
/// command, and every relay event it raises is forwarded.
struct Server {
    peer: PeerId,
    addr: Multiaddr,
    external: mpsc::UnboundedSender<External>,
    events: mpsc::UnboundedReceiver<relay::Event>,
}

impl Server {
    fn circuit_listen(&self) -> Multiaddr {
        self.addr
            .clone()
            .with(Protocol::P2p(self.peer))
            .with(Protocol::P2pCircuit)
    }

    fn set(&self, change: External) {
        self.external
            .send(change)
            .expect("the server task is alive");
    }

    async fn counters(&self) -> HopCounters {
        let (reply, answer) = tokio::sync::oneshot::channel();
        self.set(External::Counters(reply));
        answer.await.expect("the server task answers")
    }

    /// Whether hop is offered, what the gate serves, and the Swarm's own
    /// external addresses.
    async fn served(&self) -> (bool, Vec<Served>, Vec<Multiaddr>) {
        let (reply, answer) = tokio::sync::oneshot::channel();
        self.set(External::Served(reply));
        answer.await.expect("the server task answers")
    }

    /// Every relay event raised so far.
    fn drain(&mut self) -> Vec<relay::Event> {
        let mut out = Vec::new();
        while let Ok(e) = self.events.try_recv() {
            out.push(e);
        }
        out
    }
}

fn identity_of(keys: &identity::Keypair) -> TransportIdentity {
    TransportIdentity::parse(keys.public().to_peer_id().to_base58()).expect("canonical")
}

async fn server(settings: RelayServerSettings, infra: &[&identity::Keypair]) -> Server {
    let mut manager = ConnectionManager::new(ConnectionPolicy::new(64, 64), 64);
    let _ = manager.set_trust(
        TrustSources::new(
            PeerTrustPolicy::new(std::iter::empty()).expect("an empty allowlist"),
            InfrastructureSet::new(infra.iter().map(|k| identity_of(k))).expect("a small set"),
        ),
        &[],
    );
    let policy = manager.handle();
    let keys = identity::Keypair::generate_ed25519();
    let peer = keys.public().to_peer_id();
    let mut swarm = libp2p::SwarmBuilder::with_existing_identity(keys)
        .with_tokio()
        .with_tcp(
            libp2p::tcp::Config::default(),
            libp2p::noise::Config::new,
            libp2p::yamux::Config::default,
        )
        .expect("tcp")
        .with_behaviour(|k| ServerBehaviour {
            identify: identify::Behaviour::new(identify::Config::new(
                "/interweave-hop-gate-server/1".to_owned(),
                k.public(),
            )),
            relay: build_behaviour(&settings, k.public().to_peer_id(), policy),
        })
        .expect("behaviour")
        .with_swarm_config(|c| c.with_idle_connection_timeout(Duration::from_secs(600)))
        .build();
    swarm
        .listen_on("/ip4/127.0.0.1/tcp/0".parse().expect("valid"))
        .expect("listens");
    let addr = loop {
        if let SwarmEvent::NewListenAddr { address, .. } = swarm.select_next_some().await {
            break address;
        }
    };
    let (external, mut commands) = mpsc::unbounded_channel();
    let (to_test, events) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        // The manager owns the policy the gate reads; it lives as long
        // as the server does.
        let _manager = manager;
        loop {
            tokio::select! {
                command = commands.recv() => match command {
                    Some(External::Add(a)) => swarm.add_external_address(a),
                    Some(External::Remove(a)) => swarm.remove_external_address(&a),
                    Some(External::Counters(reply)) => {
                        let _ = reply.send(hop_counters(&swarm.behaviour().relay).unwrap_or_default());
                    }
                    Some(External::Withhold(set)) => {
                        set_withheld(&mut swarm.behaviour_mut().relay, set);
                    }
                    Some(External::Served(reply)) => {
                        let (open, rows) = served(&swarm.behaviour().relay).expect("a server");
                        let _ = reply.send((open, rows, swarm.external_addresses().cloned().collect()));
                    }
                    None => return,
                },
                event = swarm.select_next_some() => {
                    if let SwarmEvent::Behaviour(ServerBehaviourEvent::Relay(e)) = event {
                        let _ = to_test.send(e);
                    }
                }
            }
        }
    });
    Server {
        peer,
        addr,
        external,
        events,
    }
}

fn client(keys: identity::Keypair) -> libp2p::Swarm<ClientBehaviour> {
    libp2p::SwarmBuilder::with_existing_identity(keys)
        .with_tokio()
        .with_tcp(
            libp2p::tcp::Config::default(),
            libp2p::noise::Config::new,
            libp2p::yamux::Config::default,
        )
        .expect("tcp")
        .with_relay_client(libp2p::noise::Config::new, libp2p::yamux::Config::default)
        .expect("relay client")
        .with_behaviour(|k, relay| ClientBehaviour {
            identify: identify::Behaviour::new(identify::Config::new(
                "/interweave-hop-gate-client/1".to_owned(),
                k.public(),
            )),
            relay,
        })
        .expect("behaviour")
        .with_swarm_config(|c| c.with_idle_connection_timeout(Duration::from_secs(600)))
        .build()
}

/// What one client saw, in order.
#[derive(Debug, Clone)]
enum Seen {
    /// Identify from the server: its protocols and its listen addresses.
    Offered(BTreeSet<String>, Vec<Multiaddr>),
    Accepted {
        renewal: bool,
    },
    ListenAddr(Multiaddr),
    ListenerClosed(String),
    ConnectionClosed,
}

/// What one client event says, if anything this test reads.
fn noted(event: SwarmEvent<ClientBehaviourEvent>, server: PeerId) -> Option<Seen> {
    match event {
        SwarmEvent::Behaviour(ClientBehaviourEvent::Identify(identify::Event::Received {
            peer_id,
            info,
            ..
        })) if peer_id == server => Some(Seen::Offered(
            info.protocols.iter().map(ToString::to_string).collect(),
            info.listen_addrs,
        )),
        SwarmEvent::Behaviour(ClientBehaviourEvent::Relay(
            relay::client::Event::ReservationReqAccepted { renewal, .. },
        )) => Some(Seen::Accepted { renewal }),
        SwarmEvent::NewListenAddr { address, .. } => Some(Seen::ListenAddr(address)),
        SwarmEvent::ListenerClosed { reason, .. } => {
            Some(Seen::ListenerClosed(format!("{reason:?}")))
        }
        SwarmEvent::ConnectionClosed { peer_id, .. } if peer_id == server => {
            Some(Seen::ConnectionClosed)
        }
        _ => None,
    }
}

/// Everything `client` sees for `window`: what arrives after an
/// `until` has returned on its first match.
async fn settle(
    client: &mut libp2p::Swarm<ClientBehaviour>,
    server: PeerId,
    window: Duration,
) -> Vec<Seen> {
    let mut seen = Vec::new();
    let deadline = tokio::time::Instant::now() + window;
    while let Ok(event) = tokio::time::timeout_at(deadline, client.select_next_some()).await {
        seen.extend(noted(event, server));
    }
    seen
}

/// Drive `client` until `pred` matches what it saw, or fail naming
/// `what` and everything seen.
async fn until(
    client: &mut libp2p::Swarm<ClientBehaviour>,
    server: PeerId,
    what: &str,
    mut pred: impl FnMut(&Seen) -> bool,
) -> Vec<Seen> {
    let mut seen = Vec::new();
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let event = tokio::time::timeout_at(deadline, client.select_next_some())
            .await
            .unwrap_or_else(|_| panic!("timed out waiting for {what}: {seen:?}"));
        let noted = noted(event, server);
        if let Some(noted) = noted {
            let hit = pred(&noted);
            seen.push(noted);
            if hit {
                return seen;
            }
        }
    }
}

fn offers_hop(seen: &Seen) -> Option<bool> {
    match seen {
        Seen::Offered(protocols, _) => Some(protocols.contains(HOP)),
        _ => None,
    }
}

fn refused_unsupported(seen: &Seen) -> bool {
    matches!(seen, Seen::ListenerClosed(r) if r.contains("Unsupported"))
}

fn accepted(events: &[relay::Event]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, relay::Event::ReservationReqAccepted { .. }))
        .count()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_relay_offers_hop_only_while_it_holds_a_verified_direct_address() {
    let keys_a = identity::Keypair::generate_ed25519();
    // Four seconds: the client renews at three quarters of it, so the
    // renewal the expired address must refuse arrives within PATIENCE.
    let mut s = server(
        RelayServerSettings {
            reservation_duration_ms: 4_000,
            ..RelayServerSettings::default()
        },
        &[&keys_a],
    )
    .await;
    let mut a = client(keys_a);

    // SHUT: no external address. The first Identify carries no hop, and
    // the reservation fails negotiation.
    a.listen_on(s.circuit_listen()).expect("a circuit listen");
    let seen = until(
        &mut a,
        s.peer,
        "the reservation refused",
        refused_unsupported,
    )
    .await;
    assert!(
        seen.iter().filter_map(offers_hop).all(|hop| !hop),
        "no hop advertised while shut: {seen:?}"
    );
    assert!(
        !seen
            .iter()
            .any(|x| matches!(x, Seen::Accepted { .. } | Seen::ConnectionClosed)),
        "refused, not granted, and the connection kept: {seen:?}"
    );

    // A RELAY-DERIVED ADDRESS DOES NOT OPEN IT: a circuit address is
    // not one a reservation from here can carry.
    let circuit: Multiaddr = format!(
        "/ip4/192.0.2.9/tcp/4001/p2p/{}/p2p-circuit",
        PeerId::random()
    )
    .parse()
    .expect("valid");
    s.set(External::Add(circuit));
    tokio::time::sleep(Duration::from_millis(300)).await;
    a.listen_on(s.circuit_listen()).expect("a circuit listen");
    let seen = until(
        &mut a,
        s.peer,
        "the reservation refused with only a circuit address",
        refused_unsupported,
    )
    .await;
    assert!(
        !seen.iter().any(|x| matches!(x, Seen::Accepted { .. })),
        "{seen:?}"
    );
    assert_eq!(accepted(&s.drain()), 0, "the server saw no request at all");

    // OPEN: a direct address. The client, idle and already connected,
    // is told of hop without doing anything -- Identify's address-change
    // notification polled its connection -- and then reserves, and the grant carries it.
    let direct: Multiaddr = "/ip4/198.51.100.7/tcp/4001".parse().expect("valid");
    s.set(External::Add(direct.clone()));
    until(&mut a, s.peer, "hop advertised after the flip", |x| {
        offers_hop(x) == Some(true)
    })
    .await;
    a.listen_on(s.circuit_listen()).expect("a circuit listen");
    let seen = until(&mut a, s.peer, "the reservation granted", |x| {
        matches!(x, Seen::ListenAddr(addr) if addr.to_string().starts_with(&direct.to_string()))
    })
    .await;
    // Every address the grant carries, not only the first.
    let mut seen = seen;
    seen.extend(settle(&mut a, s.peer, Duration::from_millis(500)).await);
    assert!(
        seen.iter()
            .any(|x| matches!(x, Seen::Accepted { renewal: false })),
        "{seen:?}"
    );
    assert!(
        !seen
            .iter()
            .any(|x| matches!(x, Seen::ListenAddr(addr) if addr.to_string().contains("192.0.2.9"))),
        "the circuit address confirmed beside it is not handed on: {seen:?}"
    );
    // THE SECOND READING RECOGNISES A REAL REQUEST: the grant above went
    // through `HopGated`'s arrival check, which knows a request only by
    // the crate's `Debug` form -- a libp2p bump renaming it would leave
    // the check matching nothing, and this fails.
    let counted = s.counters().await;
    assert!(
        counted.requests >= 1,
        "the arrival check recognised the request it let through: {counted:?}"
    );
    assert_eq!(counted.refused_late, 0, "{counted:?}");

    // SHUT PER REQUEST: the address expires; the renewal on the SAME
    // connection -- opened while the gate was open -- is refused.
    s.set(External::Remove(direct));
    let seen = until(&mut a, s.peer, "the renewal refused", refused_unsupported).await;
    assert!(
        !seen
            .iter()
            .any(|x| matches!(x, Seen::Accepted { renewal: true })),
        "no renewal granted: {seen:?}"
    );
    assert!(
        !seen.iter().any(|x| matches!(x, Seen::ConnectionClosed)),
        "the gate refuses the request and keeps the connection: {seen:?}"
    );
    assert_eq!(
        accepted(&s.drain()),
        1,
        "the one grant, while open; no renewal reached the server"
    );
}

/// A public-range literal no test dials: the reservation only carries
/// it. Not documentation or special-use space, which a declaration
/// refuses (`profile-config`).
const DECLARED: &str = "/ip4/8.8.8.8/tcp/4001";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_declared_address_opens_the_gate_rides_the_grant_and_is_advertised_nowhere_else() {
    let declared: Multiaddr = DECLARED.parse().expect("valid");
    let carries_declared =
        |x: &Seen| matches!(x, Seen::ListenAddr(addr) if addr.to_string().starts_with(DECLARED));

    // THE CONTROL: the same server with nothing declared is shut, and
    // the reservation is refused as an unsupported protocol.
    let keys_c = identity::Keypair::generate_ed25519();
    let shut = server(RelayServerSettings::default(), &[&keys_c]).await;
    let mut c = client(keys_c);
    c.listen_on(shut.circuit_listen())
        .expect("a circuit listen");
    until(
        &mut c,
        shut.peer,
        "the undeclared relay refuses",
        refused_unsupported,
    )
    .await;

    // DECLARED, NO CONFIRMED ADDRESS, NO VERDICT: open from start (rule
    // 2), and the grant carries the declared address.
    let keys_a = identity::Keypair::generate_ed25519();
    let keys_b = identity::Keypair::generate_ed25519();
    let mut s = server(
        RelayServerSettings {
            declared_addresses: vec![declared.clone()],
            ..RelayServerSettings::default()
        },
        &[&keys_a, &keys_b],
    )
    .await;
    let mut a = client(keys_a);
    a.listen_on(s.circuit_listen()).expect("a circuit listen");
    let mut seen = until(
        &mut a,
        s.peer,
        "the grant carrying the declaration",
        carries_declared,
    )
    .await;
    seen.extend(settle(&mut a, s.peer, Duration::from_millis(500)).await);
    assert!(
        seen.iter()
            .any(|x| matches!(x, Seen::Accepted { renewal: false })),
        "{seen:?}"
    );
    assert!(
        seen.iter().filter_map(offers_hop).any(|hop| hop),
        "hop advertised with only a declaration: {seen:?}"
    );
    // RULE 3: carried in the grant and nowhere else -- not an external
    // address of the relay's Swarm, so not in the Identify listen
    // addresses the client was sent.
    let identify_addrs: Vec<&Multiaddr> = seen
        .iter()
        .filter_map(|x| match x {
            Seen::Offered(_, addrs) => Some(addrs),
            _ => None,
        })
        .flatten()
        .collect();
    assert!(
        !identify_addrs.is_empty(),
        "Identify was received: {seen:?}"
    );
    assert!(
        !identify_addrs
            .iter()
            .any(|a| a.to_string().contains("8.8.8.8")),
        "the declaration is in no Identify listen address: {identify_addrs:?}"
    );
    // RULE 2: reported as declared, never as verified.
    let (open, rows, externals) = s.served().await;
    assert!(open);
    assert_eq!(
        rows,
        vec![Served {
            address: declared.clone(),
            source: ServedSource::Declared,
            withheld: false,
        }]
    );
    assert!(
        externals.is_empty(),
        "never a Swarm external address: {externals:?}"
    );
    assert_eq!(accepted(&s.drain()), 1);

    // RULE 4: withheld, the gate shuts and a new RESERVE is refused.
    s.set(External::Withhold(HashSet::from([declared.clone()])));
    let (open, rows, _) = s.served().await;
    assert!(!open, "withheld, nothing is served");
    assert!(rows[0].withheld && rows[0].source == ServedSource::Declared);
    let mut b = client(keys_b.clone());
    b.listen_on(s.circuit_listen()).expect("a circuit listen");
    let seen = until(
        &mut b,
        s.peer,
        "refused while withheld",
        refused_unsupported,
    )
    .await;
    assert!(
        !seen.iter().any(|x| matches!(x, Seen::Accepted { .. })),
        "{seen:?}"
    );
    assert_eq!(accepted(&s.drain()), 0, "no request reached the server");

    // RELEASED: open again, and the same peer is granted the declared
    // address.
    s.set(External::Withhold(HashSet::new()));
    assert!(s.served().await.0);
    b.listen_on(s.circuit_listen()).expect("a circuit listen");
    until(&mut b, s.peer, "granted once released", carries_declared).await;

    // RULE 5: the declaration opens the gate for the authorized classes
    // only -- a stranger is offered no hop.
    let mut stranger = client(identity::Keypair::generate_ed25519());
    stranger
        .listen_on(s.circuit_listen())
        .expect("a circuit listen");
    let seen = until(
        &mut stranger,
        s.peer,
        "the stranger refused",
        refused_unsupported,
    )
    .await;
    assert!(
        seen.iter().filter_map(offers_hop).all(|hop| !hop),
        "{seen:?}"
    );
    assert_eq!(
        accepted(&s.drain()),
        1,
        "B's grant, and the stranger's none"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[expect(
    clippy::many_single_char_names,
    reason = "short names for the handful of actors this test juggles, each introduced where it is built"
)]
async fn with_the_gate_open_the_ceilings_are_exact_and_a_stranger_is_offered_nothing() {
    let keys_a = identity::Keypair::generate_ed25519();
    let keys_b = identity::Keypair::generate_ed25519();
    let keys_c = identity::Keypair::generate_ed25519();
    let mut s = server(
        RelayServerSettings {
            max_reservations: 2,
            max_reservations_per_peer: 1,
            ..RelayServerSettings::default()
        },
        &[&keys_a, &keys_b, &keys_c],
    )
    .await;
    s.set(External::Add(
        "/ip4/198.51.100.7/tcp/4001".parse().expect("valid"),
    ));
    tokio::time::sleep(Duration::from_millis(300)).await;
    let granted = |x: &Seen| matches!(x, Seen::Accepted { .. });
    let limited =
        |x: &Seen| matches!(x, Seen::ListenerClosed(r) if r.contains("ResourceLimitExceeded"));

    // A reserves: the control for every denial below.
    let mut a = client(keys_a.clone());
    a.listen_on(s.circuit_listen()).expect("listen");
    until(&mut a, s.peer, "A granted", granted).await;

    // THE PER-PEER CEILING IS EXACT: the same PeerId on a second
    // connection is denied, which the crate's own `>` would admit.
    let mut a2 = client(keys_a);
    a2.listen_on(s.circuit_listen()).expect("listen");
    until(&mut a2, s.peer, "A's second denied", limited).await;

    // B takes the second of two; C, authorized, is denied the global.
    let mut b = client(keys_b);
    b.listen_on(s.circuit_listen()).expect("listen");
    until(&mut b, s.peer, "B granted", granted).await;
    let mut c = client(keys_c);
    c.listen_on(s.circuit_listen()).expect("listen");
    until(&mut c, s.peer, "C denied the global ceiling", limited).await;

    // A STRANGER, gate open: the class gate offers it nothing, so its
    // request fails negotiation exactly as a shut gate's does.
    let mut d = client(identity::Keypair::generate_ed25519());
    d.listen_on(s.circuit_listen()).expect("listen");
    let seen = until(&mut d, s.peer, "the stranger refused", refused_unsupported).await;
    assert!(
        seen.iter().filter_map(offers_hop).all(|hop| !hop),
        "{seen:?}"
    );
    assert_eq!(
        accepted(&s.drain()),
        2,
        "A and B, and nobody else, were granted"
    );
}

/// An outbound-only stream opener: one hop stream on the first
/// connection to `target`, handed to the test as soon as it is
/// negotiated. What a client that negotiates hop and then holds back
/// its request looks like -- the crate's client cannot be told to wait.
mod opener {
    use std::collections::VecDeque;
    use std::task::{Context, Poll};

    use libp2p::core::transport::PortUse;
    use libp2p::core::upgrade::{DeniedUpgrade, ReadyUpgrade};
    use libp2p::core::{Endpoint, Multiaddr};
    use libp2p::swarm::handler::{ConnectionEvent, DialUpgradeError, FullyNegotiatedOutbound};
    use libp2p::swarm::{
        ConnectionDenied, ConnectionHandler, ConnectionHandlerEvent, ConnectionId, FromSwarm,
        NetworkBehaviour, Stream, SubstreamProtocol, THandler, THandlerInEvent, THandlerOutEvent,
        ToSwarm,
    };
    use libp2p::{PeerId, StreamProtocol};

    pub(super) type Opened = Result<Stream, String>;

    pub(super) struct Behaviour {
        target: PeerId,
        protocol: StreamProtocol,
        pending: bool,
        events: VecDeque<Opened>,
    }

    impl Behaviour {
        pub(super) fn new(target: PeerId, protocol: StreamProtocol) -> Self {
            Self {
                target,
                protocol,
                pending: true,
                events: VecDeque::new(),
            }
        }

        fn handler(&mut self, peer: PeerId) -> Handler {
            let open = peer == self.target && std::mem::take(&mut self.pending);
            Handler {
                protocol: self.protocol.clone(),
                open,
                opened: VecDeque::new(),
            }
        }
    }

    impl NetworkBehaviour for Behaviour {
        type ConnectionHandler = Handler;
        type ToSwarm = Opened;

        fn handle_established_inbound_connection(
            &mut self,
            _: ConnectionId,
            peer: PeerId,
            _: &Multiaddr,
            _: &Multiaddr,
        ) -> Result<THandler<Self>, ConnectionDenied> {
            Ok(self.handler(peer))
        }

        fn handle_established_outbound_connection(
            &mut self,
            _: ConnectionId,
            peer: PeerId,
            _: &Multiaddr,
            _: Endpoint,
            _: PortUse,
        ) -> Result<THandler<Self>, ConnectionDenied> {
            Ok(self.handler(peer))
        }

        fn on_connection_handler_event(
            &mut self,
            _: PeerId,
            _: ConnectionId,
            event: THandlerOutEvent<Self>,
        ) {
            self.events.push_back(event);
        }

        fn poll(
            &mut self,
            _: &mut Context<'_>,
        ) -> Poll<ToSwarm<Self::ToSwarm, THandlerInEvent<Self>>> {
            self.events
                .pop_front()
                .map_or(Poll::Pending, |e| Poll::Ready(ToSwarm::GenerateEvent(e)))
        }

        fn on_swarm_event(&mut self, _: FromSwarm<'_>) {}
    }

    pub(super) struct Handler {
        protocol: StreamProtocol,
        open: bool,
        opened: VecDeque<Opened>,
    }

    impl ConnectionHandler for Handler {
        type FromBehaviour = std::convert::Infallible;
        type ToBehaviour = Opened;
        type InboundProtocol = DeniedUpgrade;
        type OutboundProtocol = ReadyUpgrade<StreamProtocol>;
        type InboundOpenInfo = ();
        type OutboundOpenInfo = ();

        fn listen_protocol(&self) -> SubstreamProtocol<DeniedUpgrade> {
            SubstreamProtocol::new(DeniedUpgrade, ())
        }

        fn connection_keep_alive(&self) -> bool {
            true
        }

        fn poll(
            &mut self,
            _: &mut Context<'_>,
        ) -> Poll<ConnectionHandlerEvent<ReadyUpgrade<StreamProtocol>, (), Opened>> {
            if let Some(opened) = self.opened.pop_front() {
                return Poll::Ready(ConnectionHandlerEvent::NotifyBehaviour(opened));
            }
            if std::mem::take(&mut self.open) {
                return Poll::Ready(ConnectionHandlerEvent::OutboundSubstreamRequest {
                    protocol: SubstreamProtocol::new(ReadyUpgrade::new(self.protocol.clone()), ()),
                });
            }
            Poll::Pending
        }

        fn on_behaviour_event(&mut self, event: Self::FromBehaviour) {
            match event {}
        }

        fn on_connection_event(
            &mut self,
            event: ConnectionEvent<'_, DeniedUpgrade, ReadyUpgrade<StreamProtocol>>,
        ) {
            match event {
                ConnectionEvent::FullyNegotiatedOutbound(FullyNegotiatedOutbound {
                    protocol: stream,
                    ..
                }) => self.opened.push_back(Ok(stream)),
                ConnectionEvent::DialUpgradeError(DialUpgradeError { error, .. }) => {
                    self.opened.push_back(Err(error.to_string()));
                }
                _ => {}
            }
        }
    }
}

#[derive(NetworkBehaviour)]
struct OpenerBehaviour {
    identify: identify::Behaviour,
    hop: opener::Behaviour,
}

/// A `HopMessage { type: RESERVE }`, length-prefixed: field 1, varint,
/// value 0.
const RESERVE: &[u8] = &[0x02, 0x08, 0x00];

/// Negotiate hop on `s` while its gate is open, then -- when `shut` --
/// expire the address that opened it, and only then send RESERVE.
/// Returns what the stream yielded before it ended or `PATIENCE` ran
/// out: the relay's answer, or nothing.
async fn reserve_after_negotiation(
    s: &Server,
    keys: identity::Keypair,
    direct: &Multiaddr,
    shut: bool,
) -> Vec<u8> {
    use futures::{AsyncReadExt as _, AsyncWriteExt as _};
    let target = s.peer;
    let mut swarm = libp2p::SwarmBuilder::with_existing_identity(keys)
        .with_tokio()
        .with_tcp(
            libp2p::tcp::Config::default(),
            libp2p::noise::Config::new,
            libp2p::yamux::Config::default,
        )
        .expect("tcp")
        .with_behaviour(|k| OpenerBehaviour {
            identify: identify::Behaviour::new(identify::Config::new(
                "/interweave-hop-gate-client/1".to_owned(),
                k.public(),
            )),
            hop: opener::Behaviour::new(target, libp2p::StreamProtocol::new(HOP)),
        })
        .expect("behaviour")
        .with_swarm_config(|c| c.with_idle_connection_timeout(Duration::from_secs(600)))
        .build();
    swarm
        .dial(s.addr.clone().with(Protocol::P2p(target)))
        .expect("dials");
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut stream = loop {
        match tokio::time::timeout_at(deadline, swarm.select_next_some()).await {
            Ok(SwarmEvent::Behaviour(OpenerBehaviourEvent::Hop(opened))) => {
                break opened.expect("hop is negotiated while the gate is open");
            }
            Ok(_) => {}
            Err(elapsed) => panic!("hop was never negotiated ({elapsed})"),
        }
    };
    // Keep the connection driven for the rest of the exchange.
    tokio::spawn(async move {
        loop {
            swarm.select_next_some().await;
        }
    });
    if shut {
        s.set(External::Remove(direct.clone()));
    }
    // The counters are answered by the server task after the command
    // above, so the gate has moved by the time they arrive.
    assert_eq!(
        s.counters().await.refused_late,
        0,
        "nothing refused before the request is sent"
    );
    stream
        .write_all(RESERVE)
        .await
        .expect("the request is sent");
    stream.flush().await.expect("flushed");
    let mut answer = Vec::new();
    let mut buf = [0_u8; 256];
    loop {
        match tokio::time::timeout(PATIENCE, stream.read(&mut buf)).await {
            Ok(Ok(0) | Err(_)) => return answer,
            Ok(Ok(n)) => {
                answer.extend_from_slice(&buf[..n]);
                // One length-prefixed message is the whole answer.
                if answer
                    .first()
                    .is_some_and(|&len| answer.len() > usize::from(len))
                {
                    return answer;
                }
            }
            Err(elapsed) => panic!("the stream neither answered nor ended ({elapsed}): {answer:?}"),
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_request_on_a_stream_negotiated_open_is_dropped_when_the_gate_shut_before_it_arrived() {
    let direct: Multiaddr = "/ip4/198.51.100.7/tcp/4001".parse().expect("valid");
    let keys_open = identity::Keypair::generate_ed25519();
    let keys_shut = identity::Keypair::generate_ed25519();

    // THE CONTROL: the gate stays open, and the same RESERVE on the same
    // kind of stream is answered with a status -- so the drop below is
    // the gate's and not a request the relay could not read.
    let open = server(RelayServerSettings::default(), &[&keys_open]).await;
    open.set(External::Add(direct.clone()));
    let answer = reserve_after_negotiation(&open, keys_open, &direct, false).await;
    assert!(
        answer.len() > 2 && answer[1..3] == [0x08, 0x02],
        "the open gate's relay answered RESERVE with a STATUS message: {answer:?}"
    );
    assert_eq!(
        open.counters().await,
        HopCounters {
            requests: 1,
            refused_late: 0
        }
    );

    // SHUT BETWEEN NEGOTIATION AND THE REQUEST: the stream ends with no
    // answer, and the gate counts the request it dropped.
    let shut = server(RelayServerSettings::default(), &[&keys_shut]).await;
    shut.set(External::Add(direct.clone()));
    let answer = reserve_after_negotiation(&shut, keys_shut, &direct, true).await;
    assert!(
        answer.is_empty(),
        "a request that arrives after the gate shut is answered nothing: {answer:?}"
    );
    assert_eq!(
        shut.counters().await,
        HopCounters {
            requests: 1,
            refused_late: 1
        }
    );
}
