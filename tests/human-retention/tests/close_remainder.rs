// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! `RETENTION.md` §4, the client's half of a session's orderly close: what
//! the close hands back -- the session queue's remainder -- is committed
//! unread before the session counts as closed, and the close of an
//! identity's Remove commits none of it (ADR-0061 decision 7).
//!
//! Driven over the real bindings, never the fake: two runtimes composed
//! from profiles and connected over real sockets on the host's private
//! address, the receiving facade on B's in-process binding (Android's
//! shape) or on an `IpcBinding` to B's binding served on the daemon's
//! sockets (the desktop's and the command line's). A direct message is
//! answered `AcceptedV2` -- admitted to the receiver's endpoint queue --
//! and the facade drains nothing before its close, so the message reaches
//! it only as the close's remainder: a client that dropped the remainder
//! fails the commit cases with no row.

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic)]

mod common;

use std::time::Duration;

use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_store::{HumanStore, StoreOptions};
use interweave_human_transport_client::{
    AssertingBinding, ClientConfig, SessionBinding, SessionState, TransportClient,
};
use interweave_ipc_client::{IpcBinding, SocketPaths as ClientPaths};
use interweave_ipc_server::{KeepalivePolicy, Limits, ServerConfig, SocketPaths, bind, serve};
use interweave_local_client_api::{
    DataCapability, DataSessionBinding as _, DataSessionPort as _, SessionRequest,
};
use interweave_profile_config::ProfileConfig;
use interweave_profile_identity::ProfileIdentity;
use interweave_transport_api::{
    DirectDestination, EndpointId, MediaType, MessageId, Payload, TransportEvent,
    TransportIdentity, TransportRuntime,
};
use interweave_transport_composition::{ComposedRuntime, CompositionOptions, InProcessBinding};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

/// How long a connection or a session open may take on a loaded host.
const PATIENCE: Duration = Duration::from_secs(30);

fn human() -> EndpointId {
    interweave_test_support::endpoint_keys::endpoint_id("human")
}

fn agent() -> EndpointId {
    interweave_test_support::endpoint_keys::endpoint_id("agent")
}

/// The profile `local-client-conformance`'s fixture composes: `human`,
/// unadvertised and the default, and `agent`, both enabled; `trusted` the
/// one allowed peer.
fn profile(trusted: &TransportIdentity, statics: &[String]) -> ProfileConfig {
    let peers: Vec<String> = statics.iter().map(|s| format!("\"{s}\"")).collect();
    let doc = format!(
        "schema_version: 2
trust:
  policy: static-allowlist
  allowed_peers: [\"{}\"]
endpoints:
  default_direct_endpoint: human
  entries:
    - key: 12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr.key
      alias: human
      enabled: true
      advertise: false
    - key: 12D3KooWEFtocnyKkCXyW3kXvHejTQTV7NBZ8bAhy7jNJU4t2Zq5.key
      alias: agent
      enabled: true
      advertise: true
discovery:
  providers:
    - type: static-bootstrap
      enabled: true
      priority: 10
      config:
        peers: [{}]
",
        trusted.as_str(),
        peers.join(", ")
    );
    serde_norway::from_str(&doc).expect("the document parses")
}

fn id() -> (ProfileIdentity, TransportIdentity) {
    let identity = ProfileIdentity::generate();
    let peer = identity.transport_identity().expect("peer id");
    (identity, peer)
}

async fn wait_connected(runtime: &mut ComposedRuntime, peer: &TransportIdentity) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        match tokio::time::timeout(remaining, runtime.next_event()).await {
            Ok(Some(TransportEvent::PeerConnected { peer: got, .. })) if &got == peer => return,
            Ok(Some(_)) => {}
            Ok(None) => panic!("the runtime stopped"),
            Err(elapsed) => panic!(
                "no PeerConnected from {} within {PATIENCE:?} ({elapsed})",
                peer.as_str()
            ),
        }
    }
}

/// A private state directory and the options naming its overlays: every
/// production binding keeps them (ADR-0028).
fn with_state(options: &CompositionOptions) -> (tempfile::TempDir, CompositionOptions) {
    let dir = common::private_tempdir();
    let options = CompositionOptions {
        trust_overlay_file: Some(
            dir.path()
                .join(interweave_profile_config::trust_overlay::TRUST_OVERLAY_FILE),
        ),
        endpoint_overlay_file: Some(
            dir.path()
                .join(interweave_profile_config::endpoint_overlay::ENDPOINT_OVERLAY_FILE),
        ),
        bootstrap_overlay_file: Some(
            dir.path()
                .join(interweave_profile_config::bootstrap_overlay::BOOTSTRAP_OVERLAY_FILE),
        ),
        ..options.clone()
    };
    (dir, options)
}

/// Two composed runtimes, A dialling B, both seeing the connection.
struct Pair {
    a: ComposedRuntime,
    b: ComposedRuntime,
    b_peer: TransportIdentity,
    _state: [tempfile::TempDir; 2],
}

impl Pair {
    async fn start() -> Self {
        let ip = interweave_test_support::net::require_private_interface_v4();
        let options = CompositionOptions {
            listen: vec![format!("/ip4/{ip}/tcp/0")],
            ..CompositionOptions::default()
        };
        let (a_id, a_peer) = id();
        let (b_id, b_peer) = id();
        let (a_state, a_options) = with_state(&options);
        let (b_state, b_options) = with_state(&options);
        let mut b = ComposedRuntime::start(&b_id, &profile(&a_peer, &[]), b_options)
            .await
            .expect("b composes");
        let b_addr = format!("{}/p2p/{}", b.listening()[0], b_peer.as_str());
        let mut a = ComposedRuntime::start(&a_id, &profile(&b_peer, &[b_addr]), a_options)
            .await
            .expect("a composes");
        wait_connected(&mut a, &b_peer).await;
        wait_connected(&mut b, &a_peer).await;
        Self {
            a,
            b,
            b_peer,
            _state: [a_state, b_state],
        }
    }

    async fn stop(self) {
        self.a.shutdown().await.expect("a stops");
        self.b.shutdown().await.expect("b stops");
    }
}

/// B's in-process binding served on the daemon's sockets, and an
/// `IpcBinding` to it.
struct Served {
    _root: tempfile::TempDir,
    stop: oneshot::Sender<()>,
    server: JoinHandle<()>,
    binding: IpcBinding,
}

impl Served {
    fn start(binding: InProcessBinding, peer: &TransportIdentity) -> Self {
        let root = common::private_tempdir();
        let run_dir = root.path().join("interweave");
        let paths = SocketPaths {
            data: run_dir.join("data.sock"),
            admin: run_dir.join("admin.sock"),
            run_dir,
        };
        let listeners = bind(&paths).expect("binds");
        let config = ServerConfig {
            peer: peer.clone(),
            limits: Limits::default(),
            keepalive: KeepalivePolicy::default(),
            shutdown_grace: Duration::from_secs(1),
            command_deadline: Duration::from_secs(10),
            write_stall: interweave_ipc_server::WRITE_STALL,
        };
        let (stop, stopped) = oneshot::channel();
        let server = tokio::spawn(async move {
            let _ = serve(listeners, binding, config, async {
                let _ = stopped.await;
            })
            .await;
        });
        let binding = IpcBinding::new(
            ClientPaths {
                data: paths.data.clone(),
                admin: paths.admin.clone(),
            },
            "human-retention",
        );
        Self {
            _root: root,
            stop,
            server,
            binding,
        }
    }

    async fn stop(self) {
        let _ = self.stop.send(());
        self.server.await.expect("the server stops");
    }
}

/// The receiving facade, leasing `human` -- the identity its store speaks
/// as -- through `binding`, with no channel joined.
fn receiver<B: SessionBinding + Clone, A: AssertingBinding>(
    binding: B,
    admin: A,
) -> TransportClient<B, A> {
    TransportClient::new(
        binding,
        admin,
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
    .expect("pending rows read")
}

/// Tick until the facade holds its lease: the advertise assertion answers
/// on its own time.
async fn ready<B: SessionBinding, A: AssertingBinding>(client: &mut TransportClient<B, A>) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut now = 0;
    loop {
        assert!(
            tokio::time::Instant::now() < deadline,
            "not ready within {PATIENCE:?}: {:?}",
            client.session_state()
        );
        client.tick(now).await;
        if matches!(client.session_state(), SessionState::Ready { .. }) {
            return;
        }
        now += 1;
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// From A's `agent`, one human-chat message to B's default endpoint,
/// answered `AcceptedV2`: admitted to the receiver's endpoint queue.
async fn accepted_on(a: &InProcessBinding, b_peer: &TransportIdentity, text: &str) {
    let sender = a
        .open(
            SessionRequest::new("raw", Some(agent()), [DataCapability::Commands]).expect("bounds"),
        )
        .await
        .expect("opens");
    let envelope = HumanChatV2 {
        v: 2,
        kind: MessageKind::Text,
        app_message_id: format!("{:032x}", 0xc105e_u128),
        text: text.to_owned(),
        reply_to: None,
        sent_at_ms: None,
        from_endpoint: None,
    };
    let landed = sender
        .send_direct(
            DirectDestination::to_default(b_peer.clone()),
            MessageId::from_bytes([0x5e; 16]),
            Payload::at_ceiling(
                Some(
                    MediaType::parse("application/vnd.interweave-human-chat+json;v=2")
                        .expect("valid"),
                ),
                serde_json::to_vec(&envelope).expect("json"),
            )
            .expect("fits"),
        )
        .await
        .expect("accepted by the receiver's queue");
    assert_eq!(landed, human(), "the receiver's endpoint took it");
    let _ = sender.close().await;
}

/// What a close left in the store: the receiver's unread rows.
async fn closed_rows<B: SessionBinding, A: AssertingBinding>(
    mut client: TransportClient<B, A>,
    for_remove: bool,
) -> usize {
    if for_remove {
        client.close_for_remove().await;
    } else {
        client.close().await;
    }
    assert_eq!(client.session_state(), &SessionState::Closed);
    client.store_mut().unread_inbound().expect("unread").len()
}

async fn in_process(for_remove: bool) -> usize {
    let pair = Pair::start().await;
    let b = pair.b.sessions();
    let mut client = receiver(b.clone(), b);
    ready(&mut client).await;
    accepted_on(&pair.a.sessions(), &pair.b_peer, "kept by the close").await;
    let rows = closed_rows(client, for_remove).await;
    pair.stop().await;
    rows
}

async fn over_ipc(for_remove: bool) -> usize {
    let pair = Pair::start().await;
    let served = Served::start(pair.b.sessions(), &pair.b_peer);
    let mut client = receiver(served.binding.clone(), served.binding.clone());
    ready(&mut client).await;
    accepted_on(&pair.a.sessions(), &pair.b_peer, "kept by the close").await;
    let rows = closed_rows(client, for_remove).await;
    served.stop().await;
    pair.stop().await;
    rows
}

/// In process: the message admitted and never drained is an unread row
/// after the close. Mutation: the close's remainder not committed
/// (`client.rs` `close_session`) -- no row.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn in_process_a_close_commits_its_remainder_unread() {
    assert_eq!(in_process(false).await, 1);
}

/// Over IPC, the same: the remainder the server writes after the client
/// ends its half, and what the client had buffered, are one hand-over.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn over_ipc_a_close_commits_its_remainder_unread() {
    assert_eq!(over_ipc(false).await, 1);
}

/// In process, an identity's Remove: the close commits none of it.
/// Mutation: `close_for_remove` committing -- one row.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn in_process_a_close_for_remove_commits_none() {
    assert_eq!(in_process(true).await, 0);
}

/// Over IPC, an identity's Remove: the close commits none of it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn over_ipc_a_close_for_remove_commits_none() {
    assert_eq!(over_ipc(true).await, 0);
}
