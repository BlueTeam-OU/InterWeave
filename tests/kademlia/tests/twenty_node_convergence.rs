// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton

//! SPIKE-003's expected evidence "20-node convergence/resource behaviour
//! is acceptable with default bounds" (ADR-0034 rule 7), against the
//! production driver and provider rather than the spike's harness.
//!
//! Twenty mutually trusted server nodes, each a `SwarmRuntime` with its
//! own `KademliaDiscovery` provider, seeded as a STAR at one hub: every
//! leaf dials only the hub, so each other member must be discovered.
//! The hub learns the leaves from their INBOUND connections' Identify
//! (SPIKE-003's F3: under `BucketInserts::Manual` an inbound connection
//! inserts nothing, so a hub that only routed what it dialled would
//! answer every walk with an empty list).
//!
//! THE BOUNDS ARE THE DEFAULTS, LITERALLY: one `kademlia` entry naming
//! only `network_id` and `mode: server` is resolved by `profile-config`,
//! and both halves are translated from that one resolution — the driver
//! through `KademliaSettings::from_profile`, the provider field for
//! field as composition builds it (`crates/transport/composition/src/
//! discovery.rs`). The expected routing population is computed from the
//! resolved values, not written here.
//!
//! THE CLOCK IS COMPRESSED, and only the provider's: its pacing
//! (`exploration_interval` 60 s, `max_queries_per_minute` 6) reads the
//! `now_ms` the pump hands it, which runs `CLOCK_SPEEDUP` times real
//! time, so a minute of scheduling fits in seconds. Budgets and
//! intervals are unchanged values; the driver's own timers
//! (`query_timeout`) run in real time.
//!
//! The negative control is an OUTSIDER that trusts every member and is
//! trusted by the hub alone. The hub routes it, so the leaves' walks
//! are told about it; no leaf trusts it, so no leaf may seat it.
//!
//! # What this does not prove
//!
//! Which mechanism carries convergence. A leaf seated at the hub starts
//! libp2p-kad's automatic bootstrap through it, the provider's
//! explorations walk too, and a leaf dialling another is seated by that
//! leaf through the same inbound observation; the test asserts the
//! outcome, as SPIKE-003's K17 did, and not which of them reached it.
//! And the ceiling: at the default `max_routing_peers` (256) a population
//! of twenty cannot reach it, so the "within the ceiling" assertion here
//! is recorded, not load-bearing. The ceiling itself is pinned by the
//! driver's unit tests (`kademlia_driver.rs`,
//! `the_population_bound_is_not_an_address_freeze` and
//! `a_queued_update_cannot_grow_the_table_past_its_ceiling`).

#![allow(clippy::expect_used, clippy::panic)]

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use interweave_discovery_api::DiscoveryProvider;
use interweave_discovery_kademlia::{KademliaDiscovery, KademliaProviderConfig};
use interweave_kademlia_control_api::{KademliaCommand, KademliaEvent};
use interweave_profile_config::ProfileConfig;
use interweave_profile_config::kademlia::KademliaProfile;
use interweave_profile_identity::ProfileIdentity;
use interweave_transport_api::TransportIdentity;
use interweave_transport_libp2p::runtime::kademlia_driver::{KademliaSettings, network_hash};
use interweave_transport_libp2p::{SubstrateConfig, SwarmEvent, SwarmRuntime};
use interweave_transport_runtime::TrustSources;
use libp2p::Multiaddr;
use tokio::sync::watch;

/// The overlay's size, SPIKE-003's figure.
const MEMBERS: usize = 20;
const NETWORK: &str = "interweave-k17";
/// Long enough for a loaded host to seat twenty nodes' full meshes;
/// the measured wall time is printed beside it.
const CONVERGENCE: Duration = Duration::from_secs(150);
/// Kept after convergence, so a late seat of the outsider is seen.
const SETTLE: Duration = Duration::from_secs(3);
/// How much faster than real time the providers' clock runs.
const CLOCK_SPEEDUP: u64 = 10;
/// One pump pass waits this long for an event.
const PASS: Duration = Duration::from_millis(50);
/// `KADEMLIA_WIRE_MAJOR` in composition's `translate.rs`.
const WIRE_MAJOR: u32 = 1;

/// The `kademlia` entry with every §13 default, resolved by
/// `profile-config` as a daemon resolves its profile.
fn resolved_defaults() -> KademliaProfile {
    let doc = format!(
        "schema_version: 2
trust:
  policy: static-allowlist
  allowed_peers: []
endpoints:
  entries: []
discovery:
  providers:
    - type: kademlia
      enabled: true
      priority: 40
      config:
        network_id: {NETWORK}
        mode: server
"
    );
    let profile = ProfileConfig::parse_yaml(&doc).expect("the document parses");
    assert!(
        profile.validate().is_empty(),
        "the default entry validates: {:?}",
        profile.validate()
    );
    profile.discovery.providers[0]
        .config
        .kademlia_profile()
        .expect("resolves")
}

/// The provider's half of the same resolution, as composition maps it.
fn provider_config(k: &KademliaProfile) -> KademliaProviderConfig {
    KademliaProviderConfig {
        mode: k.mode,
        wire_major: WIRE_MAJOR,
        network_hash: network_hash(&k.network_id),
        candidate_ttl_ms: k.candidate_ttl_ms,
        targeted_lookup_cooldown_ms: u64::from(k.targeted_lookup_cooldown_ms),
        target_routing_peers: k.target_routing_peers,
        max_routing_peers: k.max_routing_peers,
        exploration_interval_ms: u64::from(k.exploration_interval_ms),
        exploration_jitter_percent: k.exploration_jitter_percent,
        max_concurrent_queries: k.max_concurrent_queries,
        max_queries_per_minute: k.max_queries_per_minute,
        bootstrap_min_interval_ms: u64::from(k.bootstrap_min_interval_ms),
        bootstrap_refresh_interval_ms: u64::from(k.bootstrap_refresh_interval_ms),
    }
}

fn trusting(peers: &BTreeSet<TransportIdentity>) -> TrustSources {
    TrustSources::new(
        interweave_trust_api::PeerTrustPolicy::new(peers.iter().cloned()).expect("twenty"),
        interweave_trust_api::InfrastructureSet::default(),
    )
}

/// What one node's pump reports, replaced on every pass.
#[derive(Debug, Clone, Default)]
struct View {
    /// The routing table, from the driver's own `RoutingPeerAdded` and
    /// `RoutingPeerRemoved`.
    routed: BTreeSet<TransportIdentity>,
    /// Every peer this node ever routed, departed or not.
    ever_routed: BTreeSet<TransportIdentity>,
    /// The largest table seen.
    max_routed: usize,
    /// The provider's effective target (§9.3), computed by the provider.
    effective_target: u32,
    /// Explorations the provider commanded.
    queries: usize,
}

struct Node {
    peer: TransportIdentity,
    view: watch::Receiver<View>,
    task: tokio::task::JoinHandle<()>,
}

/// Run one node: its runtime and provider pumped against each other, as
/// `overlay_health.rs` pumps one, until `stop` turns true.
fn pump(
    mut runtime: SwarmRuntime,
    mut provider: KademliaDiscovery,
    stop: watch::Receiver<bool>,
    seed: u8,
) -> (watch::Receiver<View>, tokio::task::JoinHandle<()>) {
    let (publish, view) = watch::channel(View::default());
    let task = tokio::spawn(async move {
        let started = Instant::now();
        let mut state = View::default();
        let mut entropy = [seed; 32];
        loop {
            if *stop.borrow() {
                break;
            }
            let now_ms = u64::try_from(started.elapsed().as_millis())
                .expect("a test-length run")
                .saturating_mul(CLOCK_SPEEDUP);
            // The entropy only has to differ per round; the lookup
            // point it becomes is not a security property here.
            entropy[1] = entropy[1].wrapping_add(1);
            entropy[2] = entropy[2].wrapping_add(entropy[1] / 7);
            let _ = provider.tick(now_ms, entropy);
            for command in provider.drain_commands(usize::MAX) {
                if matches!(command, KademliaCommand::StartQuery { .. }) {
                    state.queries += 1;
                }
                runtime
                    .kademlia(command)
                    .await
                    .expect("the channel takes it");
            }
            let _ = provider.drain_events(now_ms, usize::MAX);
            match tokio::time::timeout(PASS, runtime.next_event()).await {
                Ok(Some(SwarmEvent::Kademlia { event })) => {
                    match &event {
                        KademliaEvent::RoutingPeerAdded { peer } => {
                            state.routed.insert(peer.clone());
                            state.ever_routed.insert(peer.clone());
                            state.max_routed = state.max_routed.max(state.routed.len());
                        }
                        KademliaEvent::RoutingPeerRemoved { peer } => {
                            state.routed.remove(peer);
                        }
                        _ => {}
                    }
                    provider.ingest_driver_event(event, now_ms);
                }
                Ok(None) => panic!("a runtime stopped during the run"),
                Ok(Some(_)) | Err(_) => {}
            }
            state.effective_target = provider.routing_view().effective_target();
            publish.send_replace(state.clone());
        }
        runtime.shutdown().await.expect("stops");
    });
    (view, task)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn twenty_trusted_nodes_seeded_as_a_star_converge_within_default_bounds() {
    let ip = interweave_test_support::net::require_private_interface_v4();
    let profile = resolved_defaults();
    let settings = KademliaSettings::from_profile(&profile).expect("the defaults translate");
    let ceiling = settings.max_routing_peers;

    let members: Vec<ProfileIdentity> = (0..MEMBERS).map(|_| ProfileIdentity::generate()).collect();
    let member_peers: Vec<TransportIdentity> = members
        .iter()
        .map(|m| m.transport_identity().expect("identity"))
        .collect();
    let outsider_id = ProfileIdentity::generate();
    let outsider = outsider_id.transport_identity().expect("identity");
    let hub = member_peers[0].clone();

    let (stop_all, stop) = watch::channel(false);
    let mut runtimes = Vec::with_capacity(MEMBERS + 1);
    let mut trusted_by = Vec::with_capacity(MEMBERS + 1);
    for (i, id) in members.iter().enumerate() {
        let mut trusted: BTreeSet<TransportIdentity> = member_peers
            .iter()
            .filter(|p| **p != member_peers[i])
            .cloned()
            .collect();
        if i == 0 {
            // THE HUB TRUSTS THE OUTSIDER, and so routes it and names it
            // in its answers: the leaves' refusal is then a refusal of a
            // peer they were told about, not of one they never met.
            trusted.insert(outsider.clone());
        }
        let runtime = SwarmRuntime::start(
            id,
            SubstrateConfig {
                kademlia: Some(settings.clone()),
                ..SubstrateConfig::default()
            },
            trusting(&trusted),
        )
        .expect("a member starts");
        runtimes.push(runtime);
        trusted_by.push(trusted);
    }
    let outsider_trust: BTreeSet<TransportIdentity> = member_peers.iter().cloned().collect();
    runtimes.push(
        SwarmRuntime::start(
            &outsider_id,
            SubstrateConfig {
                kademlia: Some(settings.clone()),
                ..SubstrateConfig::default()
            },
            trusting(&outsider_trust),
        )
        .expect("the outsider starts"),
    );
    trusted_by.push(outsider_trust);

    let mut hub_addr: Option<Multiaddr> = None;
    for runtime in &mut runtimes {
        let addr = runtime
            .listen(format!("/ip4/{ip}/tcp/0").parse().expect("valid"))
            .await
            .expect("listens");
        hub_addr.get_or_insert(addr);
    }
    let hub_addr = hub_addr.expect("the hub listens");

    // Each node's provider trusts what its transport trusts: §9.3's
    // effective target is computed from that population.
    let started = Instant::now();
    let mut nodes = Vec::with_capacity(MEMBERS + 1);
    let peers: Vec<TransportIdentity> = member_peers
        .iter()
        .cloned()
        .chain(std::iter::once(outsider.clone()))
        .collect();
    for (i, (runtime, trusted)) in runtimes.into_iter().zip(trusted_by).enumerate() {
        if i != 0 {
            runtime
                .dial(hub.clone(), hub_addr.clone())
                .await
                .expect("delivered")
                .expect("the hub is admitted");
        }
        let mut provider = KademliaDiscovery::new(provider_config(&profile), peers[i].clone())
            .expect("the defaults are a valid provider config");
        provider.start(0).expect("starts");
        provider.set_remote_trusted(trusted);
        let (view, task) = pump(
            runtime,
            provider,
            stop.clone(),
            u8::try_from(i).expect("small"),
        );
        nodes.push(Node {
            peer: peers[i].clone(),
            view,
            task,
        });
    }
    let (members_nodes, outsider_node) = nodes.split_at(MEMBERS);
    let outsider_node = &outsider_node[0];

    // THE EXPECTED POPULATION, from the resolved defaults: §9.3's
    // effective target is the least of the configured target, the
    // ceiling and the trusted population — the hub trusts nineteen
    // members and the outsider, a leaf its eighteen fellow leaves and
    // the hub.
    let expected = |trusted_population: usize| -> usize {
        trusted_population
            .min(usize::try_from(profile.target_routing_peers).expect("fits"))
            .min(usize::try_from(profile.max_routing_peers).expect("fits"))
    };
    let expected_hub = expected(MEMBERS);
    let expected_leaf = expected(MEMBERS - 1);

    let deadline = started + CONVERGENCE;
    let converged_after = loop {
        let views: Vec<View> = members_nodes
            .iter()
            .map(|n| n.view.borrow().clone())
            .collect();
        let done = views
            .iter()
            .enumerate()
            .all(|(i, v)| v.routed.len() >= if i == 0 { expected_hub } else { expected_leaf });
        if done {
            break started.elapsed();
        }
        if Instant::now() >= deadline {
            let sizes: Vec<usize> = views.iter().map(|v| v.routed.len()).collect();
            stop_all.send_replace(true);
            panic!(
                "the overlay did not converge within {CONVERGENCE:?}: routing sizes {sizes:?} \
                 (hub expects {expected_hub}, each leaf {expected_leaf})"
            );
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    };
    tokio::time::sleep(SETTLE).await;
    stop_all.send_replace(true);

    let views: Vec<View> = members_nodes
        .iter()
        .map(|n| n.view.borrow().clone())
        .collect();
    let outsider_view = outsider_node.view.borrow().clone();
    let sizes: Vec<usize> = views.iter().map(|v| v.routed.len()).collect();
    let max_seen = views.iter().map(|v| v.max_routed).max().unwrap_or(0);
    let queries: usize = views.iter().map(|v| v.queries).sum();
    println!(
        "MEASURE twenty_node_convergence members={MEMBERS} wall_ms={} sizes={sizes:?} \
         max_table={max_seen} ceiling={ceiling} provider_queries={queries} \
         outsider_routes={}",
        converged_after.as_millis(),
        outsider_view.routed.len()
    );

    for (i, (node, view)) in members_nodes.iter().zip(&views).enumerate() {
        let want = if i == 0 { expected_hub } else { expected_leaf };
        assert_eq!(
            usize::try_from(view.effective_target).expect("fits"),
            want,
            "node {i}'s provider computes the same effective target from the same defaults"
        );
        // Every member it trusts, and nobody else.
        let trusted_members: BTreeSet<TransportIdentity> = member_peers
            .iter()
            .filter(|p| **p != node.peer)
            .cloned()
            .collect();
        assert!(
            trusted_members.is_subset(&view.routed),
            "node {i} routes every other member: missing {:?}",
            trusted_members.difference(&view.routed).collect::<Vec<_>>()
        );
        assert!(
            view.max_routed <= ceiling,
            "node {i}'s table stayed within max_routing_peers ({ceiling}): {}",
            view.max_routed
        );
    }

    // THE NEGATIVE, beside its positive: the hub routed the outsider (it
    // trusts it), and no leaf ever did, although the hub named it.
    assert!(
        views[0].routed.contains(&outsider),
        "the hub, which trusts the outsider, routes it"
    );
    for (i, view) in views.iter().enumerate().skip(1) {
        assert!(
            !view.ever_routed.contains(&outsider),
            "leaf {i}, which does not trust the outsider, seated it"
        );
    }
    assert_eq!(
        outsider_view.ever_routed,
        BTreeSet::from([hub.clone()]),
        "the outsider routes only the hub, the one member that admits it"
    );

    for node in nodes {
        node.task.await.expect("a pump ends cleanly");
    }
}
