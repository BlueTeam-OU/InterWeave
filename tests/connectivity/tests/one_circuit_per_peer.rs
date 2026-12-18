// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! One circuit dial to a peer in flight at a time, whichever dial origin
//! asks second (`transport/libp2p/CONNECTIVITY.md` §12, "One circuit dial
//! to a peer in flight").
//!
//! Several origins dial a circuit -- the reconnect scheduler, `Dial`,
//! `DialPeer` and the discovery round, a held send, the head-start race
//! -- each on its own cadence, and before this rule none of them knew
//! of a circuit another had under way: the desktop case
//! `hole_punch_nats.rs`'s destination-dependent case once saw the relay
//! accept two circuits from one daemon to one peer at startup, both
//! living to the relay's circuit limit. What is proved, over real
//! sockets through bare relays:
//!
//! - the reconnect SCHEDULER's retry, made due by its relay's first
//!   connection, dials no circuit while another origin's circuit dial to
//!   the peer is in flight -- the order the desktop case met, the command
//!   first and the scheduler's wake after it -- and the command's circuit
//!   is the one the relay sees (the control);
//! - with a circuit dial to the peer in flight, neither `DialPeer` (the
//!   path a held send and the discovery round take too) nor a second
//!   `Dial` of the circuit address makes another, and both are answered
//!   `Ok`; the first reaches the relay once (the control).
//!
//! What is NOT proved here: the head-start race's deferred circuit
//! (`path_race.rs`) meeting a circuit dial in flight, which needs a direct
//! candidate that stays unanswered past the head-start and so a black
//! hole this host does not have; it passes the same admission site as
//! every origin here (`dialing::attempt_dial`). Nor a circuit dial beside
//! an OPEN relayed connection, which is not joined: a second path through
//! another relay is §25 item 2's, pinned by `relay_failover.rs`.

#![allow(clippy::expect_used, clippy::panic)]

use std::time::Duration;

use futures::StreamExt as _;
use interweave_profile_identity::ProfileIdentity;
use interweave_transport_api::TransportIdentity;
use interweave_transport_libp2p::runtime::relay_driver::RelayClientSettings;
use interweave_transport_libp2p::{SubstrateConfig, SwarmEvent, SwarmRuntime};
use interweave_transport_runtime::TrustSources;
use interweave_transport_runtime::relay::ReservationConfig;
use interweave_trust_api::{InfrastructureSet, PeerTrustPolicy};
use libp2p::swarm::{NetworkBehaviour, SwarmEvent as Libp2pSwarmEvent};
use libp2p::{Multiaddr, PeerId, identify, identity, relay};

const PATIENCE: Duration = Duration::from_secs(20);

/// How long a negative is watched for before it counts: past the 2 s a
/// circuit waits for its relay's Identify (`DCUTR.md` §2), so a circuit
/// a fix let through late would still be seen.
const WINDOW: Duration = Duration::from_secs(4);

#[derive(NetworkBehaviour)]
struct IdentifyingRelay {
    identify: identify::Behaviour,
    relay: relay::Behaviour,
    ping: libp2p::ping::Behaviour,
}

/// A relay that speaks no Identify, so a circuit through it waits out
/// the runtime's 2 s bound before its hop request leaves
/// (`circuit_hold.rs`): the window in which a circuit dial is in flight
/// and the other origins act.
#[derive(NetworkBehaviour)]
struct SilentRelay {
    relay: relay::Behaviour,
    ping: libp2p::ping::Behaviour,
}

fn swarm<B: NetworkBehaviour>(
    keys: identity::Keypair,
    behaviour: impl FnOnce(&identity::Keypair) -> B,
) -> libp2p::Swarm<B> {
    libp2p::SwarmBuilder::with_existing_identity(keys)
        .with_tokio()
        .with_tcp(
            libp2p::tcp::Config::default(),
            libp2p::noise::Config::new,
            libp2p::yamux::Config::default,
        )
        .expect("the same transport stack the subjects use")
        .with_behaviour(behaviour)
        .expect("behaviour")
        .with_swarm_config(|c| c.with_idle_connection_timeout(Duration::from_secs(600)))
        .build()
}

fn identifying_relay(keys: identity::Keypair) -> libp2p::Swarm<IdentifyingRelay> {
    swarm(keys, |k| IdentifyingRelay {
        identify: identify::Behaviour::new(identify::Config::new(
            "/interweave-relay-test-server/1".to_owned(),
            k.public(),
        )),
        relay: relay::Behaviour::new(k.public().to_peer_id(), relay::Config::default()),
        ping: libp2p::ping::Behaviour::new(libp2p::ping::Config::new()),
    })
}

fn silent_relay(keys: identity::Keypair) -> libp2p::Swarm<SilentRelay> {
    swarm(keys, |k| SilentRelay {
        relay: relay::Behaviour::new(k.public().to_peer_id(), relay::Config::default()),
        ping: libp2p::ping::Behaviour::new(libp2p::ping::Config::new()),
    })
}

async fn bound<B: NetworkBehaviour>(swarm: &mut libp2p::Swarm<B>) -> Multiaddr {
    swarm
        .listen_on("/ip4/127.0.0.1/tcp/0".parse().expect("a listen address"))
        .expect("listens");
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        match tokio::time::timeout(remaining, swarm.select_next_some()).await {
            Ok(Libp2pSwarmEvent::NewListenAddr { address, .. }) => {
                swarm.add_external_address(address.clone());
                return address;
            }
            Ok(_) => {}
            Err(elapsed) => panic!("the listener never bound ({elapsed})"),
        }
    }
}

/// Circuit requests a relay saw, accepted or denied, as (source,
/// destination): a request is a circuit dial that left this host,
/// whatever the relay answered.
#[derive(Default, Debug)]
struct Asked {
    accepted: Vec<(PeerId, PeerId)>,
    denied: Vec<(PeerId, PeerId)>,
}

impl Asked {
    fn note(&mut self, event: &relay::Event) {
        match event {
            relay::Event::CircuitReqAccepted {
                src_peer_id,
                dst_peer_id,
                ..
            } => self.accepted.push((*src_peer_id, *dst_peer_id)),
            relay::Event::CircuitReqDenied {
                src_peer_id,
                dst_peer_id,
                ..
            } => self.denied.push((*src_peer_id, *dst_peer_id)),
            _ => {}
        }
    }

    fn requests(&self, from: PeerId, to: PeerId) -> usize {
        self.accepted
            .iter()
            .chain(&self.denied)
            .filter(|c| **c == (from, to))
            .count()
    }
}

fn identity_of(keys: &identity::Keypair) -> TransportIdentity {
    TransportIdentity::parse(keys.public().to_peer_id().to_base58()).expect("canonical")
}

fn pid(peer: &TransportIdentity) -> PeerId {
    peer.as_str().parse().expect("a libp2p identity")
}

fn trust(data_plane: &[&TransportIdentity], infra: &[&TransportIdentity]) -> TrustSources {
    TrustSources::new(
        PeerTrustPolicy::new(data_plane.iter().map(|p| (*p).clone())).expect("a small allowlist"),
        InfrastructureSet::new(infra.iter().map(|p| (*p).clone())).expect("a small set"),
    )
}

fn client_without_relays() -> RelayClientSettings {
    RelayClientSettings {
        static_relays: Vec::new(),
        use_authorized_identify_relays: false,
        reservations: ReservationConfig::default(),
        direct_head_start_ms: 750,
    }
}

fn circuit_of(
    relay_addr: &Multiaddr,
    relay: &TransportIdentity,
    target: &TransportIdentity,
) -> Multiaddr {
    format!(
        "{relay_addr}/p2p/{}/p2p-circuit/p2p/{}",
        relay.as_str(),
        target.as_str()
    )
    .parse()
    .expect("a circuit address")
}

/// THE ORDER THE DESKTOP CASE MET: a command's circuit is in flight when
/// the scheduler's retry falls due, and the scheduler dials no second.
///
/// The far end is known by a circuit through relay ONE at a closed port:
/// the first dial fails at the hop, which holds the route and leaves the
/// peer's retry waiting on relay one (ADR-0011 A 2026-10-09). A `Dial` of
/// the far end's circuit through relay TWO is admitted -- a hold is the
/// relay's -- and stays in flight for 2 s, since relay two speaks no
/// Identify. Inside that window relay one is connected directly, which
/// makes the retry due at once; the scheduler's dial would be a second
/// circuit, through relay one. The control: relay two sees the command's
/// circuit, the one dial that was asked for first.
#[tokio::test]
async fn the_scheduler_dials_no_circuit_while_another_origins_circuit_is_in_flight() {
    let one_keys = identity::Keypair::generate_ed25519();
    let one_peer = identity_of(&one_keys);
    let mut one = identifying_relay(one_keys);
    let one_addr = bound(&mut one).await;
    let two_keys = identity::Keypair::generate_ed25519();
    let two_peer = identity_of(&two_keys);
    let mut two = silent_relay(two_keys);
    let two_addr = bound(&mut two).await;
    let closed = interweave_test_support::net::free_port(std::net::Ipv4Addr::LOCALHOST);
    let unreached: Multiaddr = format!("/ip4/127.0.0.1/tcp/{closed}")
        .parse()
        .expect("addr");

    let far_peer = ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id");
    let dialer_id = ProfileIdentity::generate();
    let dialer_peer = dialer_id.transport_identity().expect("peer id");
    let mut dialer = SwarmRuntime::start(
        &dialer_id,
        SubstrateConfig {
            relay_client: Some(client_without_relays()),
            ..SubstrateConfig::default()
        },
        // Relay one is data-plane too, so the test can dial it directly.
        trust(&[&far_peer, &one_peer], &[&one_peer, &two_peer]),
    )
    .expect("the dialer starts");
    let (mut asked_one, mut asked_two) = (Asked::default(), Asked::default());

    // THE HOP FAILS: relay one's closed port.
    assert_eq!(
        dialer
            .dial(
                far_peer.clone(),
                circuit_of(&unreached, &one_peer, &far_peer)
            )
            .await
            .expect("the command reaches the task"),
        Ok(())
    );
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        tokio::select! {
            event = dialer.next_event() => {
                if let SwarmEvent::DialFailed { detail, .. } = event.expect("alive")
                    && detail.contains(&closed.to_string())
                {
                    break;
                }
            }
            () = tokio::time::sleep_until(deadline) => panic!("the circuit never failed at its hop"),
        }
    }

    // THE COMMAND'S CIRCUIT, through relay two, in flight for 2 s.
    assert_eq!(
        dialer
            .dial(
                far_peer.clone(),
                circuit_of(&two_addr, &two_peer, &far_peer)
            )
            .await
            .expect("the command reaches the task"),
        Ok(()),
        "a circuit through another relay is admitted"
    );
    // RELAY ONE CONNECTS: the retry waiting on it is due now.
    assert_eq!(
        dialer
            .dial(
                one_peer.clone(),
                format!("{one_addr}/p2p/{}", one_peer.as_str())
                    .parse()
                    .expect("addr"),
            )
            .await
            .expect("answered"),
        Ok(())
    );
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut one_connected = false;
    while !one_connected || asked_two.requests(pid(&dialer_peer), pid(&far_peer)) == 0 {
        tokio::select! {
            event = dialer.next_event() => {
                if let SwarmEvent::Connected { peer, .. } = event.expect("alive")
                    && peer == one_peer
                {
                    one_connected = true;
                }
            }
            event = one.select_next_some() => {
                if let Libp2pSwarmEvent::Behaviour(IdentifyingRelayEvent::Relay(e)) = &event {
                    asked_one.note(e);
                }
            }
            event = two.select_next_some() => {
                if let Libp2pSwarmEvent::Behaviour(SilentRelayEvent::Relay(e)) = &event {
                    asked_two.note(e);
                }
            }
            () = tokio::time::sleep_until(deadline) => panic!(
                "relay one never connected ({one_connected}) or relay two was never asked: {asked_two:?}"
            ),
        }
    }
    let quiet = tokio::time::Instant::now() + WINDOW;
    loop {
        tokio::select! {
            _ = dialer.next_event() => {}
            event = one.select_next_some() => {
                if let Libp2pSwarmEvent::Behaviour(IdentifyingRelayEvent::Relay(e)) = &event {
                    asked_one.note(e);
                }
            }
            event = two.select_next_some() => {
                if let Libp2pSwarmEvent::Behaviour(SilentRelayEvent::Relay(e)) = &event {
                    asked_two.note(e);
                }
            }
            () = tokio::time::sleep_until(quiet) => break,
        }
    }
    assert_eq!(
        asked_two.requests(pid(&dialer_peer), pid(&far_peer)),
        1,
        "the control: the command's circuit reached relay two once: {asked_two:?}"
    );
    assert_eq!(
        asked_one.requests(pid(&dialer_peer), pid(&far_peer)),
        0,
        "the scheduler's retry dialled a second circuit while the first was in flight: {asked_one:?}"
    );
    dialer.shutdown().await.expect("shutdown");
}

/// WITH A CIRCUIT DIAL IN FLIGHT, a command makes no second: `DialPeer`
/// (the book holds the circuit route and no direct candidate, so it would
/// dial the circuit at once) and a second `Dial` of the same address are
/// each answered `Ok` while the first waits out the 2 s a relay without
/// Identify costs, and the relay is asked once (the control: not zero).
/// The far end never reserved, so the relay denies it; what is counted is
/// what was asked.
#[tokio::test]
async fn a_command_makes_no_second_circuit_dial_while_one_is_in_flight() {
    let relay_keys = identity::Keypair::generate_ed25519();
    let relay_peer = identity_of(&relay_keys);
    let mut relay = silent_relay(relay_keys);
    let relay_addr = bound(&mut relay).await;
    let far_peer = ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id");
    let dialer_id = ProfileIdentity::generate();
    let dialer_peer = dialer_id.transport_identity().expect("peer id");
    let mut dialer = SwarmRuntime::start(
        &dialer_id,
        SubstrateConfig {
            relay_client: Some(client_without_relays()),
            ..SubstrateConfig::default()
        },
        trust(&[&far_peer], &[&relay_peer]),
    )
    .expect("the dialer starts");
    let circuit = circuit_of(&relay_addr, &relay_peer, &far_peer);
    assert!(
        dialer
            .add_address(far_peer.clone(), circuit.clone())
            .await
            .expect("answered"),
        "the operator's circuit route is booked"
    );

    assert_eq!(
        dialer
            .dial(far_peer.clone(), circuit.clone())
            .await
            .expect("answered"),
        Ok(()),
        "the first circuit dial is admitted"
    );
    assert_eq!(
        dialer.dial_peer(far_peer.clone()).await.expect("answered"),
        Ok(()),
        "DialPeer joins the circuit dial in flight"
    );
    assert_eq!(
        dialer
            .dial(far_peer.clone(), circuit.clone())
            .await
            .expect("answered"),
        Ok(()),
        "a second Dial joins it too"
    );
    let mut asked = Asked::default();
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while asked.requests(pid(&dialer_peer), pid(&far_peer)) == 0 {
        tokio::select! {
            _ = dialer.next_event() => {}
            event = relay.select_next_some() => {
                if let Libp2pSwarmEvent::Behaviour(SilentRelayEvent::Relay(e)) = &event {
                    asked.note(e);
                }
            }
            () = tokio::time::sleep_until(deadline) => panic!("the relay was never asked"),
        }
    }
    let quiet = tokio::time::Instant::now() + WINDOW;
    loop {
        tokio::select! {
            _ = dialer.next_event() => {}
            event = relay.select_next_some() => {
                if let Libp2pSwarmEvent::Behaviour(SilentRelayEvent::Relay(e)) = &event {
                    asked.note(e);
                }
            }
            () = tokio::time::sleep_until(quiet) => break,
        }
    }
    assert_eq!(
        asked.requests(pid(&dialer_peer), pid(&far_peer)),
        1,
        "a second circuit was asked for while the first dial was in flight: {asked:?}"
    );
    dialer.shutdown().await.expect("shutdown");
}
