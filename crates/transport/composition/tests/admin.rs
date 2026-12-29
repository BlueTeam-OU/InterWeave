// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! What the in-process admin port asks of the runtime's OWNER (plan §16
//! (2)): a shutdown request reaches `ComposedRuntime::shutdown_requested`
//! and stops nothing by itself, and `stop` returns the count of events
//! the runtime dropped, which nothing can read after it (#139 review N1).
//! The port's endpoint operations are the conformance suite's, run
//! against every binding.

#![allow(clippy::expect_used, clippy::panic)]

use std::time::Duration;

use interweave_local_client_api::{
    AdminBinding, AdminCapability, AdminPort, DataCapability, DataSessionBinding, DataSessionPort,
    LocalSessionEvent, SessionEvent, SessionRequest, TrustChange,
};
use interweave_profile_config::ProfileConfig;
use interweave_profile_identity::ProfileIdentity;
use interweave_transport_api::{
    DirectDestination, DisconnectReason, MessageId, Payload, TransportError, TransportEvent,
    TransportIdentity, TransportRuntime,
};
use interweave_transport_composition::{ComposedRuntime, CompositionOptions, Ended};

const PATIENCE: Duration = Duration::from_secs(20);

fn profile(trusted: &[&TransportIdentity], statics: &[String]) -> ProfileConfig {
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
",
        allowed.join(", "),
        peers.join(", ")
    );
    serde_norway::from_str(&doc).expect("the document parses")
}

fn id() -> (ProfileIdentity, TransportIdentity) {
    let identity = ProfileIdentity::generate();
    let peer = identity.transport_identity().expect("peer id");
    (identity, peer)
}

/// The request reaches the owner with the asking port's id and grace;
/// the runtime keeps running until the owner stops it; the first request
/// stands; a port without `admin.shutdown` is refused; and once the owner
/// has stopped the runtime, a request is `BackendUnavailable`.
#[tokio::test]
async fn an_admin_shutdown_is_a_request_the_owner_receives() {
    let (identity, _) = id();
    let runtime =
        ComposedRuntime::start(&identity, &profile(&[], &[]), CompositionOptions::default())
            .await
            .expect("composes");
    let binding = runtime.sessions();

    let powerless = binding
        .admin([AdminCapability::Endpoints].into())
        .await
        .expect("a port");
    assert_eq!(
        powerless.shutdown(Duration::from_secs(1)).await,
        Err(TransportError::CapabilityDenied)
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(200), runtime.shutdown_requested())
            .await
            .is_err(),
        "nothing asked yet"
    );

    let first = binding
        .admin([AdminCapability::Shutdown].into())
        .await
        .expect("a port");
    let second = binding
        .admin([AdminCapability::Shutdown].into())
        .await
        .expect("a port");
    first.shutdown(Duration::from_secs(5)).await.expect("asked");
    second
        .shutdown(Duration::from_secs(1))
        .await
        .expect("asked too");
    let asked = tokio::time::timeout(PATIENCE, runtime.shutdown_requested())
        .await
        .expect("the owner hears it")
        .expect("a request");
    assert_eq!(&asked.port, first.port().port_id(), "the first port's");
    assert_eq!(asked.grace, Duration::from_secs(5), "and its grace stands");
    assert!(
        runtime.health().await.is_ok(),
        "a request stops nothing: the runtime still answers"
    );

    runtime.stop().await.expect("the owner stops it");
    assert_eq!(
        first.shutdown(Duration::from_secs(1)).await,
        Err(TransportError::BackendUnavailable),
        "no owner is left to ask"
    );
}

/// A consumer that never reads, behind a one-slot queue, loses events as
/// a peer connects; `stop` returns at least what was counted before it --
/// the total, not a fresh zero.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stop_returns_the_events_the_runtime_dropped() {
    let ip = interweave_test_support::net::require_private_interface_v4();
    let listen = CompositionOptions {
        listen: vec![format!("/ip4/{ip}/tcp/0")],
        ..CompositionOptions::default()
    };
    let (b_id, b) = id();
    let (a_id, a) = id();
    let target = ComposedRuntime::start(&b_id, &profile(&[&a], &[]), listen.clone())
        .await
        .expect("b composes");
    let b_addr = format!("{}/p2p/{}", target.listening()[0], b.as_str());
    let unread = CompositionOptions {
        event_capacity: 1,
        ..listen
    };
    let subject = ComposedRuntime::start(&a_id, &profile(&[&b], &[b_addr]), unread)
        .await
        .expect("a composes");

    let deadline = tokio::time::Instant::now() + PATIENCE;
    while subject.events_dropped() == 0 {
        assert!(
            tokio::time::Instant::now() < deadline,
            "no event dropped within {PATIENCE:?}"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let before = subject.events_dropped();
    let total = subject.stop().await.expect("stops");
    assert!(
        total >= before,
        "stop returned {total}, below the {before} counted"
    );
    target.shutdown().await.expect("clean shutdown");
}

/// Dropping the runtime ends it, however many bindings and admin ports its
/// owner handed out are still held (#144 review F1): the driver stops, and
/// with it the substrate. The control is the same port answering while
/// the runtime lives.
#[tokio::test]
async fn dropping_the_runtime_ends_it_while_a_binding_is_held() {
    let (identity, _) = id();
    let runtime =
        ComposedRuntime::start(&identity, &profile(&[], &[]), CompositionOptions::default())
            .await
            .expect("composes");
    let binding = runtime.sessions();
    let admin = binding
        .admin([AdminCapability::Status].into())
        .await
        .expect("a port");
    admin
        .status()
        .await
        .expect("the control: a live runtime answers");

    drop(runtime);
    let claim = || {
        SessionRequest::new(
            "conformance",
            Some(interweave_test_support::endpoint_keys::endpoint_id("human")),
            [DataCapability::Commands],
        )
        .expect("in bounds")
    };
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let status = admin.status().await;
        let opened = binding.open(claim()).await;
        if matches!(status, Err(TransportError::BackendUnavailable))
            && matches!(opened, Err(TransportError::BackendUnavailable))
        {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "a dropped runtime still answers: status {:?}, open {:?}",
            status.map(|_| ()),
            opened.map(|_| ())
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// `stop_within`'s grace is the one the substrate settles for: with a
/// direct exchange in flight to a peer that never answers, a 200 ms grace
/// stops well inside the default's five seconds. Nothing in flight would
/// stop fast under any grace, so the exchange is dispatched first, over a
/// connection that exists.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stop_within_settles_for_the_grace_it_is_given() {
    let ip = interweave_test_support::net::require_private_interface_v4();
    let silent = interweave_test_support::silent::silent_direct_peer(ip).await;
    let silent_peer = TransportIdentity::parse(&silent.peer).expect("a peer id");
    let (identity, _) = id();
    let mut runtime = ComposedRuntime::start(
        &identity,
        &profile(&[&silent_peer], std::slice::from_ref(&silent.address)),
        CompositionOptions {
            listen: vec![format!("/ip4/{ip}/tcp/0")],
            ..CompositionOptions::default()
        },
    )
    .await
    .expect("composes");
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        match tokio::time::timeout(remaining, runtime.next_event()).await {
            Ok(Some(TransportEvent::PeerConnected { peer, .. })) if peer == silent_peer => break,
            Ok(Some(_)) => {}
            Ok(None) => panic!("the runtime stopped"),
            Err(elapsed) => panic!("no connection within {PATIENCE:?} ({elapsed})"),
        }
    }
    let session = runtime
        .sessions()
        .open(
            SessionRequest::new(
                "human-client",
                Some(interweave_test_support::endpoint_keys::endpoint_id("human")),
                [DataCapability::Commands],
            )
            .expect("in bounds"),
        )
        .await
        .expect("leases");
    let dispatched = tokio::time::timeout(
        Duration::from_millis(500),
        session.send_direct(
            DirectDestination {
                peer: silent_peer,
                endpoint: Some(interweave_test_support::endpoint_keys::endpoint_id("human")),
            },
            MessageId::from_bytes([9; 16]),
            Payload::at_ceiling(None, b"held".to_vec()).expect("within the ceiling"),
        ),
    )
    .await;
    assert!(
        dispatched.is_err(),
        "unanswered, so in flight: {dispatched:?}"
    );

    let started = tokio::time::Instant::now();
    runtime
        .stop_within(Duration::from_millis(200))
        .await
        .expect("stops");
    let waited = started.elapsed();
    assert!(
        waited < Duration::from_secs(2),
        "the caller's grace, not the default's: took {waited:?}"
    );
}

/// The admin port's status carries the substrate's pre-authentication
/// counts: none before anyone connects, then a handshake held open by a
/// silent TCP connection is pending with its source tracked.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_admin_status_carries_the_pre_authentication_counts() {
    let (identity, _) = id();
    let runtime = ComposedRuntime::start(
        &identity,
        &profile(&[], &[]),
        CompositionOptions {
            listen: vec!["/ip4/127.0.0.1/tcp/0".to_owned()],
            ..CompositionOptions::default()
        },
    )
    .await
    .expect("composes");
    let port: u16 = runtime.listening()[0]
        .rsplit('/')
        .next()
        .and_then(|p| p.parse().ok())
        .expect("a tcp port");
    let admin = runtime
        .sessions()
        .admin([AdminCapability::Status].into())
        .await
        .expect("a port");
    let counts = || async {
        admin
            .status()
            .await
            .expect("answered")
            .pre_auth
            .expect("the in-process binding has the funnel")
    };
    let before = counts().await;
    assert_eq!(
        (before.pending, before.tracked_sources),
        (0, 0),
        "{before:?}"
    );

    let held = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("connects");
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut seen = before;
    while seen.pending == 0 {
        assert!(
            tokio::time::Instant::now() < deadline,
            "never pending: {seen:?}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
        seen = counts().await;
    }
    assert_eq!((seen.pending, seen.tracked_sources), (1, 1), "{seen:?}");

    // The two apart: the handshake ends, its source stays accounted for
    // its attempt window -- so a swap of the fields is seen here.
    drop(held);
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while seen.pending != 0 {
        assert!(
            tokio::time::Instant::now() < deadline,
            "never released: {seen:?}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
        seen = counts().await;
    }
    assert_eq!((seen.pending, seen.tracked_sources), (0, 1), "{seen:?}");
    drop(admin);
    runtime.stop().await.expect("stops");
}

/// The admin port's status carries the relay server's hop gate
/// (`admin.status`'s `relay_server`, ADR-0035): absent with the role
/// off, and with it on and an address declared, hop offered from that
/// address alone, reported as declared and not withheld.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_admin_status_carries_the_relay_servers_declared_address() {
    let relay_status = |server: &'static str| async move {
        let (identity, _) = id();
        let mut doc = profile(&[], &[]);
        let block: ProfileConfig = serde_norway::from_str(&format!(
            "schema_version: 2
trust: {{policy: static-allowlist, allowed_peers: []}}
endpoints: {{entries: []}}
transport:
  listen: {{addresses: [/ip4/127.0.0.1/tcp/4001]}}
  connectivity: {{relay: {{server: {server}}}}}
"
        ))
        .expect("the block parses");
        doc.transport = block.transport;
        let runtime = ComposedRuntime::start(
            &identity,
            &doc,
            CompositionOptions {
                listen: vec!["/ip4/127.0.0.1/tcp/0".to_owned()],
                ..CompositionOptions::default()
            },
        )
        .await
        .expect("composes");
        let admin = runtime
            .sessions()
            .admin([AdminCapability::Status].into())
            .await
            .expect("a port");
        let status = admin.status().await.expect("answered").relay_server;
        drop(admin);
        runtime.stop().await.expect("stops");
        status
    };
    assert_eq!(relay_status("{enabled: false}").await, None, "the role off");
    let on = relay_status("{enabled: true, declared_addresses: [/ip4/8.8.8.8/tcp/4001]}")
        .await
        .expect("the role on");
    assert_eq!(
        on,
        interweave_local_client_api::RelayServerView {
            hop_offered: true,
            served: vec![interweave_local_client_api::ServedAddress {
                address: "/ip4/8.8.8.8/tcp/4001".to_owned(),
                source: interweave_local_client_api::ServedSource::Declared,
                withheld: false,
            }],
        }
    );
}

/// The admin port's status carries the Kademlia driver's block
/// (`admin.status`'s `kademlia`, IPC 3.1): with Kademlia on, the block
/// the runtime's own status read holds, its mode the profile's and its
/// protocol hash the frozen vector of the profile's `network_id`
/// (`fixtures/kademlia/kad-network-namespace-v1.json`), served by the IPC
/// result at 3.1 and not at 3.0; with Kademlia off, none at either.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_admin_status_carries_the_kademlia_block_at_three_one() {
    use interweave_ipc_protocol::{AdminStatusResult, IpcVersion, ServerCounters};
    use interweave_kademlia_control_api::KademliaMode;

    let at = |minor| IpcVersion { major: 3, minor };
    // The admin port's status, the runtime's own status read after it,
    // and the IPC result's `kademlia` member at 3.1 and at 3.0.
    let read = |kademlia: Option<&'static str>| async move {
        let (identity, _) = id();
        let mut doc = profile(&[], &[]);
        if let Some(mode) = kademlia {
            let block: ProfileConfig = serde_norway::from_str(&format!(
                "schema_version: 2
trust: {{policy: static-allowlist, allowed_peers: []}}
endpoints: {{entries: []}}
discovery:
  providers:
    - type: static-bootstrap
      enabled: true
      priority: 10
      config: {{peers: []}}
    - type: kademlia
      enabled: true
      priority: 40
      config:
        network_id: example-private-network
        mode: {mode}
        seed_sources: [static-bootstrap]
"
            ))
            .expect("the block parses");
            doc.discovery = block.discovery;
        }
        let runtime = ComposedRuntime::start(
            &identity,
            &doc,
            CompositionOptions {
                listen: vec!["/ip4/127.0.0.1/tcp/0".to_owned()],
                ..CompositionOptions::default()
            },
        )
        .await
        .expect("composes");
        let admin = runtime
            .sessions()
            .admin([AdminCapability::Status].into())
            .await
            .expect("a port");
        let status = admin.status().await.expect("answered");
        let runtimes = runtime
            .diagnostics()
            .await
            .expect("answered")
            .substrate
            .kademlia;
        drop(admin);
        runtime.stop().await.expect("stops");
        let served = |minor| {
            serde_json::to_value(AdminStatusResult::new(
                status.clone(),
                ServerCounters::default(),
                at(minor),
            ))
            .expect("ser")
            .get("kademlia")
            .cloned()
        };
        let (three_one, three_zero) = (served(1), served(0));
        (status.kademlia, runtimes, three_one, three_zero)
    };

    let (block, runtimes, three_one, three_zero) = read(Some("server")).await;
    let block = block.expect("Kademlia on: the admin port carries the block");
    let runtimes = runtimes.expect("Kademlia on: the runtime's read has it");
    assert_eq!(block.mode, KademliaMode::Server, "the profile's mode");
    assert_eq!(
        block.protocol_hash.as_str(),
        "ssbtblqj7mexczivog5qfbfjvi",
        "the frozen hash of example-private-network"
    );
    // The fields a peerless node holds still between the two reads: the
    // admin port's block is the runtime's, not one composed beside it.
    assert_eq!(
        (
            block.mode,
            &block.protocol_hash,
            block.routing_peer_count,
            block.nonempty_bucket_count,
        ),
        (
            runtimes.mode,
            &runtimes.protocol_hash,
            runtimes.routing_peer_count,
            runtimes.nonempty_bucket_count,
        ),
    );
    let three_one = three_one.expect("served at 3.1");
    assert_eq!(three_one["mode"], "server", "{three_one}");
    assert_eq!(three_one["protocol_hash"], "ssbtblqj7mexczivog5qfbfjvi");
    assert_eq!(
        three_one["routing_peer_count"],
        u64::from(block.routing_peer_count)
    );
    assert_eq!(three_zero, None, "not served at 3.0");

    let (block, runtimes, three_one, three_zero) = read(None).await;
    assert_eq!((block, runtimes), (None, None), "Kademlia off");
    assert_eq!((three_one, three_zero), (None, None), "served at neither");
}

/// The admin port's status carries the substrate's ingress limiters:
/// nothing tracked before a peer sends, then the direct sender on the
/// direct lane and not on the broadcast one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_admin_status_carries_the_ingress_limiters_tracked_peers() {
    let ip = interweave_test_support::net::require_private_interface_v4();
    let listen = CompositionOptions {
        listen: vec![format!("/ip4/{ip}/tcp/0")],
        ..CompositionOptions::default()
    };
    let (b_id, b) = id();
    let (a_id, a) = id();
    let target = ComposedRuntime::start(&b_id, &profile(&[&a], &[]), listen.clone())
        .await
        .expect("b composes");
    let b_addr = format!("{}/p2p/{}", target.listening()[0], b.as_str());
    let mut subject = ComposedRuntime::start(&a_id, &profile(&[&b], &[b_addr]), listen)
        .await
        .expect("a composes");
    let admin = target
        .sessions()
        .admin([AdminCapability::Status].into())
        .await
        .expect("a port");
    let tracked = || async {
        let seen = admin
            .status()
            .await
            .expect("answered")
            .ingress
            .expect("the in-process binding has the limiters");
        (seen.direct_tracked_peers, seen.broadcast_tracked_peers)
    };
    assert_eq!(tracked().await, (0, 0), "nobody has sent");

    let human = || {
        SessionRequest::new(
            "human-client",
            Some(interweave_test_support::endpoint_keys::endpoint_id("human")),
            [DataCapability::Commands],
        )
        .expect("in bounds")
    };
    let receiving = target.sessions().open(human()).await.expect("b leases");
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        match tokio::time::timeout(remaining, subject.next_event()).await {
            Ok(Some(TransportEvent::PeerConnected { peer, .. })) if peer == b => break,
            Ok(Some(_)) => {}
            Ok(None) => panic!("the runtime stopped"),
            Err(elapsed) => panic!("no connection within {PATIENCE:?} ({elapsed})"),
        }
    }
    let sending = subject.sessions().open(human()).await.expect("a leases");
    sending
        .send_direct(
            DirectDestination {
                peer: b.clone(),
                endpoint: Some(interweave_test_support::endpoint_keys::endpoint_id("human")),
            },
            MessageId::from_bytes([7; 16]),
            Payload::at_ceiling(None, b"counted".to_vec()).expect("within the ceiling"),
        )
        .await
        .expect("accepted");
    assert_eq!(tracked().await, (1, 0), "the sender, on the direct lane");

    drop((admin, sending, receiving));
    subject.stop().await.expect("a stops");
    target.stop().await.expect("b stops");
}

/// The runtime's next event, within `PATIENCE`.
async fn next_within(runtime: &mut ComposedRuntime) -> TransportEvent {
    match tokio::time::timeout(PATIENCE, runtime.next_event()).await {
        Ok(Some(event)) => event,
        Ok(None) => panic!("the runtime stopped"),
        Err(elapsed) => panic!("nothing within {PATIENCE:?} ({elapsed})"),
    }
}

/// The runtime's peer notice reaches the sessions (`LOCAL-IPC.md`:
/// `peer.disconnected` to every connection holding `events`): B stops,
/// and A's session reads B's disconnect, class `closed`, as the runtime's
/// own stream reports it; a session opened after it is owed nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_peers_disconnect_reaches_each_session_holding_events() {
    let ip = interweave_test_support::net::require_private_interface_v4();
    let listen = CompositionOptions {
        listen: vec![format!("/ip4/{ip}/tcp/0")],
        ..CompositionOptions::default()
    };
    let (b_id, b) = id();
    let (a_id, a) = id();
    let target = ComposedRuntime::start(&b_id, &profile(&[&a], &[]), listen.clone())
        .await
        .expect("b composes");
    let b_addr = format!("{}/p2p/{}", target.listening()[0], b.as_str());
    let mut subject = ComposedRuntime::start(&a_id, &profile(&[&b], &[b_addr]), listen)
        .await
        .expect("a composes");
    let watching =
        || SessionRequest::new("human-client", None, [DataCapability::Events]).expect("in bounds");
    let early = subject.sessions().open(watching()).await.expect("opens");
    while !matches!(next_within(&mut subject).await, TransportEvent::PeerConnected { peer, .. } if peer == b)
    {
    }

    target.stop().await.expect("b stops");
    let reason = loop {
        if let TransportEvent::PeerDisconnected {
            peer, reason_class, ..
        } = next_within(&mut subject).await
            && peer == b
        {
            break reason_class;
        }
    };
    assert_eq!(reason, DisconnectReason::Closed, "the runtime's own stream");

    // The runtime's state rides the same lane and is not what this test
    // is about: set aside.
    let disconnects = |events: Vec<SessionEvent>| -> Vec<SessionEvent> {
        events
            .into_iter()
            .filter(|e| {
                !matches!(
                    e,
                    SessionEvent::Local(LocalSessionEvent::ServerState { .. })
                )
            })
            .collect()
    };
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let owed = loop {
        let got = disconnects(early.events(16).await.expect("reads"));
        if !got.is_empty() {
            break got;
        }
        assert!(tokio::time::Instant::now() < deadline, "no notice");
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    assert_eq!(
        owed,
        [SessionEvent::Local(LocalSessionEvent::PeerDisconnected {
            peer: b,
            reason_class: "closed".into(),
        })]
    );
    let late = subject.sessions().open(watching()).await.expect("opens");
    assert!(
        disconnects(late.events(16).await.expect("reads")).is_empty(),
        "a session is owed what happened while it was open, nothing before"
    );
    drop((early, late));
    subject.stop().await.expect("a stops");
}

/// `admin.trust` (ADR-0032, LOCAL-IPC.md `admin.trust.set`). A starts
/// NOT trusting B, with B's address configured: allowing B is what
/// connects them, through discovery's static entry -- so discovery's
/// policy moved with the change, not only the substrate's. Revoking B
/// closes it, and the runtime's stream and a session holding `events`
/// both report the disconnect as `policy`, where B stopping on its own is
/// `closed` (above). The list follows each change; the local peer is
/// refused and a no-op set succeeds; a port without `admin.trust` is
/// refused both methods.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_trust_change_connects_and_revokes_and_is_reported_as_policy() {
    let ip = interweave_test_support::net::require_private_interface_v4();
    let listen = CompositionOptions {
        listen: vec![format!("/ip4/{ip}/tcp/0")],
        ..CompositionOptions::default()
    };
    let (b_id, b) = id();
    let (a_id, a) = id();
    let target = ComposedRuntime::start(&b_id, &profile(&[&a], &[]), listen.clone())
        .await
        .expect("b composes");
    let b_addr = format!("{}/p2p/{}", target.listening()[0], b.as_str());
    let mut subject = ComposedRuntime::start(&a_id, &profile(&[], &[b_addr]), listen)
        .await
        .expect("a composes");
    let session = subject
        .sessions()
        .open(
            SessionRequest::new("human-client", None, [DataCapability::Events]).expect("in bounds"),
        )
        .await
        .expect("opens");
    let connected = |event: &TransportEvent| matches!(event, TransportEvent::PeerConnected { peer, .. } if *peer == b);

    let powerless = subject
        .sessions()
        .admin([AdminCapability::Endpoints].into())
        .await
        .expect("a port");
    assert_eq!(
        powerless.trust().await,
        Err(TransportError::CapabilityDenied)
    );
    assert_eq!(
        powerless.set_trust(b.clone(), true).await,
        Err(TransportError::CapabilityDenied)
    );

    let admin = subject
        .sessions()
        .admin([AdminCapability::Trust].into())
        .await
        .expect("a port");
    let view = admin.trust().await.expect("the policy");
    assert_eq!(view.local_peer.as_ref(), Some(&a));
    assert!(view.allowed.is_empty(), "the profile trusts nobody");
    assert_eq!(
        admin.set_trust(a.clone(), true).await,
        Err(TransportError::InvalidArgument),
        "the local peer is not a remote to trust"
    );
    assert_eq!(
        admin.set_trust(b.clone(), false).await,
        Ok(TrustChange::Set),
        "an unlisted peer is a no-op"
    );

    assert_eq!(
        admin.set_trust(b.clone(), true).await,
        Ok(TrustChange::Set),
        "allowed"
    );
    assert_eq!(
        admin
            .trust()
            .await
            .expect("the policy")
            .peers()
            .cloned()
            .collect::<Vec<_>>(),
        std::slice::from_ref(&b)
    );
    assert_eq!(
        admin.set_trust(b.clone(), true).await,
        Ok(TrustChange::Set),
        "a listed peer is a no-op"
    );
    while !connected(&next_within(&mut subject).await) {}

    assert_eq!(
        admin.set_trust(b.clone(), false).await,
        Ok(TrustChange::Set),
        "revoked"
    );
    let reason = loop {
        if let TransportEvent::PeerDisconnected {
            peer, reason_class, ..
        } = next_within(&mut subject).await
            && peer == b
        {
            break reason_class;
        }
    };
    assert_eq!(reason, DisconnectReason::Policy, "the revocation closed it");
    assert!(admin.trust().await.expect("the policy").allowed.is_empty());
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let told = loop {
        let got: Vec<SessionEvent> = session
            .events(16)
            .await
            .expect("reads")
            .into_iter()
            .filter(|e| {
                matches!(
                    e,
                    SessionEvent::Local(LocalSessionEvent::PeerDisconnected { .. })
                )
            })
            .collect();
        if !got.is_empty() {
            break got;
        }
        assert!(tokio::time::Instant::now() < deadline, "no notice");
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    assert_eq!(
        told,
        [SessionEvent::Local(LocalSessionEvent::PeerDisconnected {
            peer: b.clone(),
            reason_class: "policy".into(),
        })]
    );

    drop((session, powerless, admin));
    subject.stop().await.expect("a stops");
    target.stop().await.expect("b stops");
}

/// A profile whose allowlist names its own identity -- one shared list
/// copied into every node -- is not read back as allowing itself: the
/// local peer is `local_peer`, never an allowed row, beside the other
/// peer it lists (the control).
#[tokio::test]
async fn a_profile_listing_itself_is_not_read_back_as_allowing_itself() {
    let (identity, me) = id();
    let (_, other) = id();
    let runtime = ComposedRuntime::start(
        &identity,
        &profile(&[&me, &other], &[]),
        CompositionOptions::default(),
    )
    .await
    .expect("composes");
    let admin = runtime
        .sessions()
        .admin([AdminCapability::Trust].into())
        .await
        .expect("a port");
    let view = admin.trust().await.expect("the policy");
    assert_eq!(view.local_peer, Some(me));
    assert_eq!(view.peers().cloned().collect::<Vec<_>>(), [other]);
    drop(admin);
    runtime.stop().await.expect("stops");
}

/// The peer-notice registry holds one entry per open session that reads
/// events, and a session's entry goes when it ends -- dropped or closed
/// (#162 review F3: a registry that kept them would grow one queue per
/// session ever opened). A session not holding `events` is never in it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_sessions_notice_entry_goes_when_it_ends() {
    let (identity, _) = id();
    let runtime =
        ComposedRuntime::start(&identity, &profile(&[], &[]), CompositionOptions::default())
            .await
            .expect("composes");
    let held = || async {
        runtime
            .diagnostics()
            .await
            .expect("answered")
            .peer_notices
            .sessions
    };
    let request =
        |capability| SessionRequest::new("human-client", None, [capability]).expect("in bounds");
    assert_eq!(held().await, 0);
    let dropped = runtime
        .sessions()
        .open(request(DataCapability::Events))
        .await
        .expect("opens");
    let closed = runtime
        .sessions()
        .open(request(DataCapability::Events))
        .await
        .expect("opens");
    let deaf = runtime
        .sessions()
        .open(request(DataCapability::Commands))
        .await
        .expect("opens");
    assert_eq!(held().await, 2, "the two reading events, not the third");
    drop(dropped);
    assert_eq!(held().await, 1, "a dropped session's entry goes");
    closed.close().await.expect("closes");
    assert_eq!(held().await, 0, "and a closed one's");
    drop(deaf);
    runtime.stop().await.expect("stops");
}

/// `admin.peers.list`'s rows through the in-process port
/// (`CONNECTIVITY.md` §19): under `admin.status` alone (a port without it
/// is the control), one row per allowlisted peer; a connected peer reads
/// connected, the same peer gone reads its backoff and how its redial
/// ended, and an allowlisted peer never dialled has no outcome.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_peer_rows_reach_the_admin_port_under_admin_status() {
    use interweave_local_client_api::PeerOutcome;
    let ip = interweave_test_support::net::require_private_interface_v4();
    let listen = CompositionOptions {
        listen: vec![format!("/ip4/{ip}/tcp/0")],
        ..CompositionOptions::default()
    };
    let (b_id, b) = id();
    let (a_id, a) = id();
    let (_never_id, never) = id();
    let target = ComposedRuntime::start(&b_id, &profile(&[&a], &[]), listen.clone())
        .await
        .expect("b composes");
    let b_addr = format!("{}/p2p/{}", target.listening()[0], b.as_str());
    let mut subject = ComposedRuntime::start(&a_id, &profile(&[&b, &never], &[b_addr]), listen)
        .await
        .expect("a composes");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    while !matches!(
        next_within(&mut subject).await,
        TransportEvent::PeerConnected { ref peer, .. } if *peer == b
    ) {
        assert!(tokio::time::Instant::now() < deadline, "b never connected");
    }

    let powerless = subject
        .sessions()
        .admin([AdminCapability::Endpoints].into())
        .await
        .expect("a port");
    assert_eq!(
        powerless.peers().await,
        Err(TransportError::CapabilityDenied)
    );
    let port = subject
        .sessions()
        .admin([AdminCapability::Status].into())
        .await
        .expect("a port");
    let rows = port.peers().await.expect("answered");
    assert_eq!(rows.len(), 2, "one row per allowlisted peer: {rows:?}");
    let row = |rows: &[interweave_local_client_api::PeerGateView], p: &TransportIdentity| {
        rows.iter().find(|r| &r.peer == p).cloned().expect("a row")
    };
    let held = row(&rows, &b);
    assert!(held.connected, "{held:?}");
    assert_eq!(held.last_outcome, Some(PeerOutcome::Connected));
    let unseen = row(&rows, &never);
    assert_eq!(
        (
            unseen.connected,
            unseen.backoff_until,
            unseen.quarantined_until,
            unseen.last_outcome
        ),
        (false, None, None, None)
    );

    target.shutdown().await.expect("clean shutdown");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    let gone = loop {
        let now = row(&port.peers().await.expect("answered"), &b);
        // The outcome the assertion below names, not merely another one
        // than `Connected`: a wait looser than its assertion breaks on a
        // row the assertion then refuses (the composition test's twin).
        if !now.connected
            && now.backoff_until.is_some()
            && matches!(
                now.last_outcome,
                Some(PeerOutcome::DialFailed | PeerOutcome::Denied)
            )
        {
            break now;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "never held: {now:?}"
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    };
    assert!(
        matches!(
            gone.last_outcome,
            Some(PeerOutcome::DialFailed | PeerOutcome::Denied)
        ),
        "{gone:?}"
    );
    subject.shutdown().await.expect("clean shutdown");
}

/// THE OWNER HEARS EITHER WAY (`ComposedRuntime::wait_end`): a runtime
/// whose driver ends on its own -- the substrate gone -- resolves the
/// owner's wait as `RuntimeEnded`, where `shutdown_requested` alone
/// would have waited forever, and an admin port's request resolves it as
/// that request (the control). Neither is reported before it happens.
#[tokio::test]
async fn the_owner_hears_a_runtime_that_ended_on_its_own() {
    let (identity, _) = id();
    let ended =
        ComposedRuntime::start(&identity, &profile(&[], &[]), CompositionOptions::default())
            .await
            .expect("composes");
    assert!(
        tokio::time::timeout(Duration::from_millis(200), ended.wait_end())
            .await
            .is_err(),
        "nothing has happened yet"
    );
    ended.end_driver().await.expect("the driver ends");
    assert_eq!(
        tokio::time::timeout(PATIENCE, ended.wait_end())
            .await
            .expect("the owner hears it"),
        Ended::RuntimeEnded
    );
    let _ = ended.stop().await;

    // THE CONTROL: a request, not an end.
    let (identity, _) = id();
    let asked =
        ComposedRuntime::start(&identity, &profile(&[], &[]), CompositionOptions::default())
            .await
            .expect("composes");
    let port = asked
        .sessions()
        .admin([AdminCapability::Shutdown].into())
        .await
        .expect("a port");
    port.shutdown(Duration::from_secs(1)).await.expect("asked");
    assert!(
        matches!(
            tokio::time::timeout(PATIENCE, asked.wait_end())
                .await
                .expect("the owner hears it"),
            Ended::ShutdownRequested(request) if request.grace == Duration::from_secs(1)
        ),
        "a request is a request"
    );
    asked.stop().await.expect("stops");
}

/// When a request AND the runtime's end both hold, the owner hears the
/// request -- the grace it asked for -- not the end. Both are made to
/// hold before any wait, and the wait is asked many times: without the
/// select's bias the pick between two ready arms is random, so one ask
/// alone could pass by luck.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_request_wins_over_the_runtime_ending() {
    let (identity, _) = id();
    let both = ComposedRuntime::start(&identity, &profile(&[], &[]), CompositionOptions::default())
        .await
        .expect("composes");
    let port = both
        .sessions()
        .admin([AdminCapability::Shutdown].into())
        .await
        .expect("a port");
    both.end_driver().await.expect("the driver ends");
    // The end has landed: alone, it is what the owner hears.
    assert_eq!(
        tokio::time::timeout(PATIENCE, both.wait_end())
            .await
            .expect("the owner hears it"),
        Ended::RuntimeEnded
    );
    // A request still lands after the end: it is the owner's to read.
    port.shutdown(Duration::from_secs(2)).await.expect("asked");
    for _ in 0..32 {
        assert!(
            matches!(
                tokio::time::timeout(PATIENCE, both.wait_end())
                    .await
                    .expect("the owner hears it"),
                Ended::ShutdownRequested(request) if request.grace == Duration::from_secs(2)
            ),
            "the request wins when both hold"
        );
    }
    let _ = both.stop().await;
}

/// An identity's own set admits a peer the operator's list does not
/// (ADR-0067 decision 6), over real sockets: the endpoint dimension of
/// the trust methods writes it, the peer connects on it alone, and the
/// endpoint lists it as its own; a revoke for the endpoint while the
/// operator's list holds the peer closes nothing, and the revoke that
/// removes it from the last set that held it closes it as `policy`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_identitys_set_admits_a_peer_and_only_its_last_revoke_closes_it() {
    use interweave_local_client_api::{EndpointSetKind, TrustDirection, TrustSeed};
    let ip = interweave_test_support::net::require_private_interface_v4();
    let listen = CompositionOptions {
        listen: vec![format!("/ip4/{ip}/tcp/0")],
        ..CompositionOptions::default()
    };
    let (b_id, b) = id();
    let (a_id, a) = id();
    let target = ComposedRuntime::start(&b_id, &profile(&[&a], &[]), listen.clone())
        .await
        .expect("b composes");
    let b_addr = format!("{}/p2p/{}", target.listening()[0], b.as_str());
    let mut subject = ComposedRuntime::start(&a_id, &profile(&[], &[b_addr]), listen)
        .await
        .expect("a composes");
    let human = interweave_transport_api::EndpointId::parse_derived(
        "12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr",
    )
    .expect("the profile's endpoint");
    let admin = subject
        .sessions()
        .admin([AdminCapability::Trust].into())
        .await
        .expect("a port");
    let own_peers = |view: interweave_local_client_api::EndpointTrustView| {
        (
            view.set,
            view.allowed
                .into_iter()
                .map(|row| row.peer)
                .collect::<Vec<_>>(),
        )
    };

    // Before: the endpoint inherits the operator's empty list, and an id
    // no entry holds is unknown.
    assert_eq!(
        own_peers(
            admin
                .endpoint_trust(human.clone(), TrustDirection::Inbound)
                .await
                .expect("the endpoint's set")
        ),
        (EndpointSetKind::Inherited, vec![])
    );
    assert_eq!(
        admin
            .endpoint_trust(
                interweave_test_support::endpoint_keys::endpoint_id("claude"),
                TrustDirection::Inbound
            )
            .await,
        Err(TransportError::EndpointUnknown)
    );

    // The identity trusts B: both directions, its own set; the operator's
    // list still trusts nobody, and B connects.
    assert_eq!(
        admin
            .set_endpoint_trust(human.clone(), b.clone(), true)
            .await,
        Ok(TrustChange::Set)
    );
    for direction in TrustDirection::ALL {
        assert_eq!(
            own_peers(
                admin
                    .endpoint_trust(human.clone(), direction)
                    .await
                    .expect("the endpoint's set")
            ),
            (EndpointSetKind::Own, vec![b.clone()]),
            "{direction:?}"
        );
    }
    assert!(
        admin
            .trust()
            .await
            .expect("the operator's list")
            .allowed
            .is_empty()
    );
    let connected = |event: &TransportEvent| matches!(event, TransportEvent::PeerConnected { peer, .. } if *peer == b);
    while !connected(&next_within(&mut subject).await) {}
    assert_eq!(
        admin.seed_endpoint_trust(human.clone()).await,
        Ok(TrustSeed::Present),
        "the endpoint holds its own set"
    );

    // The operator trusts B too; the identity's revoke leaves B in the
    // operator's list, so nothing closes.
    assert_eq!(admin.set_trust(b.clone(), true).await, Ok(TrustChange::Set));
    assert_eq!(
        admin
            .set_endpoint_trust(human.clone(), b.clone(), false)
            .await,
        Ok(TrustChange::Set)
    );
    assert_eq!(
        own_peers(
            admin
                .endpoint_trust(human.clone(), TrustDirection::Inbound)
                .await
                .expect("the endpoint's set")
        ),
        (EndpointSetKind::Own, vec![]),
        "own and empty, not inherited"
    );
    let quiet = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            if let Some(TransportEvent::PeerDisconnected { peer, .. }) = subject.next_event().await
                && peer == b
            {
                return;
            }
        }
    })
    .await;
    assert!(quiet.is_err(), "the operator's list still holds B");

    // The operator's revoke removes B from the last set: closed, policy.
    assert_eq!(
        admin.set_trust(b.clone(), false).await,
        Ok(TrustChange::Set)
    );
    let reason = loop {
        if let TransportEvent::PeerDisconnected {
            peer, reason_class, ..
        } = next_within(&mut subject).await
            && peer == b
        {
            break reason_class;
        }
    };
    assert_eq!(reason, DisconnectReason::Policy);
    drop(target);
}

/// A peer only an identity's own set trusts has a row in
/// `admin.peers.list` beside the operator's (`CONNECTIVITY.md` section
/// 19: one row per peer the gate has state for, and the gate dials the
/// admission set, ADR-0067 decision 6). The controls: the operator-listed
/// peer has its row, and a peer in no set has none.
#[tokio::test]
async fn a_peer_only_an_identitys_set_trusts_has_a_peers_list_row() {
    let (identity, _) = id();
    let (_, operators) = id();
    let (_, identitys) = id();
    let (_, stranger) = id();
    let runtime = ComposedRuntime::start(
        &identity,
        &profile(&[&operators], &[]),
        CompositionOptions::default(),
    )
    .await
    .expect("composes");
    let human = interweave_transport_api::EndpointId::parse_derived(
        "12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr",
    )
    .expect("the profile's endpoint");
    let trust = runtime
        .sessions()
        .admin([AdminCapability::Trust].into())
        .await
        .expect("a port");
    let status = runtime
        .sessions()
        .admin([AdminCapability::Status].into())
        .await
        .expect("a port");
    let listed = async || {
        let mut peers: Vec<_> = status
            .peers()
            .await
            .expect("answered")
            .into_iter()
            .map(|row| row.peer)
            .collect();
        peers.sort();
        peers
    };
    assert_eq!(listed().await, vec![operators.clone()], "the control");
    assert_eq!(
        trust
            .set_endpoint_trust(human, identitys.clone(), true)
            .await,
        Ok(TrustChange::Set)
    );
    let mut expected = vec![operators, identitys];
    expected.sort();
    let rows = listed().await;
    assert_eq!(rows, expected, "one row per admitted peer");
    assert!(!rows.contains(&stranger), "a peer in no set has none");
    runtime.shutdown().await.expect("clean shutdown");
}

/// Everything the connectivity target has logged in this binary. ONE
/// global subscriber, installed once, as `trust_overlay.rs` does: scoped
/// ones on two test threads race on tracing's callsite interest cache.
fn connectivity_log() -> String {
    use std::sync::{Arc, Mutex, OnceLock};
    use tracing_subscriber::layer::SubscriberExt as _;

    struct Sink(Arc<Mutex<Vec<u8>>>);
    impl std::io::Write for Sink {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0.lock().expect("lock").extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    static LOG: OnceLock<Arc<Mutex<Vec<u8>>>> = OnceLock::new();
    let log = LOG.get_or_init(|| {
        let log = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&log);
        let layer = tracing_subscriber::fmt::layer()
            .with_writer(move || Sink(Arc::clone(&sink)))
            .with_ansi(false);
        // A GLOBAL filter, never `with_filter`: a per-layer one drops the
        // event after a bare `enabled` check on the same thread
        // (`the_capture_keeps_an_event_after_a_bare_check`).
        let only_connectivity = tracing_subscriber::filter::filter_fn(|meta| {
            meta.target() == "interweave::connectivity"
        });
        tracing::subscriber::set_global_default(
            tracing_subscriber::registry()
                .with(only_connectivity)
                .with(layer),
        )
        .expect("the one subscriber");
        log
    });
    String::from_utf8(log.lock().expect("lock").clone()).expect("utf-8")
}

/// A peer only an identity's own set trusts is recorded like the
/// operator's: the admission set, not the operator's list, decides whose
/// connection is `Connected` in `admin.peers.list`, and whether the
/// connectivity line names the peer or calls it `unlisted` (the readers
/// `outcomes.record` and `Who::of` take the driver's cached `admitted`). The
/// control is a peer on the operator's list, which reads the same way.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_peer_only_an_identitys_set_trusts_has_its_outcome_recorded() {
    use interweave_local_client_api::PeerOutcome;
    let ip = interweave_test_support::net::require_private_interface_v4();
    let _ = connectivity_log();
    let options = || CompositionOptions {
        listen: vec![format!("/ip4/{ip}/tcp/0")],
        ..CompositionOptions::default()
    };
    let (subject_id, subject_peer) = id();
    let (operator_id, operator_peer) = id();
    let (identity_id, identity_peer) = id();
    let subject = ComposedRuntime::start(&subject_id, &profile(&[&operator_peer], &[]), options())
        .await
        .expect("subject composes");
    let human = interweave_transport_api::EndpointId::parse_derived(
        "12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr",
    )
    .expect("the profile's endpoint");
    let trust = subject
        .sessions()
        .admin([AdminCapability::Trust].into())
        .await
        .expect("a port");
    assert_eq!(
        trust
            .set_endpoint_trust(human, identity_peer.clone(), true)
            .await,
        Ok(TrustChange::Set)
    );
    let address = format!("{}/p2p/{}", subject.listening()[0], subject_peer.as_str());
    // Each dials the subject, which admits it by the set that names it.
    let dialler = |id: ProfileIdentity| {
        let address = address.clone();
        let subject_peer = subject_peer.clone();
        async move {
            ComposedRuntime::start(&id, &profile(&[&subject_peer], &[address]), options())
                .await
                .expect("dialler composes")
        }
    };
    let operators = dialler(operator_id).await;
    let identitys = dialler(identity_id).await;
    let status = subject
        .sessions()
        .admin([AdminCapability::Status].into())
        .await
        .expect("a port");
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let rows = status.peers().await.expect("answered");
        let read = |peer: &TransportIdentity| {
            rows.iter()
                .find(|row| &row.peer == peer)
                .map(|row| (row.connected, row.last_outcome))
        };
        let connected = Some((true, Some(PeerOutcome::Connected)));
        if read(&operator_peer) == connected && read(&identity_peer) == connected {
            break;
        }
        assert!(tokio::time::Instant::now() < deadline, "never: {rows:?}");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    let log = connectivity_log();
    for peer in [&operator_peer, &identity_peer] {
        assert!(
            log.lines().any(|line| line.contains("peer connected")
                && line.contains(&format!("peer=\"{}\"", peer.as_str()))),
            "a line names {}: {log}",
            peer.as_str()
        );
    }
    operators.shutdown().await.expect("clean shutdown");
    identitys.shutdown().await.expect("clean shutdown");
    subject.shutdown().await.expect("clean shutdown");
}

/// The capture keeps an event that follows a bare `enabled` check of
/// another target on the same thread. libp2p-identify's handler makes one
/// (`tracing::enabled!(Level::DEBUG)` on a protocols change, at connection
/// set-up) with no event after it, and it reaches the subscriber when its
/// callsite's interest is `sometimes` -- what a thread losing the
/// callsite's first-registration race to another is handed, as runtimes
/// on two workers do at start. A PER-LAYER filter that refuses it sets its
/// bit in the thread's filter state, the registry still answers `true`
/// (tracing-subscriber 0.3.23), nothing consumes the bit, and the next
/// `always` event on that thread -- a connectivity line -- is dropped:
/// #782's merge queue lost a `peer connected` line so. The capture's
/// filter is therefore a global one.
#[test]
fn the_capture_keeps_an_event_after_a_bare_check() {
    use tracing::callsite::{Callsite, Identifier};
    use tracing::subscriber::Interest;
    struct Foreign;
    static FOREIGN: Foreign = Foreign;
    static META: tracing::Metadata<'static> = tracing::Metadata::new(
        "foreign",
        "libp2p_identify::handler",
        tracing::Level::DEBUG,
        None,
        None,
        None,
        tracing::field::FieldSet::new(&[], Identifier(&FOREIGN)),
        tracing::metadata::Kind::EVENT,
    );
    impl Callsite for Foreign {
        fn set_interest(&self, _: Interest) {}
        fn metadata(&self) -> &tracing::Metadata<'_> {
            &META
        }
    }
    let _ = connectivity_log();
    tracing::debug!(target: "interweave::connectivity", mark = "before-the-check", "probe");
    tracing::dispatcher::get_default(|dispatch| dispatch.enabled(&META));
    tracing::debug!(target: "interweave::connectivity", mark = "after-the-check", "probe");
    let log = connectivity_log();
    assert!(
        log.contains("mark=\"before-the-check\""),
        "the control: {log}"
    );
    assert!(
        log.contains("mark=\"after-the-check\""),
        "kept after the check: {log}"
    );
}

/// `profile` with a second configured endpoint, `agent`, beside `human`.
fn two_endpoint_profile(trusted: &[&TransportIdentity], statics: &[String]) -> ProfileConfig {
    let one = serde_norway::to_string(&profile(trusted, statics)).expect("serialises");
    let mut doc: serde_norway::Value = serde_norway::from_str(&one).expect("reparses");
    let entries = doc["endpoints"]["entries"]
        .as_sequence_mut()
        .expect("entries");
    let mut agent = entries[0].clone();
    agent["key"] = "12D3KooWEFtocnyKkCXyW3kXvHejTQTV7NBZ8bAhy7jNJU4t2Zq5.key".into();
    agent["alias"] = "agent".into();
    entries.push(agent);
    serde_norway::from_value(doc).expect("the profile parses")
}

/// An identity's own inbound set routes a direct message to it alone
/// (ADR-0067 decision 6), over real sockets: S is admitted to R only
/// because E1's set holds it, so a direct message to E1 is accepted and
/// read by E1's session, the same message to E2 (no set of its own, the
/// operator's list empty) is answered `no_route` -- the sender sees
/// `RemoteEndpointUnavailable`, never a policy reason -- and reaches
/// nothing, and once S leaves E1's set the connection closes as `policy`
/// and no further message is accepted.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_identitys_inbound_set_routes_a_direct_message_to_it_alone() {
    let ip = interweave_test_support::net::require_private_interface_v4();
    let listen = CompositionOptions {
        listen: vec![format!("/ip4/{ip}/tcp/0")],
        ..CompositionOptions::default()
    };
    let e1 = interweave_test_support::endpoint_keys::endpoint_id("human");
    let e2 = interweave_test_support::endpoint_keys::endpoint_id("agent");
    let (r_id, r) = id();
    let (s_id, s) = id();
    let mut receiver =
        ComposedRuntime::start(&r_id, &two_endpoint_profile(&[], &[]), listen.clone())
            .await
            .expect("r composes");
    let admin = receiver
        .sessions()
        .admin([AdminCapability::Trust].into())
        .await
        .expect("a port");
    // E1's own set holds S; the operator's list holds nobody.
    assert_eq!(
        admin.set_endpoint_trust(e1.clone(), s.clone(), true).await,
        Ok(TrustChange::Set)
    );
    assert!(
        admin
            .trust()
            .await
            .expect("the operator's list")
            .allowed
            .is_empty()
    );
    let reading = |endpoint: &interweave_transport_api::EndpointId| {
        SessionRequest::new(
            "human-client",
            Some(endpoint.clone()),
            [DataCapability::Events],
        )
        .expect("in bounds")
    };
    let at_e1 = receiver
        .sessions()
        .open(reading(&e1))
        .await
        .expect("leases e1");
    let at_e2 = receiver
        .sessions()
        .open(reading(&e2))
        .await
        .expect("leases e2");

    let r_addr = format!("{}/p2p/{}", receiver.listening()[0], r.as_str());
    let mut sender = ComposedRuntime::start(&s_id, &profile(&[&r], &[r_addr]), listen)
        .await
        .expect("s composes");
    let connected = |event: &TransportEvent, who: &TransportIdentity| matches!(event, TransportEvent::PeerConnected { peer, .. } if peer == who);
    while !connected(&next_within(&mut receiver).await, &s) {}
    while !connected(&next_within(&mut sender).await, &r) {}
    let sending = sender
        .sessions()
        .open(
            SessionRequest::new("human-client", Some(e1.clone()), [DataCapability::Commands])
                .expect("in bounds"),
        )
        .await
        .expect("s leases");
    let send = |to: &interweave_transport_api::EndpointId, tag: u8| {
        sending.send_direct(
            DirectDestination {
                peer: r.clone(),
                endpoint: Some(to.clone()),
            },
            MessageId::from_bytes([tag; 16]),
            Payload::at_ceiling(None, vec![tag]).expect("within the ceiling"),
        )
    };

    // Positive: E1's set admits S at the route.
    assert_eq!(
        tokio::time::timeout(PATIENCE, send(&e1, 1))
            .await
            .expect("answered"),
        Ok(e1.clone())
    );
    tokio::time::timeout(PATIENCE, at_e1.ready())
        .await
        .expect("e1 is owed something")
        .expect("ready");
    let got = at_e1.events(16).await.expect("reads");
    assert!(
        got.iter().any(|e| matches!(
            e,
            SessionEvent::Direct(d) if d.source_peer == s && d.destination_endpoint == e1
        )),
        "e1 read S's message: {got:?}"
    );

    // Negative: E2 has no set, and the operator's list lacks S.
    assert_eq!(
        tokio::time::timeout(PATIENCE, send(&e2, 2))
            .await
            .expect("answered"),
        Err(TransportError::RemoteEndpointUnavailable),
        "the wire's no_route class"
    );
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(
        at_e2
            .events(16)
            .await
            .expect("reads")
            .iter()
            .all(|e| !matches!(e, SessionEvent::Direct(_))),
        "nothing reached e2"
    );

    // Revoke S from E1's set: closed as policy, and nothing more accepted.
    assert_eq!(
        admin.set_endpoint_trust(e1.clone(), s.clone(), false).await,
        Ok(TrustChange::Set)
    );
    let reason = loop {
        if let TransportEvent::PeerDisconnected {
            peer, reason_class, ..
        } = next_within(&mut receiver).await
            && peer == s
        {
            break reason_class;
        }
    };
    assert_eq!(reason, DisconnectReason::Policy);
    let after = tokio::time::timeout(PATIENCE, send(&e1, 3))
        .await
        .expect("answered");
    assert!(after.is_err(), "no longer accepted: {after:?}");
    drop((at_e1, at_e2, sending));
}
