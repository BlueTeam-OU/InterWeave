// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! `DCUTR.md` §2, A 2026-12-12, over real sockets: a circuit is opened
//! with the relay's Identify in hand, or at the two-second bound.
//!
//! Against a bare relay server that runs NO Identify, every circuit the
//! production runtime asks of it -- a reservation (a listen) and a
//! circuit dial, each both over a connection to the relay already open
//! and over one the relay client dials for it -- reaches the relay no
//! sooner than 1.9 s after the relay saw the connection it rides
//! established, and well inside a generous ceiling. The control is the
//! same exchange against the same relay WITH Identify, which completes
//! in well under the bound: what the wait is for is the relay's
//! Identify, and nothing else holds the circuit back.
//!
//! The clock is the relay's: its `ConnectionEstablished` for the subject
//! and its own acceptance of the reservation or the circuit. The
//! subject's handler, whose timer the bound is, is built when the
//! subject's end of that connection establishes, which on loopback is
//! within a round trip of the relay's; the 100 ms margin is for that and
//! for this loop noticing each event.
//!
//! What is NOT proved here: what a CONNECT carries afterwards -- that
//! the relay's observation reached the DCUtR crate before a circuit
//! held for it came up is the crate's ordering and the runtime's, read
//! from `libp2p-identify` 0.48.0 and not measured here; a hole punch
//! (`dcutr.rs`); and any NAT. Loopback stands in for every address, as
//! in `relayed_paths.rs`: every address here is the operator's, which
//! ADR-0052's boundary does not judge.

#![allow(clippy::expect_used, clippy::panic)]

use std::time::Duration;

use futures::StreamExt as _;
use interweave_profile_identity::ProfileIdentity;
use interweave_transport_api::TransportIdentity;
use interweave_transport_libp2p::runtime::relay_driver::{RelayClientSettings, StaticRelay};
use interweave_transport_libp2p::{SubstrateConfig, SwarmRuntime};
use interweave_transport_runtime::TrustSources;
use interweave_transport_runtime::relay::ReservationConfig;
use interweave_trust_api::{InfrastructureSet, PeerTrustPolicy};
use libp2p::swarm::behaviour::toggle::Toggle;
use libp2p::swarm::{NetworkBehaviour, SwarmEvent as Libp2pSwarmEvent};
use libp2p::{Multiaddr, PeerId, identify, identity, relay};
use tokio::time::Instant;

const PATIENCE: Duration = Duration::from_secs(20);

/// The bound under test, less the margin the module note explains.
const AT_LEAST: Duration = Duration::from_millis(1_900);

/// Generous: the bound plus anything a loaded host adds to one hop
/// exchange on loopback.
const AT_MOST: Duration = Duration::from_secs(8);

/// What "promptly" means for the control: well under the bound.
const PROMPTLY: Duration = Duration::from_millis(1_500);

#[derive(NetworkBehaviour)]
struct RelayBehaviour {
    /// Off for the relay under test, on for the control.
    identify: Toggle<identify::Behaviour>,
    relay: relay::Behaviour,
    /// Answers the keepalive's pings, as this project's relays do.
    ping: libp2p::ping::Behaviour,
}

fn relay_server(keys: identity::Keypair, with_identify: bool) -> libp2p::Swarm<RelayBehaviour> {
    libp2p::SwarmBuilder::with_existing_identity(keys)
        .with_tokio()
        .with_tcp(
            libp2p::tcp::Config::default(),
            libp2p::noise::Config::new,
            libp2p::yamux::Config::default,
        )
        .expect("the same transport stack the subjects use")
        .with_behaviour(|k| RelayBehaviour {
            identify: Toggle::from(with_identify.then(|| {
                identify::Behaviour::new(identify::Config::new(
                    "/interweave-circuit-hold-test-relay/1".to_owned(),
                    k.public(),
                ))
            })),
            relay: relay::Behaviour::new(k.public().to_peer_id(), relay::Config::default()),
            ping: libp2p::ping::Behaviour::new(libp2p::ping::Config::new()),
        })
        .expect("behaviour")
        .with_swarm_config(|c| c.with_idle_connection_timeout(Duration::from_secs(600)))
        .build()
}

/// What the relay saw, with when this loop saw it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Note {
    Established(PeerId),
    Reserved(PeerId),
    Circuit(PeerId, PeerId),
}

type Log = Vec<(Instant, Note)>;

fn note(log: &mut Log, event: &Libp2pSwarmEvent<RelayBehaviourEvent>) {
    let now = Instant::now();
    match event {
        Libp2pSwarmEvent::ConnectionEstablished { peer_id, .. } => {
            log.push((now, Note::Established(*peer_id)));
        }
        Libp2pSwarmEvent::Behaviour(RelayBehaviourEvent::Relay(
            relay::Event::ReservationReqAccepted {
                src_peer_id,
                renewed: false,
            },
        )) => log.push((now, Note::Reserved(*src_peer_id))),
        Libp2pSwarmEvent::Behaviour(RelayBehaviourEvent::Relay(
            relay::Event::CircuitReqAccepted {
                src_peer_id,
                dst_peer_id,
            },
        )) => log.push((now, Note::Circuit(*src_peer_id, *dst_peer_id))),
        _ => {}
    }
}

fn at(log: &Log, what: &Note) -> Option<Instant> {
    log.iter().find(|(_, n)| n == what).map(|(t, _)| *t)
}

/// The relay listening on loopback and advertising what it bound: a
/// reservation carries the relay's external addresses, and one with
/// none completes no circuit.
async fn relay(with_identify: bool) -> (libp2p::Swarm<RelayBehaviour>, PeerId, Multiaddr) {
    let keys = identity::Keypair::generate_ed25519();
    let peer = keys.public().to_peer_id();
    let mut swarm = relay_server(keys, with_identify);
    swarm
        .listen_on("/ip4/127.0.0.1/tcp/0".parse().expect("a listen address"))
        .expect("listens");
    let deadline = Instant::now() + PATIENCE;
    let addr = loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        match tokio::time::timeout(remaining, swarm.select_next_some()).await {
            Ok(Libp2pSwarmEvent::NewListenAddr { address, .. }) => break address,
            Ok(_) => {}
            Err(elapsed) => panic!("the relay never bound ({elapsed})"),
        }
    };
    swarm.add_external_address(addr.clone());
    (swarm, peer, addr)
}

/// Drive the relay and the runtimes -- whose events are read and
/// dropped, so neither stops polling its Swarm for want of a reader --
/// until `done` holds of the relay's log.
async fn drive(
    relay: &mut libp2p::Swarm<RelayBehaviour>,
    log: &mut Log,
    a: &mut SwarmRuntime,
    mut b: Option<&mut SwarmRuntime>,
    what: &str,
    done: impl Fn(&Log) -> bool,
) {
    let deadline = Instant::now() + PATIENCE;
    while !done(log) {
        tokio::select! {
            event = relay.select_next_some() => note(log, &event),
            event = a.next_event() => {
                event.expect("the subject is alive");
            }
            event = async {
                match b.as_mut() {
                    Some(runtime) => runtime.next_event().await,
                    None => std::future::pending().await,
                }
            } => {
                event.expect("the second runtime is alive");
            }
            () = tokio::time::sleep_until(deadline) => panic!("timed out waiting for {what}: {log:?}"),
        }
    }
}

fn identity_of(peer: &PeerId) -> TransportIdentity {
    TransportIdentity::parse(peer.to_base58()).expect("canonical")
}

fn trust(data_plane: &[&PeerId], infra: &[&PeerId]) -> TrustSources {
    TrustSources::new(
        PeerTrustPolicy::new(data_plane.iter().map(|p| identity_of(p))).expect("a small allowlist"),
        InfrastructureSet::new(infra.iter().map(|p| identity_of(p))).expect("a small set"),
    )
}

fn client(static_relays: Vec<StaticRelay>) -> SubstrateConfig {
    SubstrateConfig {
        relay_client: Some(RelayClientSettings {
            static_relays,
            use_authorized_identify_relays: false,
            reservations: ReservationConfig::default(),
            direct_head_start_ms: 750,
        }),
        ..SubstrateConfig::default()
    }
}

fn reserving_on(relay: &PeerId, addr: &Multiaddr) -> SubstrateConfig {
    client(vec![StaticRelay {
        peer: identity_of(relay),
        address: format!("{addr}/p2p/{relay}"),
    }])
}

/// A runtime reserving on `relay` from its start -- the crate dialling
/// the relay for the listen -- driven until the relay accepts; with how
/// long that took from the relay's establishment of the connection.
async fn reserved_from_the_start(
    relay: &mut libp2p::Swarm<RelayBehaviour>,
    log: &mut Log,
    relay_peer: &PeerId,
    relay_addr: &Multiaddr,
    trusted: &[&PeerId],
) -> (SwarmRuntime, PeerId, Duration) {
    let id = ProfileIdentity::generate();
    let peer: PeerId = id
        .transport_identity()
        .expect("peer id")
        .as_str()
        .parse()
        .expect("a libp2p identity");
    let mut runtime = SwarmRuntime::start(
        &id,
        reserving_on(relay_peer, relay_addr),
        trust(trusted, &[relay_peer]),
    )
    .expect("the subject starts");
    drive(relay, log, &mut runtime, None, "the reservation", |l| {
        at(l, &Note::Reserved(peer)).is_some()
    })
    .await;
    let took = at(log, &Note::Reserved(peer)).expect("reserved")
        - at(log, &Note::Established(peer)).expect("the relay saw the subject first");
    (runtime, peer, took)
}

fn judge(with_identify: bool, took: Duration, what: &str) {
    if with_identify {
        assert!(
            took < PROMPTLY,
            "{what} with the relay's Identify took {took:?}: nothing but Identify may hold it"
        );
    } else {
        assert!(
            (AT_LEAST..AT_MOST).contains(&took),
            "{what} with no Identify from the relay took {took:?}, outside {AT_LEAST:?}..{AT_MOST:?}"
        );
    }
}

#[tokio::test]
async fn a_reservation_whose_connection_the_client_dials_waits_for_identify_or_the_bound() {
    for with_identify in [false, true] {
        let (mut relay, relay_peer, relay_addr) = relay(with_identify).await;
        let mut log = Log::new();
        let (runtime, _, took) =
            reserved_from_the_start(&mut relay, &mut log, &relay_peer, &relay_addr, &[]).await;
        judge(with_identify, took, "a reservation on a dialled connection");
        drop(runtime);
    }
}

#[tokio::test]
async fn a_reservation_over_a_connection_already_open_waits_for_identify_or_the_bound() {
    for with_identify in [false, true] {
        let (mut relay, relay_peer, relay_addr) = relay(with_identify).await;
        let mut log = Log::new();
        let id = ProfileIdentity::generate();
        let peer: PeerId = id
            .transport_identity()
            .expect("peer id")
            .as_str()
            .parse()
            .expect("a libp2p identity");
        // The relay data-plane trusted, so an operator's dial to it is
        // admitted and retained; no static relay, so nothing reserves
        // until the listen below.
        let mut subject = SwarmRuntime::start(&id, client(Vec::new()), trust(&[&relay_peer], &[]))
            .expect("the subject starts");
        subject
            .dial(identity_of(&relay_peer), relay_addr.clone())
            .await
            .expect("the command reaches the task")
            .expect("the dial is admitted");
        drive(
            &mut relay,
            &mut log,
            &mut subject,
            None,
            "the connection",
            |l| at(l, &Note::Established(peer)).is_some(),
        )
        .await;

        // The listen goes to the relay client, which finds the open
        // connection and hands the reservation to its handler.
        let listen: Multiaddr = format!("{relay_addr}/p2p/{relay_peer}/p2p-circuit")
            .parse()
            .expect("a circuit listen address");
        // Answered once the reservation's address is reported; the
        // relay is driven meanwhile and the subject's few events wait
        // in its outbox.
        {
            let listening = subject.listen(listen);
            tokio::pin!(listening);
            let deadline = Instant::now() + PATIENCE;
            loop {
                tokio::select! {
                    answer = &mut listening => {
                        answer.expect("the reservation's address is the listen's");
                        break;
                    }
                    event = relay.select_next_some() => note(&mut log, &event),
                    () = tokio::time::sleep_until(deadline) => panic!("the listen was never answered: {log:?}"),
                }
            }
        }
        drive(
            &mut relay,
            &mut log,
            &mut subject,
            None,
            "the reservation",
            |l| at(l, &Note::Reserved(peer)).is_some(),
        )
        .await;
        let took = at(&log, &Note::Reserved(peer)).expect("reserved")
            - at(&log, &Note::Established(peer)).expect("established");
        assert_eq!(
            log.iter()
                .filter(|(_, n)| *n == Note::Established(peer))
                .count(),
            1,
            "the reservation rode the open connection: {log:?}"
        );
        judge(with_identify, took, "a reservation on an open connection");
    }
}

/// A target reserved on the relay, and a dialer trusting it; the dialer
/// connected to the relay first when `connect_first`. Returns how long
/// the relay took to accept the dialer's circuit after it saw the
/// dialer's connection established.
async fn circuit(with_identify: bool, connect_first: bool) -> Duration {
    let (mut relay, relay_peer, relay_addr) = relay(with_identify).await;
    let mut log = Log::new();
    let dialer_id = ProfileIdentity::generate();
    let dialer: PeerId = dialer_id
        .transport_identity()
        .expect("peer id")
        .as_str()
        .parse()
        .expect("a libp2p identity");
    let (mut target, target_peer, _) =
        reserved_from_the_start(&mut relay, &mut log, &relay_peer, &relay_addr, &[&dialer]).await;

    let dialer_trust = if connect_first {
        trust(&[&target_peer, &relay_peer], &[])
    } else {
        trust(&[&target_peer], &[&relay_peer])
    };
    let mut subject = SwarmRuntime::start(&dialer_id, client(Vec::new()), dialer_trust)
        .expect("the dialer starts");
    if connect_first {
        subject
            .dial(identity_of(&relay_peer), relay_addr.clone())
            .await
            .expect("the command reaches the task")
            .expect("the dial is admitted");
        drive(
            &mut relay,
            &mut log,
            &mut subject,
            Some(&mut target),
            "the dialer's connection to the relay",
            |l| at(l, &Note::Established(dialer)).is_some(),
        )
        .await;
    }
    let circuit: Multiaddr = format!("{relay_addr}/p2p/{relay_peer}/p2p-circuit/p2p/{target_peer}")
        .parse()
        .expect("a circuit address");
    subject
        .dial(identity_of(&target_peer), circuit)
        .await
        .expect("the command reaches the task")
        .expect("a circuit to a data-plane peer is admitted");
    drive(
        &mut relay,
        &mut log,
        &mut subject,
        Some(&mut target),
        "the circuit",
        |l| at(l, &Note::Circuit(dialer, target_peer)).is_some(),
    )
    .await;
    assert_eq!(
        log.iter()
            .filter(|(_, n)| *n == Note::Established(dialer))
            .count(),
        1,
        "the circuit rode one connection from the dialer: {log:?}"
    );
    at(&log, &Note::Circuit(dialer, target_peer)).expect("the circuit")
        - at(&log, &Note::Established(dialer)).expect("established")
}

#[tokio::test]
async fn a_circuit_dial_whose_connection_the_client_dials_waits_for_identify_or_the_bound() {
    for with_identify in [false, true] {
        let took = circuit(with_identify, false).await;
        judge(with_identify, took, "a circuit on a dialled connection");
    }
}

#[tokio::test]
async fn a_circuit_dial_over_a_connection_already_open_waits_for_identify_or_the_bound() {
    for with_identify in [false, true] {
        let took = circuit(with_identify, true).await;
        judge(with_identify, took, "a circuit on an open connection");
    }
}
