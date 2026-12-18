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
//! - that retry, passed over, spends none of the tick's budget: on a
//!   budget of one, another peer's retry falling due while the dial is in
//!   flight is dialled at once (it is the control of the pass-over: a
//!   retry taken and released spent the one slot);
//! - only a peer whose every route is a circuit is passed over: one with
//!   a direct route as well is taken and its direct route dialled while
//!   the circuit dial is in flight (the circuit-only peer of the first
//!   point is the control);
//! - and it is not stranded: when the circuit dial it was passed over for
//!   FAILS, the peer is dialled again by the scheduler;
//! - only an ADMITTED circuit dial joins: one the gate refuses (a held
//!   route) is answered with that refusal while another is in flight, and
//!   an admissible one beside it still joins (the control);
//! - the join is per PEER for an origin that takes its route from the
//!   book, and per RELAY for a `Dial` naming its own: a `Dial` through
//!   another relay than the circuit dial in flight is dialled, one through
//!   the same relay joins (the control);
//! - beside an OPEN relayed connection no origin that takes its route
//!   from the book dials a circuit: `DialPeer` with no direct candidate
//!   answers `Ok` and asks no relay, with one dials it alone (the direct
//!   route reached is the control) and arms no head-start fallback, and
//!   the reconnect scheduler's retry, left due by a direct route's failure
//!   beside it, dials the direct route and no circuit;
//! - the scheduler's own circuit retry that fails is retried again: its
//!   ticket carries the scheduler's claim though the gate admits it under
//!   `RelayCircuit`;
//! - with a circuit dial to the peer in flight, neither `DialPeer` (the
//!   path a held send and the discovery round take too) nor a second
//!   `Dial` of the circuit address makes another, and both are answered
//!   `Ok`; the first reaches the relay once (the control).
//!
//! - how long a join can last: a circuit dial through a relay that never
//!   answers -- one that accepts TCP and says nothing, and one that goes
//!   silent with the connection up -- ends at the transport's connection
//!   timeout, the profile's pre-auth handshake timeout (10 s by default,
//!   `PreAuthLimits`; `SwarmBuilder::with_connection_timeout` wraps the
//!   whole transport, the relay's included, in `TransportTimeout`), and a
//!   circuit dial to the same peer through a healthy relay joins it until
//!   then and is made after.
//!
//! What is NOT proved here: the head-start race's deferred circuit
//! (`path_race.rs`) meeting a circuit dial in flight, which needs a direct
//! candidate that stays unanswered past the head-start and so a black
//! hole this host does not have; it passes the same admission site as
//! every origin here (`dialing::attempt_dial`). Nor a `Dial` beside an
//! OPEN relayed connection, which is made -- a second path through another
//! relay is §25 item 2's and `Dial`'s alone, pinned by `relay_failover.rs`
//! -- while every book-route circuit dial there joins it (above). Nor the
//! in-flight dial ending in a settlement that reschedules nothing (an
//! undialable route, an identity mismatch), which a relay cannot be made
//! to produce here: the failure measured is the relay's denial, which
//! reschedules; the unit test `a_busy_peer_is_passed_over_without_
//! spending_the_budget` holds that a passed-over entry stays due.

#![allow(clippy::expect_used, clippy::panic)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::StreamExt as _;
use interweave_profile_identity::ProfileIdentity;
use interweave_transport_api::TransportIdentity;
use interweave_transport_libp2p::DialRefusal;
use interweave_transport_libp2p::runtime::relay_driver::RelayClientSettings;
use interweave_transport_libp2p::{SubstrateConfig, SwarmEvent, SwarmRuntime};
use interweave_transport_runtime::relay::ReservationConfig;
use interweave_transport_runtime::{DialDenial, TrustSources};
use interweave_trust_api::{InfrastructureSet, PeerTrustPolicy};
use libp2p::swarm::{NetworkBehaviour, SwarmEvent as Libp2pSwarmEvent};
use libp2p::{Multiaddr, PeerId, identify, identity, relay};

const PATIENCE: Duration = Duration::from_secs(20);

/// How long a negative is watched for before it counts: past the 2 s a
/// circuit waits for its relay's Identify (`DCUTR.md` §2), so a circuit
/// a fix let through late would still be seen.
const WINDOW: Duration = Duration::from_secs(4);

/// The peer retry delay after a failed dial (ADR-0011 A 2026-11-14).
const RETRY: Duration = Duration::from_secs(30);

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
/// destination): a request is a circuit dial that left the dialer,
/// whatever the relay answered.
type Asked = Arc<Mutex<Vec<(PeerId, PeerId)>>>;

fn note(asked: &Asked, event: &relay::Event) {
    if let relay::Event::CircuitReqAccepted {
        src_peer_id,
        dst_peer_id,
        ..
    }
    | relay::Event::CircuitReqDenied {
        src_peer_id,
        dst_peer_id,
        ..
    } = event
    {
        asked
            .lock()
            .expect("unpoisoned")
            .push((*src_peer_id, *dst_peer_id));
    }
}

fn requests(asked: &Asked, from: &TransportIdentity, to: &TransportIdentity) -> usize {
    let pair = (pid(from), pid(to));
    asked
        .lock()
        .expect("unpoisoned")
        .iter()
        .filter(|c| **c == pair)
        .count()
}

/// A relay running on its own task: its peer, its address, what it was
/// asked, and a switch that stops the task polling it -- the relay goes
/// silent with its sockets open, as a hung process does.
struct Relay {
    peer: TransportIdentity,
    addr: Multiaddr,
    asked: Asked,
    paused: Arc<std::sync::atomic::AtomicBool>,
}

impl Relay {
    async fn identifying() -> Self {
        let keys = identity::Keypair::generate_ed25519();
        let peer = identity_of(&keys);
        let mut swarm = swarm(keys, |k| IdentifyingRelay {
            identify: identify::Behaviour::new(identify::Config::new(
                "/interweave-relay-test-server/1".to_owned(),
                k.public(),
            )),
            relay: relay::Behaviour::new(k.public().to_peer_id(), relay::Config::default()),
            ping: libp2p::ping::Behaviour::new(libp2p::ping::Config::new()),
        });
        let addr = bound(&mut swarm).await;
        let asked = Asked::default();
        let noted = asked.clone();
        let paused = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stopped = paused.clone();
        tokio::spawn(async move {
            loop {
                if stopped.load(std::sync::atomic::Ordering::Acquire) {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    continue;
                }
                tokio::select! {
                    event = swarm.select_next_some() => {
                        if let Libp2pSwarmEvent::Behaviour(IdentifyingRelayEvent::Relay(e)) = event {
                            note(&noted, &e);
                        }
                    }
                    () = tokio::time::sleep(Duration::from_millis(50)) => {}
                }
            }
        });
        Self {
            peer,
            addr,
            asked,
            paused,
        }
    }

    async fn silent() -> Self {
        let keys = identity::Keypair::generate_ed25519();
        let peer = identity_of(&keys);
        let mut swarm = swarm(keys, |k| SilentRelay {
            relay: relay::Behaviour::new(k.public().to_peer_id(), relay::Config::default()),
            ping: libp2p::ping::Behaviour::new(libp2p::ping::Config::new()),
        });
        let addr = bound(&mut swarm).await;
        let asked = Asked::default();
        let noted = asked.clone();
        let paused = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stopped = paused.clone();
        tokio::spawn(async move {
            loop {
                if stopped.load(std::sync::atomic::Ordering::Acquire) {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    continue;
                }
                tokio::select! {
                    event = swarm.select_next_some() => {
                        if let Libp2pSwarmEvent::Behaviour(SilentRelayEvent::Relay(e)) = event {
                            note(&noted, &e);
                        }
                    }
                    () = tokio::time::sleep(Duration::from_millis(50)) => {}
                }
            }
        });
        Self {
            peer,
            addr,
            asked,
            paused,
        }
    }

    /// The circuit to `target` through this relay.
    fn circuit_to(&self, target: &TransportIdentity) -> Multiaddr {
        circuit_of(&self.addr, &self.peer, target)
    }

    /// The direct address of this relay, for the dialer to connect to it.
    fn direct(&self) -> Multiaddr {
        format!("{}/p2p/{}", self.addr, self.peer.as_str())
            .parse()
            .expect("addr")
    }

    fn requests(&self, from: &TransportIdentity, to: &TransportIdentity) -> usize {
        requests(&self.asked, from, to)
    }
}

fn identity_of(keys: &identity::Keypair) -> TransportIdentity {
    TransportIdentity::parse(keys.public().to_peer_id().to_base58()).expect("canonical")
}

fn pid(peer: &TransportIdentity) -> PeerId {
    peer.as_str().parse().expect("a libp2p identity")
}

fn new_peer() -> TransportIdentity {
    ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id")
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

/// A circuit to `target` through `relay` at a CLOSED port, dialled and
/// failed at the hop: the route through that relay is held and `target`'s
/// retry waits on the relay's first connection (ADR-0011 A 2026-10-09).
async fn fail_at_the_hop(
    dialer: &mut SwarmRuntime,
    target: &TransportIdentity,
    relay: &TransportIdentity,
) {
    let closed = interweave_test_support::net::free_port(std::net::Ipv4Addr::LOCALHOST);
    let unreached: Multiaddr = format!("/ip4/127.0.0.1/tcp/{closed}")
        .parse()
        .expect("addr");
    assert_eq!(
        dialer
            .dial(target.clone(), circuit_of(&unreached, relay, target))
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
                    return;
                }
            }
            () = tokio::time::sleep_until(deadline) => panic!("the circuit never failed at its hop"),
        }
    }
}

/// Connect `relay` directly and wait for it: what makes the retries
/// waiting on it due.
async fn connect(dialer: &mut SwarmRuntime, relay: &Relay) {
    assert_eq!(
        dialer
            .dial(relay.peer.clone(), relay.direct())
            .await
            .expect("answered"),
        Ok(())
    );
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        tokio::select! {
            event = dialer.next_event() => {
                if let SwarmEvent::Connected { peer, .. } = event.expect("alive")
                    && peer == relay.peer
                {
                    return;
                }
            }
            () = tokio::time::sleep_until(deadline) => panic!("the relay never connected"),
        }
    }
}

/// Drive `dialer` until `done` holds or `within` passes; whether it held.
async fn drive_until(
    dialer: &mut SwarmRuntime,
    within: Duration,
    mut done: impl FnMut() -> bool,
) -> bool {
    let deadline = tokio::time::Instant::now() + within;
    while !done() {
        tokio::select! {
            _ = dialer.next_event() => {}
            () = tokio::time::sleep(Duration::from_millis(50)) => {}
        }
        if tokio::time::Instant::now() >= deadline {
            return done();
        }
    }
    true
}

/// Drive `dialer` for `window`, for a negative to be read after.
async fn drive_for(dialer: &mut SwarmRuntime, window: Duration) {
    drive_until(dialer, window, || false).await;
}

fn dialer_with(config: SubstrateConfig, trust: TrustSources) -> (SwarmRuntime, TransportIdentity) {
    let id = ProfileIdentity::generate();
    let peer = id.transport_identity().expect("peer id");
    let runtime = SwarmRuntime::start(
        &id,
        SubstrateConfig {
            relay_client: Some(client_without_relays()),
            ..config
        },
        trust,
    )
    .expect("the dialer starts");
    (runtime, peer)
}

/// THE ORDER THE DESKTOP CASE MET: a command's circuit is in flight when
/// the scheduler's retry falls due, and the scheduler dials no second.
///
/// The far end is known by a circuit through relay ONE at a closed port:
/// the first dial fails at the hop, which holds the route and leaves the
/// peer's retry waiting on relay one. A `Dial` of the far end's circuit
/// through relay TWO is admitted -- a hold is the relay's -- and stays in
/// flight for 2 s, since relay two speaks no Identify. Inside that window
/// relay one is connected directly, which makes the retry due at once;
/// the scheduler's dial would be a second circuit, through relay one. The
/// control: relay two sees the command's circuit, the one dial that was
/// asked for first.
#[tokio::test]
async fn the_scheduler_dials_no_circuit_while_another_origins_circuit_is_in_flight() {
    let one = Relay::identifying().await;
    let two = Relay::silent().await;
    let far = new_peer();
    // Relay one is data-plane too, so the test can dial it directly.
    let (mut dialer, me) = dialer_with(
        SubstrateConfig::default(),
        trust(&[&far, &one.peer], &[&one.peer, &two.peer]),
    );

    fail_at_the_hop(&mut dialer, &far, &one.peer).await;
    assert_eq!(
        dialer
            .dial(far.clone(), two.circuit_to(&far))
            .await
            .expect("the command reaches the task"),
        Ok(()),
        "a circuit through another relay is admitted"
    );
    connect(&mut dialer, &one).await;
    assert!(
        drive_until(&mut dialer, PATIENCE, || two.requests(&me, &far) > 0).await,
        "relay two was never asked"
    );
    drive_for(&mut dialer, WINDOW).await;
    assert_eq!(
        two.requests(&me, &far),
        1,
        "the control: the command's circuit reached relay two once"
    );
    assert_eq!(
        one.requests(&me, &far),
        0,
        "the scheduler's retry dialled a second circuit while the first was in flight"
    );
    dialer.shutdown().await.expect("shutdown");
}

/// A RETRY PASSED OVER SPENDS NONE OF THE TICK'S BUDGET. The scheduler
/// holds a budget of one and a tick an hour long, so every retry here is
/// a wake's, and the one slot is all there is. `far`'s retry falls due at
/// relay one's connection while a command's circuit dial to `far` is in
/// flight through silent relay two; `other`'s falls due after it, at
/// relay three's. Taken and released, `far`'s retry spent the slot and
/// `other` waited for the tick; passed over, `other` is dialled at once --
/// relay three is asked, which is the control that the slot was there.
#[tokio::test]
async fn a_retry_behind_a_circuit_dial_in_flight_spends_no_budget() {
    let one = Relay::identifying().await;
    let two = Relay::silent().await;
    let three = Relay::identifying().await;
    let (far, other) = (new_peer(), new_peer());
    let (mut dialer, me) = dialer_with(
        SubstrateConfig {
            retry_tick: Duration::from_secs(3_600),
            max_retries_per_tick: 1,
            ..SubstrateConfig::default()
        },
        trust(
            &[&far, &other, &one.peer, &three.peer],
            &[&one.peer, &two.peer, &three.peer],
        ),
    );

    fail_at_the_hop(&mut dialer, &far, &one.peer).await;
    fail_at_the_hop(&mut dialer, &other, &three.peer).await;
    assert_eq!(
        dialer
            .dial(far.clone(), two.circuit_to(&far))
            .await
            .expect("the command reaches the task"),
        Ok(())
    );
    connect(&mut dialer, &one).await;
    connect(&mut dialer, &three).await;
    assert!(
        drive_until(&mut dialer, WINDOW, || three.requests(&me, &other) > 0).await,
        "the retry due behind the passed-over one was not dialled: the slot was spent"
    );
    assert_eq!(
        one.requests(&me, &far),
        0,
        "and the passed-over retry dialled nothing"
    );
    dialer.shutdown().await.expect("shutdown");
}

/// A RETRY PASSED OVER IS NOT STRANDED: the circuit dial it was passed
/// over for FAILS -- relay two denies it, the far end holding no
/// reservation -- and the scheduler dials the peer again, within the
/// retry delay that failure set and the patience beside it. What a claim
/// held for a dial the scheduler does not own would never do.
#[tokio::test]
async fn a_retry_passed_over_for_a_circuit_dial_that_fails_is_still_made() {
    let one = Relay::identifying().await;
    let two = Relay::silent().await;
    let far = new_peer();
    let (mut dialer, me) = dialer_with(
        SubstrateConfig::default(),
        trust(&[&far, &one.peer], &[&one.peer, &two.peer]),
    );

    fail_at_the_hop(&mut dialer, &far, &one.peer).await;
    assert_eq!(
        dialer
            .dial(far.clone(), two.circuit_to(&far))
            .await
            .expect("the command reaches the task"),
        Ok(())
    );
    connect(&mut dialer, &one).await;
    assert!(
        drive_until(&mut dialer, PATIENCE, || two.requests(&me, &far) == 1).await,
        "the command's circuit never reached relay two"
    );
    assert_eq!(one.requests(&me, &far), 0, "passed over meanwhile");
    assert!(
        drive_until(&mut dialer, RETRY + PATIENCE, || {
            one.requests(&me, &far) + two.requests(&me, &far) > 1
        })
        .await,
        "the peer was never dialled again after the circuit dial failed"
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
    let relay = Relay::silent().await;
    let far = new_peer();
    let (mut dialer, me) = dialer_with(SubstrateConfig::default(), trust(&[&far], &[&relay.peer]));
    let circuit = relay.circuit_to(&far);
    assert!(
        dialer
            .add_address(far.clone(), circuit.clone())
            .await
            .expect("answered"),
        "the operator's circuit route is booked"
    );

    assert_eq!(
        dialer
            .dial(far.clone(), circuit.clone())
            .await
            .expect("answered"),
        Ok(()),
        "the first circuit dial is admitted"
    );
    assert_eq!(
        dialer.dial_peer(far.clone()).await.expect("answered"),
        Ok(()),
        "DialPeer joins the circuit dial in flight"
    );
    assert_eq!(
        dialer
            .dial(far.clone(), circuit.clone())
            .await
            .expect("answered"),
        Ok(()),
        "a second Dial joins it too"
    );
    assert!(
        drive_until(&mut dialer, PATIENCE, || relay.requests(&me, &far) > 0).await,
        "the relay was never asked"
    );
    drive_for(&mut dialer, WINDOW).await;
    assert_eq!(
        relay.requests(&me, &far),
        1,
        "a second circuit was asked for while the first dial was in flight"
    );
    dialer.shutdown().await.expect("shutdown");
}

/// ONLY AN ADMITTED CIRCUIT DIAL JOINS (#938 review F1). With a circuit
/// dial to `far` in flight through silent relay two, a `DialPeer` -- a
/// book route, which WOULD join that dial per peer whichever relay it
/// names -- over the book's one route, relay one's circuit that a hop
/// failure holds, is answered `RouteHeld`, the gate's refusal, not `Ok`
/// (review of 66a15a51, F2: a `Dial` through relay one would not join a
/// dial through relay two whatever the gate said, so it pinned nothing);
/// the control: a second `Dial` through relay two, which the gate admits,
/// still joins, and relay two is asked once and relay one never.
#[tokio::test]
async fn a_circuit_dial_the_gate_refuses_is_refused_not_joined() {
    let one = Relay::identifying().await;
    let two = Relay::silent().await;
    let far = new_peer();
    let (mut dialer, me) = dialer_with(
        SubstrateConfig::default(),
        trust(&[&far], &[&one.peer, &two.peer]),
    );

    fail_at_the_hop(&mut dialer, &far, &one.peer).await;
    assert_eq!(
        dialer
            .dial(far.clone(), two.circuit_to(&far))
            .await
            .expect("answered"),
        Ok(()),
        "a circuit through another relay is admitted"
    );
    assert_eq!(
        dialer.dial_peer(far.clone()).await.expect("answered"),
        Err(DialRefusal::Policy(DialDenial::RouteHeld)),
        "the held route is refused, not joined"
    );
    assert_eq!(
        dialer
            .dial(far.clone(), two.circuit_to(&far))
            .await
            .expect("answered"),
        Ok(()),
        "the control: an admissible circuit dial joins"
    );
    assert!(
        drive_until(&mut dialer, PATIENCE, || two.requests(&me, &far) > 0).await,
        "relay two was never asked"
    );
    drive_for(&mut dialer, WINDOW).await;
    assert_eq!(two.requests(&me, &far), 1, "relay two was asked once");
    assert_eq!(one.requests(&me, &far), 0, "relay one never");
    dialer.shutdown().await.expect("shutdown");
}

/// A RETRY WITH A DIRECT ROUTE IS NOT PASSED OVER, AND ITS WALK JOINS THE
/// CIRCUIT AND DIALS THE DIRECT ROUTE (#938 review F2; review of 68031f96,
/// F2). A hop failure through relay three (a closed port) leaves `far`'s
/// retry standing; a `Dial` through silent relay two is then in flight for
/// 2 s. Booking a circuit through relay one makes the retry due at once --
/// an untried route (`ConnectionManager::learn_address`) -- and, every
/// route a circuit, it is passed over; booking a direct route makes it due
/// again and it is taken. The walk's FIRST candidate is relay one's
/// circuit -- untried like the direct route, so the book's tie-break on
/// the address decides, and the direct listener's port is chosen to sort
/// after it -- so the walk joins it (relay one asked nothing) and goes on
/// to the direct route, which is dialled (reached once) and holds the
/// claim: held open, its dial stays in flight, and no later tick dials it
/// a second time.
#[tokio::test]
async fn a_retry_with_a_direct_route_is_dialled_while_a_circuit_dial_is_in_flight() {
    let one = Relay::identifying().await;
    let two = Relay::silent().await;
    let three = new_peer();
    let far = new_peer();
    // THE ORDER THE WALK TAKES, set by the book's tie-break (`(recently
    // good, failures, address)`, both untried): relay one's circuit key
    // -- the route less `far`'s own suffix -- before the direct route's.
    let circuit_key = format!("{}/p2p/{}/p2p-circuit", one.addr, one.peer.as_str());
    let (direct, count) = loop {
        let (direct, count) = listener(true).await;
        if circuit_key < direct.to_string() {
            break (direct, count);
        }
    };
    let (mut dialer, me) = dialer_with(
        SubstrateConfig::default(),
        trust(&[&far], &[&one.peer, &two.peer, &three]),
    );

    fail_at_the_hop(&mut dialer, &far, &three).await;
    assert_eq!(
        dialer
            .dial(far.clone(), two.circuit_to(&far))
            .await
            .expect("answered"),
        Ok(())
    );
    assert!(
        dialer
            .add_address(far.clone(), one.circuit_to(&far))
            .await
            .expect("answered"),
        "relay one's circuit is booked"
    );
    assert!(
        dialer
            .add_address(far.clone(), direct)
            .await
            .expect("answered"),
        "the direct route is booked"
    );
    assert!(
        drive_until(&mut dialer, WINDOW, || reached(&count) > 0).await,
        "the scheduler did not dial the direct route while the circuit dial was in flight"
    );
    drive_for(&mut dialer, WINDOW).await;
    assert_eq!(
        reached(&count),
        1,
        "the direct dial holds the claim: no later tick dials it again"
    );
    assert_eq!(one.requests(&me, &far), 0, "relay one's circuit joined");
    dialer.shutdown().await.expect("shutdown");
}

/// The first `DialFailed` naming `peer`, and how long after `since` it came.
async fn failed_after(
    dialer: &mut SwarmRuntime,
    peer: &TransportIdentity,
    since: tokio::time::Instant,
) -> Duration {
    let deadline = since + RETRY;
    loop {
        tokio::select! {
            event = dialer.next_event() => {
                if let SwarmEvent::DialFailed { peer: Some(p), .. } = event.expect("alive")
                    && p == *peer
                {
                    return since.elapsed();
                }
            }
            () = tokio::time::sleep_until(deadline) => panic!("the circuit dial never ended"),
        }
    }
}

/// The bound a hung circuit dial puts on a join, asserted from both sides:
/// not before the handshake timeout less a margin, not after it plus one.
fn assert_bounded_by_the_handshake_timeout(what: &str, took: Duration) {
    let timeout = Duration::from_millis(
        interweave_transport_runtime::preauth::PreAuthLimits::default().handshake_timeout_ms(),
    );
    eprintln!("{what}: the circuit dial ended after {took:?} (handshake timeout {timeout:?})");
    assert!(
        took + Duration::from_secs(1) >= timeout && took <= timeout + Duration::from_secs(3),
        "{what}: ended after {took:?}, not at the {timeout:?} handshake timeout"
    );
}

/// A RELAY THAT ACCEPTS TCP AND NEVER ANSWERS holds a circuit dial through
/// it for the handshake timeout and no longer; a `DialPeer` over the
/// book's circuit through a healthy relay joins it until then (relay two
/// asked nothing) and a dial is made after (relay two asked once): the
/// control.
#[tokio::test]
async fn a_circuit_dial_through_a_relay_that_never_answers_ends_at_the_handshake_timeout() {
    let hole = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("binds");
    let hole_addr: Multiaddr = format!(
        "/ip4/127.0.0.1/tcp/{}",
        hole.local_addr().expect("bound").port()
    )
    .parse()
    .expect("addr");
    tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((socket, _)) = hole.accept().await {
            held.push(socket);
        }
    });
    let hole_peer = identity_of(&identity::Keypair::generate_ed25519());
    let two = Relay::identifying().await;
    let far = new_peer();
    let (mut dialer, me) = dialer_with(
        SubstrateConfig::default(),
        trust(&[&far], &[&hole_peer, &two.peer]),
    );

    // THE HEALTHY ROUTE IS THE BOOK'S, so the dial over it is a book
    // route's, joined per peer; a `Dial` naming it would be dialled
    // (`a_dial_through_another_relay_is_dialled_while_a_circuit_dial_is_in_flight`).
    assert!(
        dialer
            .add_address(far.clone(), two.circuit_to(&far))
            .await
            .expect("answered"),
        "the healthy circuit route is booked"
    );
    let since = tokio::time::Instant::now();
    assert_eq!(
        dialer
            .dial(far.clone(), circuit_of(&hole_addr, &hole_peer, &far))
            .await
            .expect("answered"),
        Ok(())
    );
    assert_eq!(
        dialer.dial_peer(far.clone()).await.expect("answered"),
        Ok(()),
        "joined while the hung dial is in flight"
    );
    let took = failed_after(&mut dialer, &far, since).await;
    assert_bounded_by_the_handshake_timeout("a relay that accepts and never answers", took);
    assert_eq!(
        two.requests(&me, &far),
        0,
        "the healthy relay was joined, not asked"
    );
    assert_eq!(
        dialer
            .dial(far.clone(), two.circuit_to(&far))
            .await
            .expect("answered"),
        Ok(())
    );
    assert!(
        drive_until(&mut dialer, PATIENCE, || two.requests(&me, &far) == 1).await,
        "the control: once the hung dial ended, the healthy relay is asked"
    );
    dialer.shutdown().await.expect("shutdown");
}

/// A RELAY THAT GOES SILENT WITH ITS CONNECTION UP -- connected, past the
/// 2 s Identify hold, then never polled again, its sockets open -- holds a
/// circuit dial through it for the handshake timeout too, counted from the
/// dial: the hop request is asked on the open connection and never
/// answered.
#[tokio::test]
async fn a_circuit_dial_through_a_relay_gone_silent_ends_at_the_handshake_timeout() {
    let relay = Relay::silent().await;
    let far = new_peer();
    let (mut dialer, _me) = dialer_with(
        SubstrateConfig::default(),
        trust(&[&far, &relay.peer], &[&relay.peer]),
    );
    connect(&mut dialer, &relay).await;
    drive_for(&mut dialer, Duration::from_secs(3)).await;
    relay
        .paused
        .store(true, std::sync::atomic::Ordering::Release);
    tokio::time::sleep(Duration::from_millis(200)).await;

    let since = tokio::time::Instant::now();
    assert_eq!(
        dialer
            .dial(far.clone(), relay.circuit_to(&far))
            .await
            .expect("answered"),
        Ok(())
    );
    let took = failed_after(&mut dialer, &far, since).await;
    assert_bounded_by_the_handshake_timeout("a relay gone silent with its connection up", took);
    dialer.shutdown().await.expect("shutdown");
}

/// THE JOIN IS PER RELAY FOR `Dial` (`CONNECTIVITY.md` §12, ruled
/// 2026-12-18): with a circuit dial to `far` in flight through silent relay
/// A, a `Dial` naming a circuit through relay B is the caller's own route
/// and is dialled -- relay B is asked -- while a second `Dial` through
/// relay A joins (the control: relay A is asked once).
#[tokio::test]
async fn a_dial_through_another_relay_is_dialled_while_a_circuit_dial_is_in_flight() {
    let a = Relay::silent().await;
    let b = Relay::identifying().await;
    let far = new_peer();
    let (mut dialer, me) = dialer_with(
        SubstrateConfig::default(),
        trust(&[&far], &[&a.peer, &b.peer]),
    );
    assert_eq!(
        dialer
            .dial(far.clone(), a.circuit_to(&far))
            .await
            .expect("answered"),
        Ok(())
    );
    assert_eq!(
        dialer
            .dial(far.clone(), b.circuit_to(&far))
            .await
            .expect("answered"),
        Ok(()),
        "the Dial through relay B is admitted"
    );
    assert_eq!(
        dialer
            .dial(far.clone(), a.circuit_to(&far))
            .await
            .expect("answered"),
        Ok(()),
        "the control: a Dial through relay A joins"
    );
    assert!(
        drive_until(&mut dialer, PATIENCE, || {
            a.requests(&me, &far) > 0 && b.requests(&me, &far) > 0
        })
        .await,
        "relay B was not asked: the Dial naming it was joined to relay A's"
    );
    drive_for(&mut dialer, WINDOW).await;
    assert_eq!(b.requests(&me, &far), 1, "relay B asked once");
    assert_eq!(
        a.requests(&me, &far),
        1,
        "relay A asked once: the second joined"
    );
    dialer.shutdown().await.expect("shutdown");
}

/// A listener this test owns, counting what reaches it: held open
/// (`keep_open`), so a dial to it stays in flight to the handshake timeout, or
/// closed at once, so a dial to it fails at once.
async fn listener(keep_open: bool) -> (Multiaddr, Arc<std::sync::atomic::AtomicUsize>) {
    let socket = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("binds");
    let addr: Multiaddr = format!(
        "/ip4/127.0.0.1/tcp/{}",
        socket.local_addr().expect("bound").port()
    )
    .parse()
    .expect("addr");
    let reached = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = reached.clone();
    tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((s, _)) = socket.accept().await {
            counted.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
            if keep_open {
                held.push(s);
            }
        }
    });
    (addr, reached)
}

fn reached(count: &Arc<std::sync::atomic::AtomicUsize>) -> usize {
    count.load(std::sync::atomic::Ordering::Acquire)
}

/// A dialer relayed to a target reserved on an identifying relay: the
/// relayed connection open (announced `Relayed`), the relay having
/// accepted that one circuit (the control the tests count from).
struct RelayedPair {
    relay: Relay,
    target: SwarmRuntime,
    target_peer: TransportIdentity,
    dialer: SwarmRuntime,
    me: TransportIdentity,
}

async fn relayed_pair() -> RelayedPair {
    relayed_pair_with(SubstrateConfig::default(), &[], &[]).await
}

/// [`relayed_pair`] with the dialer's `config` and `data_plane` and `infra`
/// peers trusted beside the target and its relay.
async fn relayed_pair_with(
    config: SubstrateConfig,
    data_plane: &[&TransportIdentity],
    infra: &[&TransportIdentity],
) -> RelayedPair {
    let relay = Relay::identifying().await;
    let dialer_id = ProfileIdentity::generate();
    let me = dialer_id.transport_identity().expect("peer id");
    let target_id = ProfileIdentity::generate();
    let target_peer = target_id.transport_identity().expect("peer id");
    let mut target = SwarmRuntime::start(
        &target_id,
        SubstrateConfig {
            relay_client: Some(RelayClientSettings {
                static_relays: vec![
                    interweave_transport_libp2p::runtime::relay_driver::StaticRelay {
                        peer: relay.peer.clone(),
                        address: relay.direct().to_string(),
                    },
                ],
                ..client_without_relays()
            }),
            ..SubstrateConfig::default()
        },
        trust(&[&me], &[&relay.peer]),
    )
    .expect("the target starts");
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        tokio::select! {
            event = target.next_event() => {
                if let Some(SwarmEvent::RelayReservationChanged {
                    outcome: interweave_transport_libp2p::RelayReservationOutcome::Accepted,
                    ..
                }) = event
                {
                    break;
                }
            }
            () = tokio::time::sleep_until(deadline) => panic!("the reservation was never accepted"),
        }
    }
    let mut trusted: Vec<&TransportIdentity> = vec![&target_peer];
    trusted.extend_from_slice(data_plane);
    let mut infrastructure: Vec<&TransportIdentity> = vec![&relay.peer];
    infrastructure.extend_from_slice(infra);
    let dialer = SwarmRuntime::start(
        &dialer_id,
        SubstrateConfig {
            relay_client: Some(client_without_relays()),
            ..config
        },
        trust(&trusted, &infrastructure),
    )
    .expect("the dialer starts");
    let mut pair = RelayedPair {
        relay,
        target,
        target_peer,
        dialer,
        me,
    };
    // Through `DialPeer` over the booked circuit, so the book holds it and
    // it is the peer's known-good route.
    assert!(
        pair.dialer
            .add_address(
                pair.target_peer.clone(),
                pair.relay.circuit_to(&pair.target_peer)
            )
            .await
            .expect("answered"),
        "the circuit route is booked"
    );
    assert_eq!(
        pair.dialer
            .dial_peer(pair.target_peer.clone())
            .await
            .expect("answered"),
        Ok(())
    );
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        tokio::select! {
            event = pair.dialer.next_event() => {
                if let SwarmEvent::Connected { peer, path } = event.expect("alive")
                    && peer == pair.target_peer
                {
                    assert_eq!(
                        path,
                        interweave_transport_libp2p::PeerPath::Relayed,
                        "the control: relayed"
                    );
                    break;
                }
            }
            _ = pair.target.next_event() => {}
            () = tokio::time::sleep_until(deadline) => panic!("the circuit never connected"),
        }
    }
    assert_eq!(
        pair.relay.requests(&pair.me, &pair.target_peer),
        1,
        "the control: one circuit"
    );
    pair
}

impl RelayedPair {
    /// Drive both runtimes for `window`.
    async fn settle(&mut self, window: Duration) {
        let until = tokio::time::Instant::now() + window;
        loop {
            tokio::select! {
                _ = self.dialer.next_event() => {}
                _ = self.target.next_event() => {}
                () = tokio::time::sleep_until(until) => return,
            }
        }
    }

    async fn stop(self) {
        self.dialer.shutdown().await.expect("shutdown");
        self.target.shutdown().await.expect("shutdown");
    }
}

/// BESIDE AN OPEN RELAYED CONNECTION, `DialPeer` WITH NO DIRECT CANDIDATE
/// answers `Ok` and dials nothing: the relay is asked for no second
/// circuit (`CONNECTIVITY.md` §12, ruled 2026-12-18).
#[tokio::test]
async fn a_dial_peer_beside_an_open_relayed_connection_with_no_direct_route_dials_nothing() {
    let mut pair = relayed_pair().await;
    assert_eq!(
        pair.dialer
            .dial_peer(pair.target_peer.clone())
            .await
            .expect("answered"),
        Ok(()),
        "answered by the relayed connection"
    );
    pair.settle(WINDOW).await;
    assert_eq!(
        pair.relay.requests(&pair.me, &pair.target_peer),
        1,
        "a second circuit beside the open relayed connection"
    );
    pair.stop().await;
}

/// BESIDE AN OPEN RELAYED CONNECTION, `DialPeer` WITH A DIRECT CANDIDATE
/// dials it alone and ARMS NO HEAD-START FALLBACK: the direct listener is
/// reached (the control), held open so the direct dial is still in flight
/// when the 750 ms head-start would have run out -- and the relayed
/// connection is closed inside it (the target revokes the dialer), so an
/// armed fallback would find no relayed connection to join and dial its
/// circuit. The relay is asked for no second circuit.
#[tokio::test]
async fn a_dial_peer_beside_an_open_relayed_connection_dials_the_direct_route_alone() {
    let mut pair = relayed_pair().await;
    let (direct, count) = listener(true).await;
    assert!(
        pair.dialer
            .add_address(pair.target_peer.clone(), direct)
            .await
            .expect("answered"),
        "the direct route is booked"
    );
    assert_eq!(
        pair.dialer
            .dial_peer(pair.target_peer.clone())
            .await
            .expect("answered"),
        Ok(())
    );
    assert!(
        pair.target
            .set_trust(trust(&[], &[&pair.relay.peer]))
            .await
            .expect("trust installs")
            >= 1,
        "the relayed connection is closed inside the head-start"
    );
    pair.settle(WINDOW).await;
    assert!(
        reached(&count) > 0,
        "the control: the direct route was dialled"
    );
    assert_eq!(
        pair.relay.requests(&pair.me, &pair.target_peer),
        1,
        "a head-start fallback was armed beside the open relayed connection and dialled a circuit"
    );
    pair.stop().await;
}

/// THE RECONNECT SCHEDULER BESIDE AN OPEN RELAYED CONNECTION. A retry can
/// stand for a peer that is connected: the connection's success cleared
/// the last one, but a dial to the peer that fails afterwards schedules
/// another (`record_failure`) -- here `DialPeer`'s direct dial to a
/// listener that closes at once. When it falls due the walk's first
/// candidate is the circuit, the book's known-good route; it dials no
/// circuit, and dials the direct route (reached a second time: the
/// control that the retry ran).
#[tokio::test]
async fn a_retry_due_beside_an_open_relayed_connection_dials_no_circuit() {
    let mut pair = relayed_pair().await;
    let (direct, count) = listener(false).await;
    assert!(
        pair.dialer
            .add_address(pair.target_peer.clone(), direct)
            .await
            .expect("answered"),
        "the direct route is booked"
    );
    assert_eq!(
        pair.dialer
            .dial_peer(pair.target_peer.clone())
            .await
            .expect("answered"),
        Ok(())
    );
    let deadline = tokio::time::Instant::now() + RETRY + PATIENCE;
    while reached(&count) < 2 {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the scheduler never retried the direct route ({} reached)",
            reached(&count)
        );
        pair.settle(Duration::from_millis(200)).await;
    }
    pair.settle(WINDOW).await;
    assert_eq!(
        pair.relay.requests(&pair.me, &pair.target_peer),
        1,
        "the scheduler's retry dialled a circuit beside the open relayed connection"
    );
    pair.stop().await;
}

/// THE SCHEDULER'S OWN CIRCUIT RETRY THAT FAILS IS RETRIED AGAIN. `far` is
/// known by a circuit alone and never reserved, so every circuit dial is
/// denied by the relay -- a transient failure. The first is a `Dial`; the
/// scheduler retries at 30 s under `RelayCircuit`, is denied, and retries
/// again at 60 s: the relay is asked three times. Before its ticket
/// carried the scheduler's claim (`DialTicket::carry_scheduler_claim`) the
/// second failure rescheduled the retry still claimed, and the relay was
/// asked twice and never again.
#[tokio::test]
async fn a_scheduler_circuit_retry_that_fails_is_retried_again() {
    let relay = Relay::identifying().await;
    let far = new_peer();
    let (mut dialer, me) = dialer_with(SubstrateConfig::default(), trust(&[&far], &[&relay.peer]));
    assert_eq!(
        dialer
            .dial(far.clone(), relay.circuit_to(&far))
            .await
            .expect("answered"),
        Ok(())
    );
    assert!(
        drive_until(&mut dialer, RETRY + RETRY + PATIENCE, || {
            relay.requests(&me, &far) >= 3
        })
        .await,
        "the scheduler stopped retrying after its own circuit dial failed: asked {}",
        relay.requests(&me, &far)
    );
    dialer.shutdown().await.expect("shutdown");
}

/// A JOINED `Dial` KEEPS ITS ROUTE (#938 review of 68031f96, F1). `far` is
/// known by nothing but the `Dial`s here, and a `Dial` books its route only
/// when it settles. With a circuit dial through silent relay A in flight, a
/// second `Dial` names another address of the SAME relay -- a closed port
/// -- and joins; its route is booked as it joins, so the in-flight dial's
/// settlement and the retry carry it: `DialPeer`, which dials from the book
/// alone, finds it and joins too (`Ok`), where an empty book answers
/// `NoKnownAddress` -- the control, asked before the second `Dial`.
#[tokio::test]
async fn a_joined_dial_books_the_route_it_named() {
    let a = Relay::silent().await;
    let far = new_peer();
    let (mut dialer, me) = dialer_with(SubstrateConfig::default(), trust(&[&far], &[&a.peer]));
    assert_eq!(
        dialer
            .dial(far.clone(), a.circuit_to(&far))
            .await
            .expect("answered"),
        Ok(())
    );
    assert_eq!(
        dialer.dial_peer(far.clone()).await.expect("answered"),
        Err(DialRefusal::NoKnownAddress),
        "the control: the book holds nothing yet"
    );
    let closed = interweave_test_support::net::free_port(std::net::Ipv4Addr::LOCALHOST);
    let other: Multiaddr = format!("/ip4/127.0.0.1/tcp/{closed}")
        .parse()
        .expect("addr");
    assert_eq!(
        dialer
            .dial(far.clone(), circuit_of(&other, &a.peer, &far))
            .await
            .expect("answered"),
        Ok(()),
        "another address of the same relay joins"
    );
    assert_eq!(
        dialer.dial_peer(far.clone()).await.expect("answered"),
        Ok(()),
        "the joined Dial's route was not booked"
    );
    assert!(
        drive_until(&mut dialer, PATIENCE, || a.requests(&me, &far) > 0).await,
        "relay A was never asked"
    );
    drive_for(&mut dialer, WINDOW).await;
    assert_eq!(a.requests(&me, &far), 1, "joined, not dialled");
    dialer.shutdown().await.expect("shutdown");
}

/// A RETRY BESIDE AN OPEN RELAYED CONNECTION SPENDS NO BUDGET (review of
/// 66a15a51, F1). The budget is one and the tick an hour long, so every
/// retry here is a wake's. The target holds an open relayed connection;
/// a `Dial` naming a circuit through relay two at a closed port fails at
/// the hop and leaves the target's retry waiting on relay two, its every
/// route a circuit, so it would only join the open relayed connection.
/// Relay two's connection makes it due; `other`'s retry, waiting on relay
/// three, falls due after it. Taken and released, the target's retry
/// spent the one slot and `other` waited for the tick; passed over,
/// `other` is dialled at once -- relay three is asked, the control that
/// the slot was there -- and the target's relay is asked for no second
/// circuit.
#[tokio::test]
async fn a_retry_beside_an_open_relayed_connection_spends_no_budget() {
    let two = Relay::identifying().await;
    let three = Relay::identifying().await;
    let other = new_peer();
    let mut pair = relayed_pair_with(
        SubstrateConfig {
            retry_tick: Duration::from_secs(3_600),
            max_retries_per_tick: 1,
            ..SubstrateConfig::default()
        },
        &[&other, &two.peer, &three.peer],
        &[&two.peer, &three.peer],
    )
    .await;
    let target = pair.target_peer.clone();
    fail_at_the_hop(&mut pair.dialer, &target, &two.peer).await;
    fail_at_the_hop(&mut pair.dialer, &other, &three.peer).await;
    connect(&mut pair.dialer, &two).await;
    connect(&mut pair.dialer, &three).await;
    assert!(
        drive_until(&mut pair.dialer, WINDOW, || three
            .requests(&pair.me, &other)
            > 0)
        .await,
        "the retry due behind the one beside the relayed connection was not dialled: the slot was spent"
    );
    assert_eq!(
        pair.relay.requests(&pair.me, &target),
        1,
        "no second circuit beside the open relayed connection"
    );
    assert_eq!(
        two.requests(&pair.me, &target),
        0,
        "relay two asked nothing"
    );
    pair.stop().await;
}
