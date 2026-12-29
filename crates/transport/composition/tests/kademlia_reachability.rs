// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! Kademlia server-mode health reads the transport's reachability
//! evidence (`kademlia-integration.md` §14; plan §22, note 2026-12-11
//! (ii)), over real sockets through the composed runtime:
//!
//! - a server-mode subject whose routing view is satisfied becomes
//!   `Healthy` once its relay client holds a reservation -- the
//!   `active_relay_reservation` class, produced by the substrate and
//!   carried to the provider by the runtime's connectivity funnel -- and
//!   `Degraded` again when the relay goes and the reservation with it;
//! - the same loss with the driver's event-driven announce withheld, as
//!   if the substrate had dropped every event that runs it: the provider
//!   is degraded all the same, by the status the driver re-reads each
//!   round;
//! - the control, beside it: with no relay configured, the same
//!   server-mode subject stays `Degraded` while a client-mode subject in
//!   the same overlay is `Healthy`, which shows the overlay itself
//!   satisfies routing and query health.
//!
//! What is NOT proved here: the `autonat_verified_direct` class end to
//! end. An AutoNAT verdict needs a public literal (`AUTONAT.md` §6
//! refuses a loopback or private candidate), which no host-local case
//! can produce; the class's reading is the provider crate's unit tests,
//! and it travels through the same funnel as the reservation's edge.

#![allow(clippy::expect_used, clippy::panic)]

use std::time::Duration;

use interweave_discovery_api::ProviderHealth;
use interweave_profile_config::ProfileConfig;
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::e2e::relay::Relay;
use interweave_transport_api::{ConnectivitySummary, TransportIdentity, TransportRuntime};
use interweave_transport_composition::{ComposedRuntime, CompositionOptions};

const PATIENCE: Duration = Duration::from_secs(30);

/// How long a negative is watched for: several discovery rounds at the
/// default one-second interval.
const WINDOW: Duration = Duration::from_secs(4);

fn id() -> (ProfileIdentity, TransportIdentity) {
    let identity = ProfileIdentity::generate();
    let peer = identity.transport_identity().expect("peer id");
    (identity, peer)
}

/// A profile trusting `trusted`, bootstrapping from `statics`, running
/// Kademlia in `mode` seeded from the static entries, with `connectivity`
/// as its `transport.connectivity` block when given.
fn profile(
    trusted: &[&TransportIdentity],
    statics: &[String],
    mode: &str,
    connectivity: &str,
) -> ProfileConfig {
    let allowed: Vec<String> = trusted
        .iter()
        .map(|p| format!("\"{}\"", p.as_str()))
        .collect();
    let peers: Vec<String> = statics.iter().map(|s| format!("\"{s}\"")).collect();
    let doc = format!(
        "schema_version: 2
trust:
  policy: static-allowlist
  allowed_peers: [{}]
endpoints:
  entries:
    - key: 12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr.key
      alias: human
      enabled: true
      advertise: false
discovery:
  providers:
    - type: static-bootstrap
      enabled: true
      priority: 10
      config:
        peers: [{}]
    - type: kademlia
      enabled: true
      priority: 40
      config:
        network_id: interweave-test
        mode: {mode}
        seed_sources: [static-bootstrap]
{connectivity}",
        allowed.join(", "),
        peers.join(", ")
    );
    serde_norway::from_str(&doc).expect("the document parses")
}

/// A relay client reserving on `relay`, which is infrastructure only.
fn reserving_on(relay: &Relay) -> String {
    format!(
        "transport:
  connectivity:
    infrastructure: {{ allowed_peers: [\"{}\"] }}
    relay:
      client:
        enabled: true
        static_relays: [\"{}\"]
",
        relay.peer.as_str(),
        relay.address
    )
}

/// The Kademlia provider's health as the runtime's discovery manager
/// holds it, and the summary, read together.
async fn observe(runtime: &ComposedRuntime) -> (Option<ProviderHealth>, ConnectivitySummary) {
    let diagnostics = runtime.diagnostics().await.expect("answered");
    let health = diagnostics
        .discovery
        .providers
        .iter()
        .find(|p| p.name == "kademlia")
        .expect("the kademlia provider runs")
        .health;
    let summary = runtime.connectivity().await.expect("answered");
    (health, summary)
}

/// Poll until `want` holds of what [`observe`] reads, or fail naming the
/// last reading.
async fn until(
    runtime: &ComposedRuntime,
    what: &str,
    want: impl Fn(Option<ProviderHealth>, &ConnectivitySummary) -> bool,
) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let (health, summary) = observe(runtime).await;
        if want(health, &summary) {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "{what} not within {PATIENCE:?}: kademlia {health:?}, {summary:?}"
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// Watch for [`WINDOW`] and fail at the first reading where `forbidden`
/// holds.
async fn never(
    runtime: &ComposedRuntime,
    what: &str,
    forbidden: impl Fn(Option<ProviderHealth>, &ConnectivitySummary) -> bool,
) {
    let deadline = tokio::time::Instant::now() + WINDOW;
    while tokio::time::Instant::now() < deadline {
        let (health, summary) = observe(runtime).await;
        assert!(
            !forbidden(health, &summary),
            "{what}: kademlia {health:?}, {summary:?}"
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

fn listen(ip: std::net::Ipv4Addr) -> CompositionOptions {
    CompositionOptions {
        listen: vec![format!("/ip4/{ip}/tcp/0")],
        ..CompositionOptions::default()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_relay_reservation_makes_a_server_mode_kademlia_healthy_and_its_loss_degraded() {
    let ip = interweave_test_support::net::require_private_interface_v4();
    let (b_id, b) = id();
    let (a_id, a) = id();
    let relay = Relay::start_on(&[&a], ip).await;
    let target = ComposedRuntime::start(&b_id, &profile(&[&a], &[], "server", ""), listen(ip))
        .await
        .expect("b composes");
    let b_addr = format!("{}/p2p/{}", target.listening()[0], b.as_str());
    let subject = ComposedRuntime::start(
        &a_id,
        &profile(&[&b], &[b_addr], "server", &reserving_on(&relay)),
        listen(ip),
    )
    .await
    .expect("a composes");

    until(
        &subject,
        "a held reservation and a healthy server-mode provider",
        |health, summary| {
            summary.active_relay_reservations >= 1 && health == Some(ProviderHealth::Healthy)
        },
    )
    .await;
    assert!(
        !relay.seen_now().reservations.is_empty(),
        "the relay granted the reservation the subject reports"
    );

    // THE EVIDENCE LAPSES: the relay goes, its connection closes, the
    // reservation is withdrawn. Routing is untouched -- B is still
    // connected and routed -- so the only thing that changed is the
    // strong class.
    drop(relay);
    until(
        &subject,
        "the reservation lost and the server-mode provider degraded",
        |health, summary| {
            summary.active_relay_reservations == 0 && health == Some(ProviderHealth::Degraded)
        },
    )
    .await;
    let peers = subject.peers().await.expect("answered");
    assert!(
        peers.iter().any(|p| p.peer == b),
        "B is still connected, so the degradation is the evidence's: {peers:?}"
    );

    subject.shutdown().await.expect("clean shutdown");
    target.shutdown().await.expect("clean shutdown");
}

/// THE PER-ROUND BACKSTOP. The relay client's `RelayReservationChanged`
/// is queued under the libp2p runtime's base-capacity rule, so the
/// substrate can drop it when its outbox has no base room. Here no event
/// runs the driver's announce once the reservation is held, so the
/// provider can learn the loss only from the status the driver reads each
/// round. It holds that the round read moves health at all, not how many
/// rounds it takes: the health it reads is the manager's, which follows
/// the provider from a later drain, and the wait below is generous.
///
/// The hook withholds MORE than the substrate can drop: the relay
/// connection's `Disconnected` runs the announce too, and no host-local
/// case loses a reservation while its connection holds, so the edge
/// alone cannot be withheld here; the whole announce is.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_lost_reservation_edge_degrades_server_mode_kademlia_from_the_round_read() {
    let ip = interweave_test_support::net::require_private_interface_v4();
    let (b_id, b) = id();
    let (a_id, a) = id();
    let relay = Relay::start_on(&[&a], ip).await;
    let target = ComposedRuntime::start(&b_id, &profile(&[&a], &[], "server", ""), listen(ip))
        .await
        .expect("b composes");
    let b_addr = format!("{}/p2p/{}", target.listening()[0], b.as_str());
    let subject = ComposedRuntime::start(
        &a_id,
        &profile(&[&b], &[b_addr], "server", &reserving_on(&relay)),
        listen(ip),
    )
    .await
    .expect("a composes");

    until(
        &subject,
        "a held reservation and a healthy server-mode provider",
        |health, summary| {
            summary.active_relay_reservations >= 1 && health == Some(ProviderHealth::Healthy)
        },
    )
    .await;

    subject
        .withhold_connectivity_announcements(true)
        .await
        .expect("answered");
    drop(relay);
    until(
        &subject,
        "the reservation lost, no edge read, and the server-mode provider degraded",
        |health, summary| {
            summary.active_relay_reservations == 0 && health == Some(ProviderHealth::Degraded)
        },
    )
    .await;

    subject.shutdown().await.expect("clean shutdown");
    target.shutdown().await.expect("clean shutdown");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_evidence_a_server_mode_kademlia_stays_degraded_where_a_client_is_healthy() {
    let ip = interweave_test_support::net::require_private_interface_v4();
    let (b_id, b) = id();
    let (client_id, client) = id();
    let (server_id, server) = id();
    let target = ComposedRuntime::start(
        &b_id,
        &profile(&[&client, &server], &[], "server", ""),
        listen(ip),
    )
    .await
    .expect("b composes");
    let b_addr = format!("{}/p2p/{}", target.listening()[0], b.as_str());
    let as_client = ComposedRuntime::start(
        &client_id,
        &profile(&[&b], std::slice::from_ref(&b_addr), "client", ""),
        listen(ip),
    )
    .await
    .expect("the client composes");
    let as_server = ComposedRuntime::start(
        &server_id,
        &profile(&[&b], &[b_addr], "server", ""),
        listen(ip),
    )
    .await
    .expect("the server composes");

    // THE POSITIVE CONTROL: this overlay satisfies routing and query
    // health, as the client shows.
    until(&as_client, "a healthy client-mode provider", |health, _| {
        health == Some(ProviderHealth::Healthy)
    })
    .await;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while !as_server
        .peers()
        .await
        .expect("answered")
        .iter()
        .any(|p| p.peer == b)
    {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the server never connected to B"
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    // THE NEGATIVE: the server, with no strong class, is never healthy.
    never(
        &as_server,
        "a server-mode provider with no reservation and no verdict became healthy",
        |health, summary| {
            assert_eq!(summary.active_relay_reservations, 0, "no relay configured");
            health == Some(ProviderHealth::Healthy)
        },
    )
    .await;
    let (health, _) = observe(&as_server).await;
    assert_eq!(
        health,
        Some(ProviderHealth::Degraded),
        "server_reachability_unverified"
    );

    as_server.shutdown().await.expect("clean shutdown");
    as_client.shutdown().await.expect("clean shutdown");
    target.shutdown().await.expect("clean shutdown");
}
