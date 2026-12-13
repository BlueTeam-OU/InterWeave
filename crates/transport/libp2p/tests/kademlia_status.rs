// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The status read's Kademlia block (ADR-0009 A 2026-12-11,
//! `kademlia-integration.md` §3), read through the public handle between
//! real peers over real sockets.
//!
//! WHAT IS WATCHED MOVING HERE: the block's absence with Kademlia off
//! beside its presence with it on; the mode, client and server; the
//! configured network's hash; the routing population and its non-empty
//! buckets as peers join; the active queries by class and the held
//! Kademlia dials while a walk waits on a peer that does not answer, and
//! both back to zero once it settles; the last progress, `None` on a
//! fresh node and a wall-clock time after a walk progressed.
//!
//! NOT WATCHED HERE: a library-started query left untracked, which makes
//! the bootstrap figure a floor. No wire case holds the backlog or the
//! ceiling open; `kademlia_driver.rs`'s unit test
//! `the_active_query_count_is_exact_for_commanded_work_and_a_floor_for_the_librarys`
//! holds both against the behaviour's own pool.
//!
//! Routing cases listen on the host's private address: ADR-0052 refuses
//! loopback where an address is learned.

#![allow(clippy::expect_used, clippy::panic)]

use std::num::NonZeroUsize;
use std::time::Duration;

use interweave_kademlia_control_api::{
    ActiveQueries, KademliaCommand, KademliaEvent, KademliaMode, KademliaStatus, LookupKey,
    QueryClass, QueryHandle,
};
use interweave_profile_identity::ProfileIdentity;
use interweave_transport_api::TransportIdentity;
use interweave_transport_libp2p::runtime::kademlia_driver::KademliaSettings;
use interweave_transport_libp2p::{RuntimeStatus, SubstrateConfig, SwarmEvent, SwarmRuntime};
use interweave_transport_runtime::TrustSources;
use interweave_trust_api::{InfrastructureSet, PeerTrustPolicy};
use libp2p::{Multiaddr, PeerId};

const PATIENCE: Duration = Duration::from_secs(30);

/// `kademlia-integration.md` §4's golden fixture.
const NETWORK: &str = "example-private-network";
const NETWORK_HASH: &str = "ssbtblqj7mexczivog5qfbfjvi";

fn trusting(peers: &[&TransportIdentity]) -> TrustSources {
    TrustSources::new(
        PeerTrustPolicy::new(peers.iter().map(|p| (*p).clone())).expect("a handful"),
        InfrastructureSet::default(),
    )
}

fn config(mode: KademliaMode) -> SubstrateConfig {
    SubstrateConfig {
        kademlia: Some(KademliaSettings {
            mode,
            network_id: NETWORK.to_owned(),
            kbucket_size: NonZeroUsize::new(20).expect("nonzero"),
            query_timeout: Duration::from_secs(20),
            parallelism: NonZeroUsize::new(3).expect("nonzero"),
            disjoint_query_paths: true,
            max_routing_peers: 256,
            max_results_per_query: NonZeroUsize::new(20).expect("nonzero"),
            max_concurrent_queries: NonZeroUsize::new(4).expect("nonzero"),
        }),
        ..SubstrateConfig::default()
    }
}

fn peer_id(identity: &TransportIdentity) -> PeerId {
    identity.as_str().parse().expect("a libp2p peer id")
}

async fn kademlia(runtime: &SwarmRuntime) -> KademliaStatus {
    runtime
        .status(None)
        .await
        .expect("answered")
        .kademlia
        .expect("Kademlia is on")
}

/// Read the status until `holds` is true of it, panicking past
/// [`PATIENCE`] with the last read. Draining events meanwhile, so the
/// runtime's outbox never stalls its task.
async fn status_until(
    runtime: &mut SwarmRuntime,
    what: &str,
    mut holds: impl FnMut(&RuntimeStatus) -> bool,
) -> RuntimeStatus {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let status = runtime.status(None).await.expect("answered");
        if holds(&status) {
            return status;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "no {what} within {PATIENCE:?}; last read: {:?}",
            status.kademlia
        );
        let _ = tokio::time::timeout(Duration::from_millis(50), runtime.next_event()).await;
    }
}

async fn wait_for(
    runtime: &mut SwarmRuntime,
    what: &str,
    mut predicate: impl FnMut(&SwarmEvent) -> bool,
) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        match tokio::time::timeout(remaining, runtime.next_event()).await {
            Ok(Some(event)) if predicate(&event) => return,
            Ok(Some(_)) => {}
            Ok(None) => panic!("the runtime stopped while waiting for {what}"),
            Err(elapsed) => panic!("no {what} within {PATIENCE:?} ({elapsed})"),
        }
    }
}

async fn listening(runtime: &SwarmRuntime, ip: std::net::Ipv4Addr) -> Multiaddr {
    runtime
        .listen(format!("/ip4/{ip}/tcp/0").parse().expect("valid"))
        .await
        .expect("listen accepted")
}

fn routed(event: &SwarmEvent, who: &TransportIdentity) -> bool {
    matches!(
        event,
        SwarmEvent::Kademlia {
            event: KademliaEvent::RoutingPeerAdded { peer },
        } if peer == who
    )
}

/// Off, the read carries no block at all; on, it carries one, in the mode
/// each node was configured with and with the configured network's hash,
/// and a fresh node's block reads an empty table, no query, no held dial
/// and no progress yet.
#[tokio::test]
async fn the_block_is_absent_with_kademlia_off_and_present_in_either_mode_with_it_on() {
    let stranger = ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id");
    let off = SwarmRuntime::start(
        &ProfileIdentity::generate(),
        SubstrateConfig::default(),
        trusting(&[&stranger]),
    )
    .expect("starts");
    assert_eq!(
        off.status(None).await.expect("answered").kademlia,
        None,
        "Kademlia is off"
    );

    for mode in [KademliaMode::Server, KademliaMode::Client] {
        let on = SwarmRuntime::start(
            &ProfileIdentity::generate(),
            config(mode),
            trusting(&[&stranger]),
        )
        .expect("starts");
        let block = on
            .status(None)
            .await
            .expect("answered")
            .kademlia
            .expect("Kademlia is on, so the block is there");
        assert_eq!(block.mode, mode);
        assert_eq!(block.protocol_hash.as_str(), NETWORK_HASH);
        assert_eq!(
            (block.routing_peer_count, block.nonempty_bucket_count),
            (0, 0)
        );
        assert_eq!(block.active_queries_by_class, ActiveQueries::default());
        assert_eq!(block.pending_behaviour_dials, 0);
        assert_eq!(block.last_query_progress_at, None, "no query has run");
        on.shutdown().await.expect("clean shutdown");
    }
    off.shutdown().await.expect("clean shutdown");
}

/// The routing table's population and its non-empty buckets, read from
/// the hub's behaviour as three trusted servers join it. Two of them sit
/// in one bucket of the hub's table and the third in another, chosen so,
/// so the two counts differ and neither can stand in for the other.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_routing_counts_follow_the_peers_that_join() {
    let ip = interweave_test_support::net::require_private_interface_v4();
    let hub_id = ProfileIdentity::generate();
    let hub_peer = hub_id.transport_identity().expect("peer id");
    let hub_key = libp2p::kad::KBucketKey::from(peer_id(&hub_peer));
    let bucket = |identity: &ProfileIdentity| {
        let peer = peer_id(&identity.transport_identity().expect("peer id"));
        libp2p::kad::KBucketKey::from(peer)
            .distance(&hub_key)
            .ilog2()
            .expect("not the hub")
    };
    // Half of all keys sit in the farthest bucket, and half do not.
    let mut farthest =
        std::iter::repeat_with(ProfileIdentity::generate).filter(|i| bucket(i) == 255);
    let leaves = [
        farthest.next().expect("endless"),
        farthest.next().expect("endless"),
        std::iter::repeat_with(ProfileIdentity::generate)
            .find(|i| bucket(i) != 255)
            .expect("endless"),
    ];
    let leaf_peers: Vec<TransportIdentity> = leaves
        .iter()
        .map(|l| l.transport_identity().expect("peer id"))
        .collect();

    let mut hub = SwarmRuntime::start(
        &hub_id,
        config(KademliaMode::Server),
        trusting(&leaf_peers.iter().collect::<Vec<_>>()),
    )
    .expect("hub");
    let hub_addr = listening(&hub, ip).await;
    let before = kademlia(&hub).await;
    assert_eq!(
        (before.routing_peer_count, before.nonempty_bucket_count),
        (0, 0),
        "nobody has joined"
    );

    let mut running = Vec::new();
    for leaf in &leaves {
        let runtime =
            SwarmRuntime::start(leaf, config(KademliaMode::Server), trusting(&[&hub_peer]))
                .expect("leaf");
        let _ = listening(&runtime, ip).await;
        runtime
            .dial(hub_peer.clone(), hub_addr.clone())
            .await
            .expect("delivered")
            .expect("admitted");
        running.push(runtime);
    }
    let mut seen = [false; 3];
    wait_for(&mut hub, "all three leaves routed at the hub", |e| {
        for (flag, peer) in seen.iter_mut().zip(&leaf_peers) {
            *flag = *flag || routed(e, peer);
        }
        seen.iter().all(|s| *s)
    })
    .await;

    let joined = kademlia(&hub).await;
    assert_eq!(joined.routing_peer_count, 3, "{joined:?}");
    assert_eq!(joined.nonempty_bucket_count, 2, "{joined:?}");

    hub.shutdown().await.expect("stops");
    for runtime in running {
        runtime.shutdown().await.expect("stops");
    }
}

/// Queries in flight by class, and the dials Kademlia holds, while a
/// walk waits on a routed peer that no longer answers: its port is held
/// by a bare TCP listener that completes the connect and never speaks,
/// so the walk's dial is admitted by the gate and stays unsettled. A
/// command-path dial held the same way is the control: it is a pending
/// dial of the gate's and not a Kademlia one. Closing the listener
/// resets the dials, and the block comes back to zero; the last
/// progress, `None` on the fresh node, is then a wall-clock time later
/// than any it read before the walk.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn queries_and_held_kademlia_dials_read_while_in_flight_and_zero_once_settled() {
    let ip = interweave_test_support::net::require_private_interface_v4();
    let asker_id = ProfileIdentity::generate();
    let gone_id = ProfileIdentity::generate();
    let asker_peer = asker_id.transport_identity().expect("peer id");
    let gone_peer = gone_id.transport_identity().expect("peer id");
    // Trusted and never started: the control dial's target.
    let control_peer = ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id");

    let started_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("after 1970")
        .as_millis();
    let started_at = u64::try_from(started_at).expect("fits");
    let mut asker = SwarmRuntime::start(
        &asker_id,
        config(KademliaMode::Client),
        trusting(&[&gone_peer, &control_peer]),
    )
    .expect("asker");
    let gone = SwarmRuntime::start(
        &gone_id,
        config(KademliaMode::Server),
        trusting(&[&asker_peer]),
    )
    .expect("gone");
    let _ = listening(&asker, ip).await;
    let gone_addr = listening(&gone, ip).await;
    assert_eq!(
        kademlia(&asker).await.last_query_progress_at,
        None,
        "no query has progressed on a fresh node"
    );

    asker
        .dial(gone_peer.clone(), gone_addr.clone())
        .await
        .expect("delivered")
        .expect("admitted");
    wait_for(&mut asker, "the peer routed at the asker", |e| {
        routed(e, &gone_peer)
    })
    .await;
    // The insertion starts the library's own bootstrap; let it settle.
    let quiet = status_until(&mut asker, "the asker idle", |s| {
        s.kademlia
            .as_ref()
            .is_some_and(|k| k.active_queries_by_class == ActiveQueries::default())
    })
    .await;
    let progress_before = quiet.kademlia.and_then(|k| k.last_query_progress_at);

    // The peer goes; a listener that never speaks takes its port.
    gone.shutdown().await.expect("stops");
    wait_for(
        &mut asker,
        "the peer's connection to close",
        |e| matches!(e, SwarmEvent::Disconnected { peer, .. } if *peer == gone_peer),
    )
    .await;
    let port = gone_addr
        .iter()
        .find_map(|p| match p {
            libp2p::multiaddr::Protocol::Tcp(port) => Some(port),
            _ => None,
        })
        .expect("a tcp port");
    let silent = std::net::TcpListener::bind((ip, port)).expect("the freed port");
    let control_silent = std::net::TcpListener::bind((ip, 0)).expect("a port");
    let control_addr: Multiaddr = format!(
        "/ip4/{ip}/tcp/{}",
        control_silent.local_addr().expect("bound").port()
    )
    .parse()
    .expect("valid");

    // THE CONTROL: a held command-path dial is the gate's, not Kademlia's.
    asker
        .dial(control_peer.clone(), control_addr)
        .await
        .expect("delivered")
        .expect("admitted");
    let control = asker.status(None).await.expect("answered");
    assert!(
        control.dial_gate.pending_dials >= 1,
        "{:?}",
        control.dial_gate
    );
    assert_eq!(
        control.kademlia.expect("on").pending_behaviour_dials,
        0,
        "a command-path dial is not a Kademlia one"
    );

    let commands = [
        (
            QueryClass::Bootstrap,
            LookupKey::KeySpacePoint { point: [0; 32] },
        ),
        (
            QueryClass::Targeted,
            LookupKey::Ed25519PublicKey { key: [0x42; 32] },
        ),
        (
            QueryClass::Exploration,
            LookupKey::KeySpacePoint { point: [0x43; 32] },
        ),
    ];
    for (i, (class, key)) in (1_u64..).zip(commands) {
        asker
            .kademlia(KademliaCommand::StartQuery {
                handle: QueryHandle::commanded(i),
                class,
                key,
            })
            .await
            .expect("command delivered");
    }
    let held = status_until(&mut asker, "the walks in flight on a held dial", |s| {
        s.kademlia.as_ref().is_some_and(|k| {
            let q = k.active_queries_by_class;
            q.bootstrap >= 1
                && q.targeted == 1
                && q.exploration == 1
                && k.pending_behaviour_dials >= 1
        })
    })
    .await
    .kademlia
    .expect("on");
    // Exact for the commanded classes; bootstrap may hold a library
    // query beside the commanded one.
    assert_eq!(held.active_queries_by_class.targeted, 1);
    assert_eq!(held.active_queries_by_class.exploration, 1);
    assert!(held.pending_behaviour_dials >= 1, "{held:?}");

    // The listeners close: the held connects are reset and the dials
    // fail, so the walks run out of peers and settle.
    drop(silent);
    drop(control_silent);
    let settled = status_until(&mut asker, "the walks settled", |s| {
        s.kademlia.as_ref().is_some_and(|k| {
            k.active_queries_by_class == ActiveQueries::default() && k.pending_behaviour_dials == 0
        })
    })
    .await
    .kademlia
    .expect("on");
    let progressed = settled
        .last_query_progress_at
        .expect("the walks progressed");
    assert!(
        progressed >= started_at,
        "{progressed} is a wall-clock time, not before the test began at {started_at}"
    );
    if let Some(before) = progress_before {
        assert!(progressed > before, "{progressed} moved past {before}");
    }

    asker.shutdown().await.expect("stops");
}
