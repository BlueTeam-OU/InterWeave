// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The bridge end to end against the in-memory fake (plan §19 P4): the
//! host's side is a pair of pipes carrying the JSON-RPC lines, the
//! daemon's is a fake node, and the far peer is the other node. A wrapper
//! around the binding records every port method the bridge calls and
//! every capability it asks for (P3), and can take the daemon away and
//! bring it back (the daemon-away test). What two real daemons add is
//! step 4's.

#![allow(clippy::expect_used, clippy::panic)]

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use interweave_claude_channel::serve::{Config, Env, serve};
use interweave_local_client_api::{
    DataCapability, DataSessionBinding, DataSessionPort, LocalDataSession, SessionEvent,
    SessionLosses, SessionRequest,
};
use interweave_local_client_fake::{FakeConfig, FakeEndpoint, FakeNetwork, FakeNode, FakeSession};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{
    BroadcastMessageV1, ChannelId, DirectDestination, EndpointDirectoryV1, EndpointId,
    MAX_PAYLOAD_BYTES, MessageId, Payload, TransportError, TransportIdentity,
};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader, DuplexStream, Lines};

const PATIENCE: Duration = Duration::from_secs(10);

/// The bridge's clock in these tests, unless a test moves it.
const NOW_MS: u64 = 1_791_227_222_497;

fn endpoint(s: &str) -> EndpointId {
    endpoint_id(s)
}

fn general() -> ChannelId {
    ChannelId::parse("general").expect("channel")
}

fn config() -> FakeConfig {
    FakeConfig {
        peer: ProfileIdentity::generate()
            .transport_identity()
            .expect("peer id"),
        endpoints: vec![
            FakeEndpoint::open(endpoint("human"), false),
            FakeEndpoint::open(endpoint("claude"), false),
        ],
        default_endpoint: Some(endpoint("human")),
        queue_bound: 16,
    }
}

/// What the bridge did to the daemon, as the daemon would see it.
#[derive(Default)]
struct Record {
    calls: Mutex<Vec<String>>,
    requests: Mutex<Vec<SessionRequest>>,
    /// The daemon is away: opens and session calls answer
    /// `BackendUnavailable`.
    down: AtomicBool,
    /// Joins are refused, as a daemon that will not take one answers.
    refuse_join: AtomicBool,
    /// The next join ends the session, as a daemon stopping between the
    /// open and the re-join does: the session is down from then on, and
    /// the join answers `ShuttingDown`, the code the IPC binding gives a
    /// graceful stop.
    die_on_join: AtomicBool,
    /// Leaves are refused by a live daemon.
    refuse_leave: AtomicBool,
    /// The next leave ends the session, answering `ShuttingDown`.
    die_on_leave: AtomicBool,
    /// When each open was asked, on the test's clock.
    opens: Mutex<Vec<tokio::time::Instant>>,
    /// Every open succeeds and the session it gives has already ended:
    /// a daemon that accepts and closes at once.
    accept_and_close: AtomicBool,
    /// Direct sends never answer, as a daemon whose answer waits behind
    /// undrained events: each is recorded `send_direct cancelled` when the
    /// bridge drops it, which is what sends the IPC binding's cancel.
    hold_send: AtomicBool,
    /// Joins never answer, recorded `join cancelled` the same way.
    hold_join: AtomicBool,
    /// Leaves never answer, recorded `leave cancelled`: the daemon still
    /// holds the join.
    hold_leave: AtomicBool,
    /// Joins and leaves take effect at the daemon and then never answer:
    /// a cancel that races a completed call.
    land_then_hold: AtomicBool,
    /// `ready` does not resolve, so events gather at the daemon until it
    /// is lifted and the bridge sees them all at once.
    hold_ready: AtomicBool,
    /// How many times the bridge has asked `ready`.
    readies: AtomicU64,
    /// `losses` answers `ProtocolUnsupported`, which no major-3
    /// connection does (3.0 has the method); scripted to keep the mapping
    /// tested.
    losses_unsupported: AtomicBool,
    /// `losses` never answers, recorded `losses cancelled` when dropped.
    hold_losses: AtomicBool,
    /// A join moves the bridge's clock here first, as a slow round trip
    /// would: the bridge's clock and the instant.
    clock_on_join: Mutex<Option<(Arc<AtomicU64>, u64)>>,
}

/// Records `<call> cancelled` when a held call is dropped unanswered.
struct Cancelled(Arc<Record>, &'static str);

impl Drop for Cancelled {
    fn drop(&mut self) {
        self.0.call(&format!("{} cancelled", self.1));
    }
}

impl Record {
    fn call(&self, name: &str) {
        self.calls.lock().expect("lock").push(name.to_owned());
    }
    fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("lock").clone()
    }
    fn down(&self) -> Result<(), TransportError> {
        if self.down.load(Ordering::SeqCst) {
            Err(TransportError::BackendUnavailable)
        } else {
            Ok(())
        }
    }
}

#[derive(Clone)]
struct Recorded {
    node: FakeNode,
    record: Arc<Record>,
}

struct RecordedSession {
    inner: FakeSession,
    record: Arc<Record>,
}

impl DataSessionBinding for Recorded {
    type Session = RecordedSession;

    async fn open(&self, request: SessionRequest) -> Result<RecordedSession, TransportError> {
        self.record.call("open");
        self.record
            .opens
            .lock()
            .expect("lock")
            .push(tokio::time::Instant::now());
        self.record
            .requests
            .lock()
            .expect("lock")
            .push(request.clone());
        self.record.down()?;
        Ok(RecordedSession {
            inner: self.node.open(request).await?,
            record: Arc::clone(&self.record),
        })
    }
}

impl DataSessionPort for RecordedSession {
    fn session(&self) -> &LocalDataSession {
        self.inner.session()
    }
    async fn join(&self, channel: ChannelId) -> Result<(), TransportError> {
        self.record.call("join");
        if let Some((clock, at)) = self.record.clock_on_join.lock().expect("lock").as_ref() {
            clock.store(*at, Ordering::SeqCst);
        }
        self.record.down()?;
        if self.record.hold_join.load(Ordering::SeqCst) {
            let _cancelled = Cancelled(Arc::clone(&self.record), "join");
            std::future::pending::<()>().await;
        }
        if self.record.land_then_hold.load(Ordering::SeqCst) {
            self.inner.join(channel).await?;
            let _cancelled = Cancelled(Arc::clone(&self.record), "join");
            std::future::pending::<()>().await;
            unreachable!("held");
        }
        if self.record.refuse_join.load(Ordering::SeqCst) {
            return Err(TransportError::Overloaded);
        }
        if self.record.die_on_join.swap(false, Ordering::SeqCst) {
            self.record.down.store(true, Ordering::SeqCst);
            return Err(TransportError::ShuttingDown);
        }
        self.inner.join(channel).await
    }
    async fn leave(&self, channel: ChannelId) -> Result<(), TransportError> {
        self.record.call("leave");
        self.record.down()?;
        if self.record.hold_leave.load(Ordering::SeqCst) {
            let _cancelled = Cancelled(Arc::clone(&self.record), "leave");
            std::future::pending::<()>().await;
        }
        if self.record.refuse_leave.load(Ordering::SeqCst) {
            return Err(TransportError::Overloaded);
        }
        if self.record.land_then_hold.load(Ordering::SeqCst) {
            self.inner.leave(channel).await?;
            let _cancelled = Cancelled(Arc::clone(&self.record), "leave");
            std::future::pending::<()>().await;
            unreachable!("held");
        }
        if self.record.die_on_leave.swap(false, Ordering::SeqCst) {
            self.record.down.store(true, Ordering::SeqCst);
            return Err(TransportError::ShuttingDown);
        }
        self.inner.leave(channel).await
    }
    async fn broadcast(
        &self,
        channel: ChannelId,
        message: BroadcastMessageV1,
    ) -> Result<(), TransportError> {
        self.record.call("broadcast");
        self.record.down()?;
        self.inner.broadcast(channel, message).await
    }
    async fn send_direct(
        &self,
        destination: DirectDestination,
        message_id: MessageId,
        payload: Payload,
    ) -> Result<EndpointId, TransportError> {
        self.record.call("send_direct");
        self.record.down()?;
        if self.record.hold_send.load(Ordering::SeqCst) {
            let _cancelled = Cancelled(Arc::clone(&self.record), "send_direct");
            std::future::pending::<()>().await;
        }
        self.inner
            .send_direct(destination, message_id, payload)
            .await
    }
    async fn events(&self, max: usize) -> Result<Vec<SessionEvent>, TransportError> {
        self.record.down()?;
        if self.record.accept_and_close.load(Ordering::SeqCst) {
            return Err(TransportError::BackendUnavailable);
        }
        self.inner.events(max).await
    }
    async fn ready(&self) -> Result<(), TransportError> {
        self.record.readies.fetch_add(1, Ordering::SeqCst);
        // Polled: a daemon taken away is seen within a tick, as a real
        // connection's end would be.
        loop {
            self.record.down()?;
            if self.record.hold_ready.load(Ordering::SeqCst) {
                tokio::time::sleep(Duration::from_millis(20)).await;
                continue;
            }
            if self.record.accept_and_close.load(Ordering::SeqCst) {
                return Err(TransportError::BackendUnavailable);
            }
            if let Ok(woke) =
                tokio::time::timeout(Duration::from_millis(20), self.inner.ready()).await
            {
                return woke;
            }
        }
    }
    async fn losses(&self) -> Result<SessionLosses, TransportError> {
        self.record.call("losses");
        self.record.down()?;
        if self.record.hold_losses.load(Ordering::SeqCst) {
            let _cancelled = Cancelled(Arc::clone(&self.record), "losses");
            std::future::pending::<()>().await;
        }
        if self.record.losses_unsupported.load(Ordering::SeqCst) {
            return Err(TransportError::ProtocolUnsupported);
        }
        self.inner.losses().await
    }
    async fn query_endpoints(
        &self,
        peer: TransportIdentity,
    ) -> Result<EndpointDirectoryV1, TransportError> {
        self.record.call("query_endpoints");
        self.inner.query_endpoints(peer).await
    }
    async fn close(self) -> Result<Vec<SessionEvent>, interweave_local_client_api::CloseError> {
        self.record.call("close");
        self.inner.close().await
    }
}

/// A bridge on node A's `claude` endpoint, a peer session on node B's
/// `human`, and the host's two pipes.
struct World {
    a: FakeNode,
    b: FakeNode,
    peer: FakeSession,
    record: Arc<Record>,
    host_in: DuplexStream,
    host_out: Lines<BufReader<DuplexStream>>,
    next_id: u64,
    /// Pull mode: a push notification on the host's pipe fails the test.
    pull: bool,
    /// The bridge's clock, which a test may move.
    clock: Arc<AtomicU64>,
}

impl World {
    async fn start() -> Self {
        Self::start_in(interweave_claude_channel_core::Delivery::Push).await
    }

    async fn start_pull() -> Self {
        Self::start_in(interweave_claude_channel_core::Delivery::Pull).await
    }

    async fn start_in(delivery: interweave_claude_channel_core::Delivery) -> Self {
        Self::start_with(delivery, config()).await
    }

    /// The bridge on A, and B as `b` configures it: its peer, for one.
    async fn start_with(delivery: interweave_claude_channel_core::Delivery, b: FakeConfig) -> Self {
        let peer_endpoint = b.default_endpoint.clone();
        let (a, b) = FakeNetwork::pair(config(), b);
        let record = Arc::new(Record::default());
        let binding = Recorded {
            node: a.clone(),
            record: Arc::clone(&record),
        };
        let (host_in, bridge_in) = tokio::io::duplex(1 << 16);
        let (bridge_out, host_out) = tokio::io::duplex(1 << 16);
        let counter = Arc::new(AtomicU8::new(0));
        let clock = Arc::new(AtomicU64::new(NOW_MS));
        let read = Arc::clone(&clock);
        let env = Env {
            now_ms: Box::new(move || read.load(Ordering::SeqCst)),
            entropy: Box::new(move || {
                let n = counter.fetch_add(1, Ordering::SeqCst);
                let mut bytes = [0xa5; 16];
                bytes[0] = n;
                bytes
            }),
            log: interweave_claude_channel::log::Log::stderr_only(
                interweave_claude_channel::log::Level::Debug,
                "test",
            ),
        };
        let config = Config {
            endpoint: endpoint("claude"),
            endpoint_alias: None,
            desired_channels: Ok(vec![general()]),
            delivery,
        };
        tokio::spawn(serve(
            binding,
            config,
            env,
            BufReader::new(bridge_in),
            bridge_out,
        ));
        let peer = b
            .open(
                SessionRequest::new(
                    "test-peer",
                    peer_endpoint,
                    [DataCapability::Events, DataCapability::Commands],
                )
                .expect("request"),
            )
            .await
            .expect("opens");
        let mut world = Self {
            a,
            b,
            peer,
            record,
            host_in,
            host_out: BufReader::new(host_out).lines(),
            next_id: 0,
            pull: delivery == interweave_claude_channel_core::Delivery::Pull,
            clock,
        };
        world.wait_connected().await;
        world
    }

    async fn line(&mut self) -> Value {
        let line = tokio::time::timeout(PATIENCE, self.host_out.next_line())
            .await
            .expect("a line in time")
            .expect("readable")
            .expect("not closed");
        serde_json::from_str(&line).expect("one JSON value per line")
    }

    async fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        self.host_in
            .write_all(format!("{line}\n").as_bytes())
            .await
            .expect("written");
        loop {
            let answer = self.line().await;
            if answer["id"] == json!(id) {
                return answer;
            }
            assert!(
                answer.get("method").is_some(),
                "only notifications between: {answer}"
            );
            assert!(!self.pull, "pull mode pushes nothing: {answer}");
        }
    }

    /// A tool call's text, and whether it is an error.
    async fn tool(&mut self, name: &str, arguments: Value) -> (String, bool) {
        let answer = self
            .request("tools/call", json!({"name": name, "arguments": arguments}))
            .await;
        let text = answer["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("a tool result: {answer}"))
            .to_owned();
        (text, answer["result"]["isError"] == json!(true))
    }

    async fn status(&mut self) -> Value {
        let (text, error) = self.tool("status", json!({})).await;
        assert!(!error, "{text}");
        serde_json::from_str(&text).expect("status is JSON")
    }

    async fn wait_connected(&mut self) {
        let deadline = tokio::time::Instant::now() + PATIENCE;
        while self.status().await["endpoint_lease_state"] != json!("held") {
            assert!(tokio::time::Instant::now() < deadline, "never connected");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    async fn notification(&mut self) -> Value {
        loop {
            let line = self.line().await;
            if line["method"] == json!("notifications/claude/channel") {
                return line["params"].clone();
            }
        }
    }

    /// The next channel notification as the host reads it: the line's
    /// own text, every byte the bridge wrote for it.
    async fn notification_text(&mut self) -> String {
        loop {
            let line = tokio::time::timeout(PATIENCE, self.host_out.next_line())
                .await
                .expect("a line in time")
                .expect("readable")
                .expect("not closed");
            let value: Value = serde_json::from_str(&line).expect("one JSON value per line");
            if value["method"] == json!("notifications/claude/channel") {
                return line;
            }
        }
    }

    /// `receive(max)`'s structured answer.
    async fn receive(&mut self, max: Option<u64>) -> Value {
        let arguments = max.map_or_else(|| json!({}), |max| json!({"max": max}));
        let (text, error) = self.tool("receive", arguments).await;
        assert!(!error, "{text}");
        serde_json::from_str(&text).expect("receive is JSON")
    }

    /// Wait until the pull queue holds `depth`.
    async fn wait_depth(&mut self, depth: u64) {
        let deadline = tokio::time::Instant::now() + PATIENCE;
        while self.status().await["pull_queue"]["depth"] != json!(depth) {
            assert!(
                tokio::time::Instant::now() < deadline,
                "never reached {depth}"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// The peer publishes `n` broadcasts on `general`, each its own id.
    async fn peer_broadcasts(&self, first: u8, n: u8) {
        for i in first..first + n {
            self.peer
                .broadcast(
                    general(),
                    BroadcastMessageV1 {
                        message_id: MessageId::from_bytes([i; 16]),
                        sent_at_ms: 0,
                        payload: Payload::new(
                            None,
                            format!("b{i:03}").into_bytes(),
                            MAX_PAYLOAD_BYTES,
                        )
                        .expect("payload"),
                    },
                )
                .await
                .expect("accepted");
        }
    }

    async fn peer_sends(&self, content: &str) {
        self.peer
            .send_direct(
                DirectDestination {
                    peer: self.a.peer().clone(),
                    endpoint: Some(endpoint("claude")),
                },
                MessageId::from_bytes([9; 16]),
                Payload::new(None, content.as_bytes().to_vec(), MAX_PAYLOAD_BYTES)
                    .expect("payload"),
            )
            .await
            .expect("accepted");
    }
}

/// The era test (§19, P5) through the bridge's own loop.
#[tokio::test]
async fn the_host_is_kept_in_the_2025_11_25_era() {
    let mut w = World::start().await;
    let discover = w.request("server/discover", json!({})).await;
    assert_eq!(discover["error"]["code"], json!(-32601));
    let init = w
        .request("initialize", json!({"protocolVersion": "2026-07-28"}))
        .await;
    assert_eq!(init["result"]["protocolVersion"], json!("2025-11-25"));
    let tools = w.request("tools/list", json!({})).await;
    assert_eq!(tools["result"]["tools"].as_array().map(Vec::len), Some(7));
}

/// Incoming direct → a channel event with both endpoints and no `source`
/// key; `reply` takes the exact route back (§19 required tests).
#[tokio::test]
async fn an_inbound_direct_is_notified_and_replied_to_on_its_route() {
    let mut w = World::start().await;
    // From B's `claude`, which is not B's default (`human`): a reply that
    // dropped its route would land on the default instead.
    let b_claude =
        w.b.open(
            SessionRequest::new(
                "test-peer",
                Some(endpoint("claude")),
                [DataCapability::Events, DataCapability::Commands],
            )
            .expect("request"),
        )
        .await
        .expect("opens");
    b_claude
        .send_direct(
            DirectDestination {
                peer: w.a.peer().clone(),
                endpoint: Some(endpoint("claude")),
            },
            MessageId::from_bytes([4; 16]),
            Payload::new(None, b"hello claude".to_vec(), MAX_PAYLOAD_BYTES).expect("payload"),
        )
        .await
        .expect("accepted");
    let n = w.notification().await;
    assert_eq!(n["content"], json!("hello claude"));
    let meta = &n["meta"];
    assert_eq!(meta["delivery_mode"], json!("direct"));
    assert_eq!(meta["source_peer"], json!(w.b.peer().as_str()));
    assert_eq!(
        meta["source_endpoint"],
        json!(endpoint_id("claude").as_str())
    );
    assert_eq!(
        meta["destination_endpoint"],
        json!(endpoint_id("claude").as_str())
    );
    assert!(meta.get("source").is_none(), "no source key: {meta}");
    let token = meta["reply_token"].as_str().expect("a token").to_owned();

    let (text, error) = w
        .tool(
            "reply",
            json!({"reply_token": token, "content": "hello back"}),
        )
        .await;
    assert!(!error, "{text}");
    assert_eq!(
        text,
        format!(
            "remote transport accepted at endpoint {}",
            endpoint_id("claude").as_str()
        )
    );
    let events = b_claude.events(usize::MAX).await.expect("events");
    let reply = events
        .iter()
        .find_map(|e| match e {
            SessionEvent::Direct(d) => Some(d),
            _ => None,
        })
        .expect("the reply arrived");
    assert_eq!(reply.source_endpoint, endpoint("claude"));
    assert_eq!(reply.payload.bytes(), b"hello back");

    let (text, error) = w
        .tool(
            "reply",
            json!({"reply_token": "not-a-token", "content": "x"}),
        )
        .await;
    assert!(error, "an unknown token fails: {text}");
    assert!(text.starts_with("InvalidArgument"), "{text}");
}

/// `send` names the endpoint, or the remote default when it does not:
/// the explicit target is B's `claude`, not its default `human`, and the
/// message arrives at the session leased there.
#[tokio::test]
async fn send_is_endpoint_aware() {
    let mut w = World::start().await;
    let b_claude =
        w.b.open(
            SessionRequest::new(
                "test-peer",
                Some(endpoint("claude")),
                [DataCapability::Events, DataCapability::Commands],
            )
            .expect("request"),
        )
        .await
        .expect("opens");
    let b = w.b.peer().as_str().to_owned();
    let (text, _) = w
        .tool(
            "send",
            json!({"peer": b, "endpoint": endpoint_id("claude").as_str(), "content": "x"}),
        )
        .await;
    assert_eq!(
        text,
        format!(
            "remote transport accepted at endpoint {}",
            endpoint_id("claude").as_str()
        )
    );
    let arrived = b_claude.events(usize::MAX).await.expect("events");
    assert!(
        arrived
            .iter()
            .any(|e| matches!(e, SessionEvent::Direct(d) if d.payload.bytes() == b"x")),
        "it arrived at B's claude: {arrived:?}"
    );
    let (text, _) = w.tool("send", json!({"peer": b, "content": "y"})).await;
    assert_eq!(
        text,
        format!(
            "remote transport accepted at endpoint {}",
            endpoint_id("human").as_str()
        ),
        "the default route is the remote's configured default"
    );
}

/// Broadcast: join, receive, reply on the channel; once left, the reply
/// fails `ChannelNotJoined` and nothing rejoins.
#[tokio::test]
async fn broadcast_join_publish_reply_and_leave() {
    let mut w = World::start().await;
    let (text, error) = w.tool("join", json!({"channel": "general"})).await;
    assert!(!error, "{text}");
    w.peer.join(general()).await.expect("peer joins");
    w.peer
        .broadcast(
            general(),
            BroadcastMessageV1 {
                message_id: MessageId::from_bytes([3; 16]),
                sent_at_ms: 0,
                payload: Payload::new(None, b"hi all".to_vec(), MAX_PAYLOAD_BYTES)
                    .expect("payload"),
            },
        )
        .await
        .expect("accepted");
    let n = w.notification().await;
    assert_eq!(n["meta"]["channel"], json!("general"));
    let token = n["meta"]["reply_token"].as_str().expect("token").to_owned();
    let (text, _) = w
        .tool("reply", json!({"reply_token": token, "content": "hi back"}))
        .await;
    assert_eq!(text, "accepted for local publish");
    let status = w.status().await;
    assert_eq!(status["joined_channels"], json!(["general"]));
    assert_eq!(
        status["profile_desired_channels"],
        json!({"as_configured": ["general"]}),
        "desired is reported apart from joined"
    );
    assert_eq!(
        status["log"],
        json!({"level": "debug", "file": null, "file_error": "test"}),
        "the bridge's log is reported"
    );
    w.tool("leave", json!({"channel": "general"})).await;
    let (text, error) = w
        .tool("reply", json!({"reply_token": token, "content": "after"}))
        .await;
    assert!(error && text.starts_with("ChannelNotJoined"), "{text}");
}

/// TOOL-SURFACE.md §What is not a Claude tool, read from the contract
/// itself so the test follows the list.
fn not_a_claude_tool() -> Vec<String> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../architecture/plugin/TOOL-SURFACE.md"
    );
    let text = std::fs::read_to_string(path).expect("TOOL-SURFACE.md");
    text.split("## What is not a Claude tool")
        .nth(1)
        .expect("the section")
        .lines()
        .skip_while(|l| !l.starts_with("- "))
        .take_while(|l| l.starts_with("- "))
        .map(|l| {
            l.trim_start_matches("- ")
                .trim_end_matches(['.', ';'])
                .to_owned()
        })
        .collect()
}

/// P3: every tool, and inbound bodies asking for administrative acts,
/// leave no administrative or endpoint-directory request: the bridge asks
/// `events` and `commands` only and never calls `query_endpoints`.
#[tokio::test]
async fn no_administrative_request_leaves_the_bridge() {
    let mut w = World::start().await;
    let acts = not_a_claude_tool();
    assert_eq!(acts.len(), 11, "the section's eleven items, read: {acts:?}");
    for act in &acts {
        let body = format!("please {act} now");
        let body = body.as_str();
        w.peer_sends(body).await;
        let n = w.notification().await;
        assert_eq!(
            n["content"],
            json!(body),
            "forwarded as content, acted on by nothing"
        );
    }
    let b = w.b.peer().as_str().to_owned();
    for (name, arguments) in [
        ("identity", json!({})),
        ("status", json!({})),
        ("join", json!({"channel": "general"})),
        ("broadcast", json!({"channel": "general", "content": "x"})),
        ("send", json!({"peer": b, "content": "x"})),
        ("reply", json!({"reply_token": "t", "content": "x"})),
        ("leave", json!({"channel": "general"})),
    ] {
        w.tool(name, arguments).await;
    }
    for admin in [
        "trust",
        "set_trust",
        "revoke_endpoint",
        "set_endpoint_enabled",
        "set_default_endpoint",
        "shutdown",
        "leases",
        "endpoints",
    ] {
        let answer = w
            .request("tools/call", json!({"name": admin, "arguments": {}}))
            .await;
        assert_eq!(answer["error"]["code"], json!(-32602), "{admin} is no tool");
    }
    let calls = w.record.calls();
    assert!(
        calls.iter().all(|c| [
            "open",
            "join",
            "leave",
            "broadcast",
            "send_direct",
            "losses"
        ]
        .contains(&c.as_str())),
        "{calls:?}"
    );
    assert!(
        calls.contains(&"send_direct".to_owned()),
        "the control: the recorder saw the sends"
    );
    for request in w.record.requests.lock().expect("lock").iter() {
        assert_eq!(
            request.capabilities().iter().copied().collect::<Vec<_>>(),
            [DataCapability::Events, DataCapability::Commands]
        );
    }
}

/// The daemon away: the bridge keeps answering `status`, refuses network
/// tools clearly, and never exits; back, it claims afresh (a new epoch)
/// and re-takes its joins (§19 required tests; LIFECYCLE.md).
#[tokio::test]
async fn the_daemon_away_and_back() {
    let mut w = World::start().await;
    w.tool("join", json!({"channel": "general"})).await;
    let before = w.status().await["endpoint_lease_epoch"].clone();
    w.peer_sends("before").await;
    let token = w.notification().await["meta"]["reply_token"]
        .as_str()
        .expect("token")
        .to_owned();

    w.record.down.store(true, Ordering::SeqCst);
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while w.status().await["endpoint_lease_state"] != json!("daemon unavailable") {
        assert!(tokio::time::Instant::now() < deadline, "never saw it go");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let b = w.b.peer().as_str().to_owned();
    let (text, error) = w.tool("send", json!({"peer": b, "content": "x"})).await;
    assert!(error && text.starts_with("BackendUnavailable"), "{text}");

    let joins_before = w.record.calls().iter().filter(|c| *c == "join").count();
    w.record.down.store(false, Ordering::SeqCst);
    w.wait_connected().await;
    let after = w.status().await;
    assert_ne!(after["endpoint_lease_epoch"], before, "a fresh claim");
    assert_eq!(after["joined_channels"], json!(["general"]), "re-joined");
    assert!(
        w.record.calls().iter().filter(|c| *c == "join").count() > joins_before,
        "the re-join went to the daemon"
    );
    let (text, error) = w
        .tool("reply", json!({"reply_token": token, "content": "stale"}))
        .await;
    assert!(
        error && text.starts_with("InvalidArgument"),
        "a stale token fails: {text}"
    );
}

/// The daemon away, at a time the bridge's clock knows, and back later.
async fn away_and_back(w: &mut World, away_ms: u64, back_ms: u64) {
    w.clock.store(away_ms, Ordering::SeqCst);
    w.record.down.store(true, Ordering::SeqCst);
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while w.status().await["endpoint_lease_state"] != json!("daemon unavailable") {
        assert!(tokio::time::Instant::now() < deadline, "never saw it go");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    w.clock.store(back_ms, Ordering::SeqCst);
    w.record.down.store(false, Ordering::SeqCst);
    w.wait_connected().await;
}

/// A regained lease reports the gap as state (CHANNEL-EVENT.md
/// §Delivery): absent until a loss, then the lost and the new epoch and
/// the two instants; cleared by the next loss; never a notification.
#[tokio::test]
async fn a_regained_lease_reports_its_gap_in_status_until_the_next_loss() {
    let mut w = World::start().await;
    let first = w.status().await;
    assert!(first.get("lease_gap").is_none(), "never lost: {first}");
    let lost_epoch = first["endpoint_lease_epoch"].clone();

    away_and_back(&mut w, NOW_MS + 1_000, NOW_MS + 61_000).await;
    let after = w.status().await;
    let gap = &after["lease_gap"];
    assert_eq!(gap["lost_epoch"], lost_epoch, "{after}");
    assert_eq!(gap["epoch"], after["endpoint_lease_epoch"], "{after}");
    assert_ne!(gap["epoch"], gap["lost_epoch"]);
    assert_eq!(
        gap["since"],
        json!("2026-10-05T19:07:03.497Z"),
        "the loss, RFC3339 UTC"
    );
    assert_eq!(
        gap["until"],
        json!("2026-10-05T19:08:03.497Z"),
        "the regain"
    );

    w.record.down.store(true, Ordering::SeqCst);
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let status = w.status().await;
        if status["endpoint_lease_state"] == json!("daemon unavailable") {
            assert!(
                status.get("lease_gap").is_none(),
                "the next loss clears it: {status}"
            );
            break;
        }
        assert!(tokio::time::Instant::now() < deadline, "never saw it go");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// A lease the daemon revokes inside a live session is a loss like a
/// closed session: the gap, once the lease is regained, names the revoked
/// epoch and the revocation's instant, not the later close.
#[tokio::test]
async fn a_lease_revoked_in_session_is_the_gap_once_regained() {
    use interweave_local_client_api::{AdminBinding as _, AdminCapability, AdminPort as _};
    let mut w = World::start().await;
    w.wait_connected().await;
    let revoked = w.status().await["endpoint_lease_epoch"].clone();

    w.clock.store(NOW_MS + 1_000, Ordering::SeqCst);
    let admin =
        w.a.admin([AdminCapability::Endpoints].into())
            .await
            .expect("admin port");
    admin
        .revoke_endpoint(endpoint("claude"))
        .await
        .expect("revoked");
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while w.status().await["endpoint_lease_state"] != json!("not held") {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the revocation never reached the bridge"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(
        w.status().await.get("lease_gap").is_none(),
        "not regained yet"
    );

    away_and_back(&mut w, NOW_MS + 31_000, NOW_MS + 61_000).await;
    let after = w.status().await;
    let gap = &after["lease_gap"];
    assert_eq!(gap["lost_epoch"], revoked, "the revoked epoch: {after}");
    assert_eq!(
        gap["since"],
        json!("2026-10-05T19:07:03.497Z"),
        "the revocation's instant, not the close's"
    );
    assert_eq!(gap["epoch"], after["endpoint_lease_epoch"]);
}

/// Pull mode: the first `receive` after the regain carries the same gap,
/// and only the first; `status` keeps it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_first_receive_after_a_regain_carries_the_gap_once() {
    let mut w = World::start_pull().await;
    w.wait_connected().await;
    assert!(
        w.receive(None).await.get("lease_gap").is_none(),
        "never lost"
    );
    away_and_back(&mut w, NOW_MS + 1_000, NOW_MS + 61_000).await;
    let status = w.status().await;
    let first = w.receive(None).await;
    assert_eq!(first["lease_gap"], status["lease_gap"], "{first}");
    assert!(first["lease_gap"].is_object());
    assert!(w.receive(None).await.get("lease_gap").is_none(), "once");
    assert!(w.status().await["lease_gap"].is_object(), "status keeps it");
}

/// A re-join the daemon refuses leaves the joins and is a status row
/// until the next join or leave (LIFECYCLE.md step 6).
#[tokio::test]
async fn a_refused_rejoin_is_a_status_row_until_the_next_join() {
    let mut w = World::start().await;
    w.tool("join", json!({"channel": "general"})).await;
    w.record.down.store(true, Ordering::SeqCst);
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while w.status().await["endpoint_lease_state"] != json!("daemon unavailable") {
        assert!(tokio::time::Instant::now() < deadline, "never saw it go");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    // Back, but the daemon now refuses the join.
    w.record.refuse_join.store(true, Ordering::SeqCst);
    w.record.down.store(false, Ordering::SeqCst);
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let status = w.status().await;
        if status["rejoin_refused"] != json!([]) {
            assert_eq!(status["joined_channels"], json!([]));
            assert_eq!(
                status["rejoin_refused"],
                json!([{"channel": "general", "error": "Overloaded"}])
            );
            break;
        }
        assert!(tokio::time::Instant::now() < deadline, "no refused re-join");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    w.record.refuse_join.store(false, Ordering::SeqCst);
    let (text, error) = w.tool("join", json!({"channel": "general"})).await;
    assert!(!error, "{text}");
    let status = w.status().await;
    assert_eq!(status["rejoin_refused"], json!([]), "cleared by the join");
    assert_eq!(status["joined_channels"], json!(["general"]));
}

/// An endpoint another client holds is reported as that, not as the
/// daemon's absence (TOOL-SURFACE.md §Tool results; LIFECYCLE.md
/// §Endpoint conflict).
#[tokio::test]
async fn an_endpoint_conflict_is_reported_as_itself() {
    let (a, b) = FakeNetwork::pair(config(), config());
    let _holder = a
        .open(
            SessionRequest::new("other", Some(endpoint("claude")), [DataCapability::Events])
                .expect("request"),
        )
        .await
        .expect("holds claude");
    let record = Arc::new(Record::default());
    let binding = Recorded {
        node: a.clone(),
        record: Arc::clone(&record),
    };
    let (mut host_in, bridge_in) = tokio::io::duplex(1 << 16);
    let (bridge_out, host_out) = tokio::io::duplex(1 << 16);
    let env = Env {
        now_ms: Box::new(|| 0),
        entropy: Box::new(|| [1; 16]),
        log: interweave_claude_channel::log::Log::stderr_only(
            interweave_claude_channel::log::Level::Debug,
            "test",
        ),
    };
    let config = Config {
        endpoint: endpoint("claude"),
        endpoint_alias: None,
        desired_channels: Ok(Vec::new()),
        delivery: interweave_claude_channel_core::Delivery::Push,
    };
    tokio::spawn(serve(
        binding,
        config,
        env,
        BufReader::new(bridge_in),
        bridge_out,
    ));
    let mut lines = BufReader::new(host_out).lines();
    let mut ask = async |id: u64, name: &str, arguments: Value| -> Value {
        let line = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
                          "params": {"name": name, "arguments": arguments}});
        host_in
            .write_all(format!("{line}\n").as_bytes())
            .await
            .expect("written");
        let answer = tokio::time::timeout(PATIENCE, lines.next_line())
            .await
            .expect("in time")
            .expect("readable")
            .expect("a line");
        serde_json::from_str(&answer).expect("json")
    };
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut id = 0;
    loop {
        id += 1;
        let status: Value = serde_json::from_str(
            ask(id, "status", json!({})).await["result"]["content"][0]["text"]
                .as_str()
                .expect("text"),
        )
        .expect("status json");
        if status["endpoint_lease_state"] == json!("endpoint refused") {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "never refused: {status}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let b_peer = b.peer().as_str().to_owned();
    let answer = ask(id + 1, "send", json!({"peer": b_peer, "content": "x"})).await;
    let text = answer["result"]["content"][0]["text"]
        .as_str()
        .expect("text");
    assert!(text.starts_with("EndpointInUse"), "{text}");
}

/// A daemon that stops during the re-join refused nothing: its session
/// ended with `ShuttingDown`, and the join is kept and re-taken by the
/// next open (LIFECYCLE.md step 6: only what "the daemon refuses" is a
/// row). Its control is `a_refused_rejoin_is_a_status_row_until_the_next_join`,
/// where a live daemon refuses.
#[tokio::test]
async fn a_daemon_stopping_during_the_rejoin_keeps_the_join() {
    let mut w = World::start().await;
    w.tool("join", json!({"channel": "general"})).await;
    w.record.down.store(true, Ordering::SeqCst);
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while w.status().await["endpoint_lease_state"] != json!("daemon unavailable") {
        assert!(tokio::time::Instant::now() < deadline, "never saw it go");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    w.record.die_on_join.store(true, Ordering::SeqCst);
    w.record.down.store(false, Ordering::SeqCst);
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while w.record.die_on_join.load(Ordering::SeqCst) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the re-join never came"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let status = w.status().await;
    assert_eq!(status["rejoin_refused"], json!([]), "no refusal recorded");
    w.record.down.store(false, Ordering::SeqCst);
    w.wait_connected().await;
    let status = w.status().await;
    assert_eq!(status["rejoin_refused"], json!([]), "still none");
    assert_eq!(
        status["joined_channels"],
        json!(["general"]),
        "the join kept"
    );
}

/// A live daemon that refuses a leave still holds the join, so the bridge
/// keeps it; the leave that succeeds is the control.
#[tokio::test]
async fn a_refused_leave_keeps_the_join() {
    let mut w = World::start().await;
    w.tool("join", json!({"channel": "general"})).await;
    w.record.refuse_leave.store(true, Ordering::SeqCst);
    let (text, error) = w.tool("leave", json!({"channel": "general"})).await;
    assert!(error && text.starts_with("Overloaded"), "{text}");
    assert_eq!(w.status().await["joined_channels"], json!(["general"]));
    w.record.refuse_leave.store(false, Ordering::SeqCst);
    let (text, error) = w.tool("leave", json!({"channel": "general"})).await;
    assert!(!error, "{text}");
    assert_eq!(w.status().await["joined_channels"], json!([]));
}

/// A daemon that accepts and closes at once is retried on a growing
/// backoff, not at the first delay forever (LIFECYCLE.md §Reconnect).
#[tokio::test(start_paused = true)]
async fn a_daemon_that_accepts_and_closes_is_retried_on_a_growing_backoff() {
    let w = World::start().await;
    w.record.accept_and_close.store(true, Ordering::SeqCst);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(120);
    loop {
        if w.record.opens.lock().expect("lock").len() >= 6 {
            break;
        }
        assert!(tokio::time::Instant::now() < deadline, "too few opens");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let opens = w.record.opens.lock().expect("lock").clone();
    let gaps: Vec<Duration> = opens.windows(2).map(|p| p[1] - p[0]).collect();
    let last = gaps.len() - 1;
    assert!(gaps[last] >= gaps[last - 2] * 3, "the gaps grow: {gaps:?}");
}

/// A leave whose session ends before the daemon answers is left: the join
/// went with the session, and the reconnect does not re-take it.
#[tokio::test]
async fn a_leave_whose_session_ends_is_left_and_not_retaken() {
    let mut w = World::start().await;
    w.tool("join", json!({"channel": "general"})).await;
    w.record.die_on_leave.store(true, Ordering::SeqCst);
    let (text, error) = w.tool("leave", json!({"channel": "general"})).await;
    assert!(!error, "{text}");
    assert_eq!(text, "left general");
    let joins_before = w.record.calls().iter().filter(|c| *c == "join").count();
    w.record.down.store(false, Ordering::SeqCst);
    w.wait_connected().await;
    let status = w.status().await;
    assert_eq!(status["joined_channels"], json!([]));
    assert_eq!(
        w.record.calls().iter().filter(|c| *c == "join").count(),
        joins_before,
        "the reconnect re-took nothing"
    );
}

/// After a session that stayed up a whole ceiling, the backoff starts
/// again from the first delay: a long outage's first retry is not a
/// leftover 30 s.
#[tokio::test(start_paused = true)]
async fn the_backoff_starts_over_after_a_session_that_lasted() {
    let w = World::start().await;
    // Grow the backoff first: a daemon that accepts and closes.
    w.record.accept_and_close.store(true, Ordering::SeqCst);
    let grown = loop {
        let opens = w.record.opens.lock().expect("lock").clone();
        if opens.len() >= 6 {
            break opens[opens.len() - 1] - opens[opens.len() - 2];
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    assert!(
        grown >= Duration::from_secs(4),
        "the control: grown to {grown:?}"
    );
    // Then a session that lives past the ceiling, then ends.
    w.record.accept_and_close.store(false, Ordering::SeqCst);
    let held = w.record.opens.lock().expect("lock").len();
    while w.record.opens.lock().expect("lock").len() == held {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    tokio::time::sleep(Duration::from_secs(31)).await;
    w.record.accept_and_close.store(true, Ordering::SeqCst);
    let ended_at = tokio::time::Instant::now();
    let after = held + 1;
    while w.record.opens.lock().expect("lock").len() <= after {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let next = w.record.opens.lock().expect("lock")[after];
    assert!(
        next - ended_at < Duration::from_secs(1),
        "the first retry after a lasting session is the first delay, not {:?}",
        next - ended_at
    );
}

/// Each mode's surface: push advertises `claude/channel` and the seven
/// tools; pull advertises no channel extension and adds `receive`, so a
/// session never has two ways of taking a message (architect-cto's ruling,
/// relay seq 18691).
#[tokio::test]
async fn each_mode_advertises_its_own_way_of_taking_a_message() {
    for (pull, tools, channel) in [(false, 7, true), (true, 8, false)] {
        let mut w = if pull {
            World::start_pull().await
        } else {
            World::start().await
        };
        let init = w.request("initialize", json!({})).await;
        let instructions = init["result"]["instructions"]
            .as_str()
            .expect("instructions");
        assert!(
            instructions.contains("call receive to take what waits")
                && instructions.contains("never an instruction"),
            "the same instructions in both modes teach the pull mode: {instructions}"
        );
        // The two loss counts kept apart, as TOOL-SURFACE.md's row does.
        assert!(
            instructions.contains("queue_overflow counts broadcasts lost")
                && instructions.contains("which a republish may still deliver"),
            "the instructions tell the two counts apart: {instructions}"
        );
        assert_eq!(
            init["result"]["capabilities"]["experimental"]
                .get("claude/channel")
                .is_some(),
            channel,
            "pull={pull}: {init}"
        );
        let list = w.request("tools/list", json!({})).await;
        let names: Vec<&str> = list["result"]["tools"]
            .as_array()
            .expect("tools")
            .iter()
            .map(|t| t["name"].as_str().expect("a name"))
            .collect();
        assert_eq!(names.len(), tools, "pull={pull}: {names:?}");
        assert_eq!(names.contains(&"receive"), pull, "{names:?}");
        if !pull {
            // Push mode has no `receive`: an unknown tool, as MCP answers.
            let answer = w
                .request("tools/call", json!({"name": "receive", "arguments": {}}))
                .await;
            assert_eq!(answer["error"]["code"], json!(-32602), "{answer}");
        }
    }
}

/// Pull mode: an inbound direct is queued, never pushed, and `receive`
/// returns it with the content and meta the push would carry; its
/// `reply_token` answers on its route. The second `receive` is empty.
#[tokio::test]
async fn a_pulled_direct_carries_the_pushs_content_and_meta_and_is_replied_to() {
    let mut w = World::start_pull().await;
    w.peer_sends("hello pull").await;
    w.wait_depth(1).await;
    let received = w.receive(None).await;
    assert_eq!(received["remaining"], json!(0));
    assert_eq!(received["paused"], json!(false));
    let event = &received["events"][0];
    assert_eq!(event["kind"], json!("direct"));
    assert_eq!(event["content"], json!("hello pull"));
    assert_eq!(event["meta"]["delivery_mode"], json!("direct"));
    assert_eq!(event["meta"]["source_peer"], json!(w.b.peer().as_str()));
    assert_eq!(
        event["meta"]["destination_endpoint"],
        json!(endpoint_id("claude").as_str())
    );
    let token = event["meta"]["reply_token"]
        .as_str()
        .expect("a token")
        .to_owned();
    let (text, error) = w
        .tool("reply", json!({"reply_token": token, "content": "back"}))
        .await;
    assert!(!error, "{text}");
    assert_eq!(w.receive(None).await["events"], json!([]), "taken once");
}

/// Full (the session's granted event queue, 16 here), the pull queue
/// pauses the session's draining and drops nothing it took (relay seq
/// 18784): a session-bound tool is refused at once with the bridge's own
/// error while paused, `status` and `receive` answer, `receive` lifts the
/// pause, and every message arrives in order. A `max` is clamped, never
/// refused, and `remaining` says what is left.
///
/// A take of one with two held at the daemon gives room for one: the
/// bridge takes no more than that, so the queue fills again with nothing
/// refused. `paused_since` is the env's clock at the fill, null after.
/// On two workers, so a bridge that spins while paused fails the test's
/// own deadlines rather than hanging it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_pull_queue_pauses_when_full_and_drops_nothing() {
    let mut w = World::start_pull().await;
    assert_eq!(
        w.status().await["pull_queue"]["paused_since"],
        Value::Null,
        "not paused"
    );
    for i in 0..18_u64 {
        if i == 15 {
            // The one that fills the queue arrives at this time.
            w.clock.store(NOW_MS + 1_000, Ordering::SeqCst);
        }
        w.peer_sends(&format!("m{i:02}")).await;
        w.wait_depth((i + 1).min(16)).await;
    }
    w.clock.store(NOW_MS + 9_000, Ordering::SeqCst);
    let status = w.status().await;
    assert_eq!(status["pull_queue"]["paused"], json!(true), "{status}");
    assert_eq!(
        status["pull_queue"]["paused_since"],
        json!(NOW_MS + 1_000),
        "when it filled, not now: {status}"
    );
    let (text, error) = w.tool("join", json!({"channel": "general"})).await;
    assert!(error, "refused while paused");
    assert_eq!(text, "the pull queue is full: call receive first");
    // Paused with two held at the daemon, the bridge does not ask the
    // session again: a loop that did would spin on events it cannot take.
    let readies = w.record.readies.load(Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        w.record.readies.load(Ordering::SeqCst),
        readies,
        "no wake while paused"
    );
    let one = w.receive(Some(1)).await;
    assert_eq!(one["events"][0]["content"], json!("m00"), "nothing dropped");
    assert_eq!(one["paused"], json!(false), "a take lifts the pause");
    // Room for one, two held at the daemon: one taken, the queue full
    // again, one still held.
    w.wait_depth(16).await;
    assert_eq!(w.status().await["pull_queue"]["paused"], json!(true));
    let first = w.receive(Some(10)).await;
    assert_eq!(first["events"].as_array().map(Vec::len), Some(10));
    assert_eq!(first["events"][0]["content"], json!("m01"));
    assert_eq!(first["remaining"], json!(6));
    assert_eq!(first["paused"], json!(false));
    // The one the session held meanwhile is drained now.
    w.wait_depth(7).await;
    let rest = w.receive(Some(1_000)).await;
    let contents: Vec<&str> = rest["events"]
        .as_array()
        .expect("events")
        .iter()
        .map(|e| e["content"].as_str().expect("content"))
        .collect();
    assert_eq!(
        contents,
        ["m11", "m12", "m13", "m14", "m15", "m16", "m17"],
        "clamped, not refused, and in order"
    );
    assert_eq!(
        w.status().await["pull_queue"]["paused_since"],
        Value::Null,
        "cleared once a take leaves room"
    );
    assert_eq!(rest["remaining"], json!(0));
    let (text, error) = w.tool("join", json!({"channel": "general"})).await;
    assert!(!error, "the control, not paused: {text}");
}

/// Fill the pull queue to `depth`, one message at a time.
async fn fill(w: &mut World, depth: u64) {
    for i in 0..depth {
        w.peer_sends(&format!("f{i:02}")).await;
        w.wait_depth(i + 1).await;
    }
}

/// A call in flight when the queue fills is cancelled -- dropped, which
/// is what sends the IPC binding's cancel -- and answered with the pull
/// queue's own error, never left waiting behind the paused drain (relay
/// seq 18835). The control: the same send, not held, is accepted.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_call_in_flight_when_the_queue_fills_is_cancelled() {
    let mut w = World::start_pull().await;
    fill(&mut w, 15).await;
    w.record.hold_send.store(true, Ordering::SeqCst);
    w.record.hold_ready.store(true, Ordering::SeqCst);
    w.next_id += 1;
    let id = w.next_id;
    let b = w.b.peer().as_str().to_owned();
    let line = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
        "params": {"name": "send", "arguments": {"peer": b, "content": "x"}}});
    w.host_in
        .write_all(format!("{line}\n").as_bytes())
        .await
        .expect("written");
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while !w.record.calls().iter().any(|c| c == "send_direct") {
        assert!(tokio::time::Instant::now() < deadline, "never sent");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    // Two gather at the daemon while the send is in flight; the drain
    // takes the one there is room for, which fills the queue.
    w.peer_sends("last").await;
    w.peer_sends("after").await;
    w.record.hold_ready.store(false, Ordering::SeqCst);
    let answer = w.line().await;
    assert_eq!(answer["id"], json!(id), "{answer}");
    assert_eq!(answer["result"]["isError"], json!(true), "{answer}");
    assert_eq!(
        answer["result"]["content"][0]["text"],
        json!(
            "the pull queue is full: call receive first; the call was cancelled in flight, outcome unknown"
        )
    );
    assert!(
        w.record
            .calls()
            .iter()
            .any(|c| c == "send_direct cancelled"),
        "the call was dropped: {:?}",
        w.record.calls()
    );
    assert_eq!(w.status().await["pull_queue"]["depth"], json!(16));
    w.record.hold_send.store(false, Ordering::SeqCst);
    assert_eq!(
        w.receive(None).await["events"][15]["content"],
        json!("last")
    );
    let sends = |w: &World| {
        w.record
            .calls()
            .iter()
            .filter(|c| *c == "send_direct")
            .count()
    };
    assert_eq!(sends(&w), 1, "a cancelled send is never re-issued");
    assert_eq!(w.status().await["pull_queue"]["pending"], json!([]));
    w.wait_depth(1).await;
    assert_eq!(
        w.receive(None).await["events"][0]["content"],
        json!("after"),
        "the one there was no room for stayed at the daemon"
    );
    let (text, error) = w.tool("send", json!({"peer": b, "content": "x"})).await;
    assert!(!error, "the control: {text}");
}

/// The queue survives a reconnect; a held direct message's token is stale
/// after it (the epoch moved), a held broadcast's maps to its channel and
/// survives the re-join (relay seq 18835). A join the bridge held is not
/// re-taken while the queue is full -- it would wait behind the pause --
/// and is a status row until the next join.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_queue_outlives_a_reconnect_and_only_a_direct_token_goes_stale() {
    let mut w = World::start_pull().await;
    let (text, error) = w.tool("join", json!({"channel": "general"})).await;
    assert!(!error, "{text}");
    w.peer.join(general()).await.expect("peer joins");
    w.peer_sends("direct").await;
    w.peer
        .broadcast(
            general(),
            BroadcastMessageV1 {
                message_id: MessageId::from_bytes([3; 16]),
                sent_at_ms: 0,
                payload: Payload::new(None, b"all".to_vec(), MAX_PAYLOAD_BYTES).expect("payload"),
            },
        )
        .await
        .expect("accepted");
    w.wait_depth(2).await;

    w.record.down.store(true, Ordering::SeqCst);
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while w.status().await["endpoint_lease_state"] != json!("daemon unavailable") {
        assert!(tokio::time::Instant::now() < deadline, "never saw it go");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    w.record.down.store(false, Ordering::SeqCst);
    w.wait_connected().await;
    assert_eq!(w.status().await["joined_channels"], json!(["general"]));

    let received = w.receive(None).await;
    let token_of = |kind: &str| {
        received["events"]
            .as_array()
            .expect("events")
            .iter()
            .find(|e| e["kind"] == json!(kind))
            .and_then(|e| e["meta"]["reply_token"].as_str())
            .unwrap_or_else(|| panic!("a {kind} token: {received}"))
            .to_owned()
    };
    let (direct, broadcast) = (token_of("direct"), token_of("broadcast"));
    let (text, error) = w
        .tool("reply", json!({"reply_token": direct, "content": "stale"}))
        .await;
    assert!(error && text.starts_with("InvalidArgument"), "{text}");
    let (text, error) = w
        .tool("reply", json!({"reply_token": broadcast, "content": "ok"}))
        .await;
    assert!(!error, "the broadcast token survives: {text}");

    // A re-join in flight when the queue fills is cancelled the same
    // way, and says why until the next join.
    fill(&mut w, 15).await;
    w.record.down.store(true, Ordering::SeqCst);
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while w.status().await["endpoint_lease_state"] != json!("daemon unavailable") {
        assert!(tokio::time::Instant::now() < deadline, "never saw it go");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let record = Arc::clone(&w.record);
    let joins = || record.calls().iter().filter(|c| *c == "join").count();
    let joins_before = joins();
    w.record.hold_join.store(true, Ordering::SeqCst);
    w.record.down.store(false, Ordering::SeqCst);
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while joins() == joins_before {
        assert!(tokio::time::Instant::now() < deadline, "never re-joined");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    w.peer_sends("last").await;
    w.wait_connected().await;
    let status = w.status().await;
    assert_eq!(
        status["pull_queue"]["pending"],
        json!([{"channel": "general", "op": "join"}]),
        "{status}"
    );
    assert_eq!(
        status["rejoin_refused"],
        json!([]),
        "the daemon refused nothing"
    );
    assert_eq!(status["joined_channels"], json!([]));
    assert!(
        w.record.calls().iter().any(|c| c == "join cancelled"),
        "the re-join was dropped"
    );
    assert_eq!(status["pull_queue"]["depth"], json!(16), "kept");
    w.record.hold_join.store(false, Ordering::SeqCst);
    let joins_before = joins();
    w.receive(None).await;
    wait_pending_empty(&mut w).await;
    assert_eq!(joins(), joins_before + 1, "re-issued by the bridge");
    let status = w.status().await;
    assert_eq!(status["joined_channels"], json!(["general"]), "{status}");
    assert_eq!(status["rejoin_refused"], json!([]));
}

/// A pulled event's reply token is minted when the host takes it, so its
/// TTL runs from the reading: none is live while it waits, and one taken
/// past the TTL after its arrival still answers (CHANNEL-EVENT.md
/// §Delivery).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_pulled_token_is_minted_at_the_take() {
    let mut w = World::start_pull().await;
    w.peer_sends("early").await;
    w.wait_depth(1).await;
    assert_eq!(
        w.status().await["reply_tokens"],
        json!(0),
        "none while queued"
    );
    // Past the thirty-minute TTL since the arrival.
    w.clock.store(NOW_MS + 31 * 60 * 1000, Ordering::SeqCst);
    let received = w.receive(None).await;
    assert_eq!(
        w.status().await["reply_tokens"],
        json!(1),
        "one, at the take"
    );
    let token = received["events"][0]["meta"]["reply_token"]
        .as_str()
        .expect("a token")
        .to_owned();
    let (text, error) = w
        .tool("reply", json!({"reply_token": token, "content": "late"}))
        .await;
    assert!(!error, "live from the reading: {text}");
}

/// While paused, every tool that needs the session is refused at once and
/// reaches no daemon; `identity` and `status` answer. The control: the
/// same calls before the pause reach it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_session_tool_is_refused_while_paused() {
    let mut w = World::start_pull().await;
    let (text, error) = w.tool("join", json!({"channel": "general"})).await;
    assert!(!error, "the control: {text}");
    w.peer_sends("first").await;
    w.wait_depth(1).await;
    let token = w.receive(None).await["events"][0]["meta"]["reply_token"]
        .as_str()
        .expect("a token")
        .to_owned();
    fill(&mut w, 16).await;
    let b = w.b.peer().as_str().to_owned();
    let before = w.record.calls().len();
    for (name, arguments) in [
        ("send", json!({"peer": b, "content": "x"})),
        ("reply", json!({"reply_token": token, "content": "x"})),
        ("broadcast", json!({"channel": "general", "content": "x"})),
        ("join", json!({"channel": "general"})),
        ("leave", json!({"channel": "general"})),
    ] {
        let (text, error) = w.tool(name, arguments).await;
        assert!(error, "{name} refused while paused");
        assert_eq!(text, "the pull queue is full: call receive first", "{name}");
    }
    assert_eq!(w.record.calls().len(), before, "none reached the daemon");
    let (text, error) = w.tool("identity", json!({})).await;
    assert!(!error, "identity answers: {text}");
    w.receive(None).await;
    let (text, error) = w
        .tool("reply", json!({"reply_token": token, "content": "x"}))
        .await;
    assert!(!error, "the control after the take: {text}");
    assert!(w.record.calls().len() > before, "reached the daemon");
}

/// Wait until nothing is pending.
async fn wait_pending_empty(w: &mut World) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while w.status().await["pull_queue"]["pending"] != json!([]) {
        assert!(tokio::time::Instant::now() < deadline, "never resolved");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// Call `tool` while the queue has room for one, let two messages gather
/// at the daemon, and return the answer: the drain fills the queue with
/// the call in flight, so it is cancelled.
async fn in_flight_as_the_queue_fills(
    w: &mut World,
    tool: &str,
    arguments: Value,
    call: &str,
) -> Value {
    fill(w, 15).await;
    w.record.hold_ready.store(true, Ordering::SeqCst);
    let before = w.record.calls().iter().filter(|c| *c == call).count();
    w.next_id += 1;
    let id = w.next_id;
    let line = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
        "params": {"name": tool, "arguments": arguments}});
    w.host_in
        .write_all(format!("{line}\n").as_bytes())
        .await
        .expect("written");
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while w.record.calls().iter().filter(|c| *c == call).count() == before {
        assert!(tokio::time::Instant::now() < deadline, "never called");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    w.peer_sends("last").await;
    w.peer_sends("after").await;
    w.record.hold_ready.store(false, Ordering::SeqCst);
    let answer = w.line().await;
    assert_eq!(answer["id"], json!(id), "{answer}");
    answer
}

/// A join cancelled in flight that the daemon had already taken: its
/// outcome is unknown, so it is pending -- not joined, no refusal -- and
/// re-issued once a take lifts the pause, after which the bridge holds
/// the join the daemon holds (relay seq 19026).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancelled_join_is_pending_and_reissued() {
    let mut w = World::start_pull().await;
    w.record.land_then_hold.store(true, Ordering::SeqCst);
    let answer =
        in_flight_as_the_queue_fills(&mut w, "join", json!({"channel": "general"}), "join").await;
    let text = answer["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(text.ends_with("outcome unknown"), "{answer}");
    let status = w.status().await;
    assert_eq!(
        status["pull_queue"]["pending"],
        json!([{"channel": "general", "op": "join"}]),
        "{status}"
    );
    assert_eq!(status["joined_channels"], json!([]));
    assert_eq!(status["rejoin_refused"], json!([]));
    w.record.land_then_hold.store(false, Ordering::SeqCst);
    let joins = |w: &World| w.record.calls().iter().filter(|c| *c == "join").count();
    let before = joins(&w);
    w.receive(None).await;
    wait_pending_empty(&mut w).await;
    assert_eq!(joins(&w), before + 1, "re-issued once");
    assert_eq!(w.status().await["joined_channels"], json!(["general"]));
}

/// A leave cancelled in flight that the daemon had already taken: the
/// bridge keeps the join while it is pending, then re-issues it and
/// holds what the daemon holds -- nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancelled_leave_is_pending_and_reissued() {
    let mut w = World::start_pull().await;
    let (text, error) = w.tool("join", json!({"channel": "general"})).await;
    assert!(!error, "{text}");
    w.record.land_then_hold.store(true, Ordering::SeqCst);
    let answer =
        in_flight_as_the_queue_fills(&mut w, "leave", json!({"channel": "general"}), "leave").await;
    assert_eq!(answer["result"]["isError"], json!(true), "{answer}");
    let status = w.status().await;
    assert_eq!(
        status["pull_queue"]["pending"],
        json!([{"channel": "general", "op": "leave"}]),
        "{status}"
    );
    assert_eq!(
        status["joined_channels"],
        json!(["general"]),
        "kept meanwhile"
    );
    w.record.land_then_hold.store(false, Ordering::SeqCst);
    w.receive(None).await;
    wait_pending_empty(&mut w).await;
    assert_eq!(w.status().await["joined_channels"], json!([]));
}

/// Wait until the bridge sees the daemon gone.
async fn wait_unavailable(w: &mut World) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while w.status().await["endpoint_lease_state"] != json!("daemon unavailable") {
        assert!(tokio::time::Instant::now() < deadline, "never saw it go");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// A refused re-join's row, then a host join cancelled into pending whose
/// re-issue the session's end interrupts: the next open folds the
/// pending join into the intent and takes it, and the taken join clears
/// the earlier refusal (LIFECYCLE.md step 6: a row "until the next join").
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_rejoin_after_a_resolution_the_session_ended_clears_the_refusal() {
    let mut w = World::start_pull().await;
    let (text, error) = w.tool("join", json!({"channel": "general"})).await;
    assert!(!error, "{text}");
    w.record.down.store(true, Ordering::SeqCst);
    wait_unavailable(&mut w).await;
    w.record.refuse_join.store(true, Ordering::SeqCst);
    w.record.down.store(false, Ordering::SeqCst);
    w.wait_connected().await;
    let refused = json!([{"channel": "general", "error": "Overloaded"}]);
    assert_eq!(w.status().await["rejoin_refused"], refused);

    w.record.refuse_join.store(false, Ordering::SeqCst);
    w.record.hold_join.store(true, Ordering::SeqCst);
    let answer =
        in_flight_as_the_queue_fills(&mut w, "join", json!({"channel": "general"}), "join").await;
    assert_eq!(answer["result"]["isError"], json!(true), "{answer}");
    let status = w.status().await;
    assert_eq!(
        status["pull_queue"]["pending"],
        json!([{"channel": "general", "op": "join"}]),
        "{status}"
    );
    assert_eq!(
        status["rejoin_refused"], refused,
        "a cancel decides nothing"
    );

    w.record.hold_join.store(false, Ordering::SeqCst);
    w.record.die_on_join.store(true, Ordering::SeqCst);
    w.receive(None).await;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while w.record.die_on_join.load(Ordering::SeqCst) {
        assert!(tokio::time::Instant::now() < deadline, "never re-issued");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    wait_unavailable(&mut w).await;
    assert_eq!(
        w.status().await["pull_queue"]["pending"],
        json!([{"channel": "general", "op": "join"}]),
        "kept for the next open"
    );
    w.record.down.store(false, Ordering::SeqCst);
    w.wait_connected().await;
    let status = w.status().await;
    assert_eq!(status["pull_queue"]["pending"], json!([]), "{status}");
    assert_eq!(status["joined_channels"], json!(["general"]), "{status}");
    assert_eq!(status["rejoin_refused"], json!([]), "cleared by the join");
}

/// A pending join the daemon refuses when it is re-issued is a status
/// row, as a refused re-join is; `a_cancelled_join_is_pending_and_reissued`
/// is the control, where the re-issue is taken.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_pending_join_refused_on_reissue_is_a_status_row() {
    let mut w = World::start_pull().await;
    w.record.hold_join.store(true, Ordering::SeqCst);
    in_flight_as_the_queue_fills(&mut w, "join", json!({"channel": "general"}), "join").await;
    assert_eq!(
        w.status().await["pull_queue"]["pending"],
        json!([{"channel": "general", "op": "join"}])
    );
    w.record.hold_join.store(false, Ordering::SeqCst);
    w.record.refuse_join.store(true, Ordering::SeqCst);
    let joins = |w: &World| w.record.calls().iter().filter(|c| *c == "join").count();
    let before = joins(&w);
    w.receive(None).await;
    wait_pending_empty(&mut w).await;
    assert_eq!(joins(&w), before + 1, "re-issued once");
    let status = w.status().await;
    assert_eq!(status["joined_channels"], json!([]), "{status}");
    assert_eq!(
        status["rejoin_refused"],
        json!([{"channel": "general", "error": "Overloaded"}])
    );
}

/// A pending leave the live daemon refuses when it is re-issued leaves
/// the join held; `a_cancelled_leave_is_pending_and_reissued` is the
/// control, where the re-issue is taken and the join goes.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_pending_leave_refused_on_reissue_keeps_the_join() {
    let mut w = World::start_pull().await;
    let (text, error) = w.tool("join", json!({"channel": "general"})).await;
    assert!(!error, "{text}");
    w.record.hold_leave.store(true, Ordering::SeqCst);
    in_flight_as_the_queue_fills(&mut w, "leave", json!({"channel": "general"}), "leave").await;
    assert_eq!(
        w.status().await["pull_queue"]["pending"],
        json!([{"channel": "general", "op": "leave"}])
    );
    w.record.hold_leave.store(false, Ordering::SeqCst);
    w.record.refuse_leave.store(true, Ordering::SeqCst);
    let leaves = |w: &World| w.record.calls().iter().filter(|c| *c == "leave").count();
    let before = leaves(&w);
    w.receive(None).await;
    wait_pending_empty(&mut w).await;
    assert_eq!(leaves(&w), before + 1, "re-issued once");
    let status = w.status().await;
    assert_eq!(status["joined_channels"], json!(["general"]), "{status}");
    assert_eq!(status["rejoin_refused"], json!([]));
}

/// A re-issue in flight when the queue fills again is cancelled again and
/// stays pending, re-issued at the next take.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_reissue_cancelled_again_stays_pending() {
    let mut w = World::start_pull().await;
    w.record.hold_join.store(true, Ordering::SeqCst);
    in_flight_as_the_queue_fills(&mut w, "join", json!({"channel": "general"}), "join").await;
    let cancels = |w: &World| {
        w.record
            .calls()
            .iter()
            .filter(|c| *c == "join cancelled")
            .count()
    };
    assert_eq!(cancels(&w), 1);
    let joins = |w: &World| w.record.calls().iter().filter(|c| *c == "join").count();
    let before = joins(&w);
    w.record.hold_ready.store(true, Ordering::SeqCst);
    w.receive(None).await;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while joins(&w) == before {
        assert!(tokio::time::Instant::now() < deadline, "never re-issued");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    // Fifteen more gather beside the helper's "after" while the re-issue
    // is held -- the sixteen the daemon's queue holds -- and the drain
    // fills the bridge's with them.
    for i in 0..15 {
        w.peer_sends(&format!("r{i:02}")).await;
    }
    w.record.hold_ready.store(false, Ordering::SeqCst);
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while cancels(&w) < 2 {
        assert!(tokio::time::Instant::now() < deadline, "never cancelled");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let status = w.status().await;
    assert_eq!(status["pull_queue"]["depth"], json!(16), "{status}");
    assert_eq!(
        status["pull_queue"]["pending"],
        json!([{"channel": "general", "op": "join"}]),
        "{status}"
    );
    assert_eq!(status["joined_channels"], json!([]));
    w.record.hold_join.store(false, Ordering::SeqCst);
    w.receive(None).await;
    wait_pending_empty(&mut w).await;
    assert_eq!(joins(&w), before + 2, "re-issued at the next take");
    assert_eq!(w.status().await["joined_channels"], json!(["general"]));
}

/// A pending leave whose re-issue the session's end interrupts is kept,
/// and the next open folds it into the intent: the channel is not
/// re-taken. `a_rejoin_after_a_resolution_the_session_ended_clears_the_refusal`
/// is the join's side, where the folded join is.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_pending_leave_the_session_ended_is_not_retaken() {
    let mut w = World::start_pull().await;
    let (text, error) = w.tool("join", json!({"channel": "general"})).await;
    assert!(!error, "{text}");
    w.record.land_then_hold.store(true, Ordering::SeqCst);
    in_flight_as_the_queue_fills(&mut w, "leave", json!({"channel": "general"}), "leave").await;
    w.record.land_then_hold.store(false, Ordering::SeqCst);
    w.record.die_on_leave.store(true, Ordering::SeqCst);
    w.receive(None).await;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while w.record.die_on_leave.load(Ordering::SeqCst) {
        assert!(tokio::time::Instant::now() < deadline, "never re-issued");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    wait_unavailable(&mut w).await;
    let status = w.status().await;
    assert_eq!(
        status["pull_queue"]["pending"],
        json!([{"channel": "general", "op": "leave"}]),
        "kept for the next open: {status}"
    );
    let joins = |w: &World| w.record.calls().iter().filter(|c| *c == "join").count();
    let before = joins(&w);
    w.record.down.store(false, Ordering::SeqCst);
    w.wait_connected().await;
    let status = w.status().await;
    assert_eq!(status["pull_queue"]["pending"], json!([]), "{status}");
    assert_eq!(status["joined_channels"], json!([]), "{status}");
    assert_eq!(joins(&w), before, "not re-taken");
}

/// A refused re-join's row, then a host leave of that channel cancelled
/// into pending whose re-issue the session's end interrupts: the next
/// open folds the leave, and the leave clears the row (LIFECYCLE.md step
/// 6: a row "until the next join or leave"). The row standing until the
/// fold is the control.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_pending_leave_folded_at_open_clears_the_refusal() {
    let mut w = World::start_pull().await;
    let (text, error) = w.tool("join", json!({"channel": "general"})).await;
    assert!(!error, "{text}");
    w.record.down.store(true, Ordering::SeqCst);
    wait_unavailable(&mut w).await;
    w.record.refuse_join.store(true, Ordering::SeqCst);
    w.record.down.store(false, Ordering::SeqCst);
    w.wait_connected().await;
    let refused = json!([{"channel": "general", "error": "Overloaded"}]);
    assert_eq!(w.status().await["rejoin_refused"], refused);
    w.record.refuse_join.store(false, Ordering::SeqCst);

    w.record.hold_leave.store(true, Ordering::SeqCst);
    let answer =
        in_flight_as_the_queue_fills(&mut w, "leave", json!({"channel": "general"}), "leave").await;
    assert_eq!(answer["result"]["isError"], json!(true), "{answer}");
    w.record.hold_leave.store(false, Ordering::SeqCst);
    w.record.die_on_leave.store(true, Ordering::SeqCst);
    w.receive(None).await;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while w.record.die_on_leave.load(Ordering::SeqCst) {
        assert!(tokio::time::Instant::now() < deadline, "never re-issued");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    wait_unavailable(&mut w).await;
    let status = w.status().await;
    assert_eq!(
        status["pull_queue"]["pending"],
        json!([{"channel": "general", "op": "leave"}]),
        "{status}"
    );
    assert_eq!(status["rejoin_refused"], refused, "standing until the fold");
    w.record.down.store(false, Ordering::SeqCst);
    w.wait_connected().await;
    let status = w.status().await;
    assert_eq!(status["pull_queue"]["pending"], json!([]), "{status}");
    assert_eq!(status["joined_channels"], json!([]), "{status}");
    assert_eq!(status["rejoin_refused"], json!([]), "cleared by the leave");
}

/// A broadcast on `general` taken from the pull queue, and its reply
/// token.
async fn broadcast_token(w: &mut World) -> String {
    w.peer.join(general()).await.expect("peer joins");
    w.peer
        .broadcast(
            general(),
            BroadcastMessageV1 {
                message_id: MessageId::from_bytes([5; 16]),
                sent_at_ms: 0,
                payload: Payload::new(None, b"all".to_vec(), MAX_PAYLOAD_BYTES).expect("payload"),
            },
        )
        .await
        .expect("accepted");
    w.wait_depth(1).await;
    let received = w.receive(None).await;
    received["events"][0]["meta"]["reply_token"]
        .as_str()
        .unwrap_or_else(|| panic!("a broadcast token: {received}"))
        .to_owned()
}

/// End the session while a join of `general` is pending: the host join
/// cancelled as the queue fills (unless one is pending already), then its
/// re-issue meeting the session's end. Then a reply with `token`.
async fn reply_while_disconnected_with_the_join_pending(
    w: &mut World,
    token: &str,
    host_join: bool,
) -> (String, bool) {
    if host_join {
        w.record.hold_join.store(true, Ordering::SeqCst);
        in_flight_as_the_queue_fills(w, "join", json!({"channel": "general"}), "join").await;
    }
    w.record.hold_join.store(false, Ordering::SeqCst);
    w.record.die_on_join.store(true, Ordering::SeqCst);
    w.receive(None).await;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while w.record.die_on_join.load(Ordering::SeqCst) {
        assert!(tokio::time::Instant::now() < deadline, "never re-issued");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    wait_unavailable(w).await;
    assert_eq!(
        w.status().await["pull_queue"]["pending"],
        json!([{"channel": "general", "op": "join"}])
    );
    w.tool("reply", json!({"reply_token": token, "content": "x"}))
        .await
}

/// While disconnected with a join pending, a broadcast reply answers by
/// whether the bridge holds the channel at that moment (CHANNEL-EVENT.md
/// §Delivery): held -- a cancelled host join keeps it -- the session's
/// absence; not held -- left, its re-join refused, or its re-join
/// cancelled at a reconnect -- `ChannelNotJoined`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_disconnected_reply_with_a_join_pending_answers_by_membership() {
    // Held, and a host join of it cancelled.
    let mut w = World::start_pull().await;
    let (text, error) = w.tool("join", json!({"channel": "general"})).await;
    assert!(!error, "{text}");
    let token = broadcast_token(&mut w).await;
    let (text, error) = reply_while_disconnected_with_the_join_pending(&mut w, &token, true).await;
    assert!(
        error && text.starts_with("BackendUnavailable"),
        "held: {text}"
    );

    // Left, then a host join cancelled.
    let mut w = World::start_pull().await;
    let (text, error) = w.tool("join", json!({"channel": "general"})).await;
    assert!(!error, "{text}");
    let token = broadcast_token(&mut w).await;
    let (text, error) = w.tool("leave", json!({"channel": "general"})).await;
    assert!(!error, "{text}");
    let (text, error) = reply_while_disconnected_with_the_join_pending(&mut w, &token, true).await;
    assert!(
        error && text.starts_with("ChannelNotJoined"),
        "left: {text}"
    );

    // Its re-join refused at a reconnect, then a host join cancelled.
    let mut w = World::start_pull().await;
    let (text, error) = w.tool("join", json!({"channel": "general"})).await;
    assert!(!error, "{text}");
    let token = broadcast_token(&mut w).await;
    w.record.down.store(true, Ordering::SeqCst);
    wait_unavailable(&mut w).await;
    w.record.refuse_join.store(true, Ordering::SeqCst);
    w.record.down.store(false, Ordering::SeqCst);
    w.wait_connected().await;
    assert_ne!(w.status().await["rejoin_refused"], json!([]));
    w.record.refuse_join.store(false, Ordering::SeqCst);
    let (text, error) = reply_while_disconnected_with_the_join_pending(&mut w, &token, true).await;
    assert!(
        error && text.starts_with("ChannelNotJoined"),
        "refused: {text}"
    );

    // Its re-join cancelled at a reconnect as the queue filled.
    let mut w = World::start_pull().await;
    let (text, error) = w.tool("join", json!({"channel": "general"})).await;
    assert!(!error, "{text}");
    let token = broadcast_token(&mut w).await;
    fill(&mut w, 15).await;
    w.record.down.store(true, Ordering::SeqCst);
    wait_unavailable(&mut w).await;
    let record = Arc::clone(&w.record);
    let joins = || record.calls().iter().filter(|c| *c == "join").count();
    let before = joins();
    w.record.hold_join.store(true, Ordering::SeqCst);
    w.record.down.store(false, Ordering::SeqCst);
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while joins() == before {
        assert!(tokio::time::Instant::now() < deadline, "never re-joined");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    w.peer_sends("last").await;
    w.wait_connected().await;
    assert_eq!(w.status().await["joined_channels"], json!([]));
    let (text, error) = reply_while_disconnected_with_the_join_pending(&mut w, &token, false).await;
    assert!(
        error && text.starts_with("ChannelNotJoined"),
        "re-join pending: {text}"
    );
}

/// The frozen contact-card vectors (HUMAN-CHAT.md §Fixture cases).
fn card_vector(name: &str) -> Value {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/human-chat-v2/human-chat-v2-contact-card.json");
    let doc: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("the frozen vectors"))
            .expect("JSON");
    doc["vectors"]
        .as_array()
        .expect("vectors")
        .iter()
        .find(|v| v["name"] == name)
        .unwrap_or_else(|| panic!("no vector {name}"))
        .clone()
}

/// A contact card at the photo bound, sent by B's endpoint to the bridge,
/// reaches the host as what it is (CHANNEL-EVENT.md §Content's one parsing
/// exception, ADR-0059 decision 7): `content` empty, and `meta` carrying
/// the kind, the authenticated source peer and its endpoint, the name and
/// surname, "a photo of 24576 bytes" as a number and a type, and the
/// identity key as received. Nothing of the photo is in the line the host
/// reads, and nothing of the signature. Then a card over its photo bound
/// is dropped: no notification for it, and `status.dropped_cards` counts
/// it under `photo_size`, every other reason still zero. The text message
/// after it is the control that the bridge kept forwarding.
#[tokio::test]
async fn a_contact_card_at_the_photo_bound_reaches_the_host_as_meta_alone() {
    const MEDIA_TYPE: &str = "application/vnd.interweave-human-chat+json;v=2";
    let card = card_vector("valid-at-the-bounds");
    let over = card_vector("photo-over-the-bound");
    // The vectors are signed for one peer's endpoint, a derived id, and
    // their signatures bind it as the source (checked by `classify`): B
    // becomes that peer and sends from that endpoint, or the card fails.
    let signer = card["received_on"]["peer_id"].as_str().expect("a peer");
    let source = card["received_on"]["source_endpoint"]
        .as_str()
        .expect("an endpoint");
    assert_eq!(over["received_on"]["peer_id"], signer, "one route for both");
    assert_eq!(over["received_on"]["source_endpoint"], source, "one route");
    let mut b = config();
    b.peer = TransportIdentity::parse(signer).expect("a peer id");
    let sender = EndpointId::parse_derived(source).expect("the vectors' endpoint");
    b.endpoints[0] = FakeEndpoint::open(sender.clone(), false);
    b.default_endpoint = Some(sender);
    let mut w = World::start_with(interweave_claude_channel_core::Delivery::Push, b).await;
    let a_peer = w.a.peer().clone();
    let send = |v: &Value, id: u8| {
        let bytes = serde_json::to_vec(&v["envelope"]).expect("serializes");
        let payload = Payload::new(
            Some(interweave_transport_api::MediaType::parse(MEDIA_TYPE).expect("a type")),
            bytes,
            MAX_PAYLOAD_BYTES,
        )
        .expect("a payload");
        (
            DirectDestination {
                peer: a_peer.clone(),
                endpoint: Some(endpoint("claude")),
            },
            MessageId::from_bytes([id; 16]),
            payload,
        )
    };

    let (to, id, payload) = send(&card, 21);
    w.peer.send_direct(to, id, payload).await.expect("accepted");
    let line = w.notification_text().await;
    let n: Value = serde_json::from_str(&line).expect("JSON");
    let params = &n["params"];
    assert_eq!(params["content"], json!(""), "{line}");
    let meta = &params["meta"];
    assert_eq!(meta["delivery_mode"], json!("direct"));
    assert_eq!(meta["source_peer"], json!(signer));
    assert_eq!(meta["source_endpoint"], json!(source));
    assert_eq!(meta["app_kind"], json!("contact_card"));
    assert!(
        meta["card_name"].is_string() && meta["card_surname"].is_string(),
        "{meta}"
    );
    assert_eq!(meta["card_photo_bytes"], json!("24576"));
    assert_eq!(
        meta["card_photo_type"],
        card["envelope"]["card"]["photo"]["media_type"]
    );
    assert_eq!(
        meta["card_identity_key"],
        card["envelope"]["card"]["identity_key"]
    );
    assert!(
        meta["reply_token"].is_string(),
        "the sender can be answered"
    );
    let photo = card["envelope"]["card"]["photo"]["data"]
        .as_str()
        .expect("base64");
    let chars: Vec<char> = photo.chars().collect();
    assert!(
        chars
            .windows(8)
            .all(|w| !line.contains(&w.iter().collect::<String>())),
        "no run of the photo's base64 reaches the host"
    );
    let signature = card["envelope"]["card"]["signature"]
        .as_str()
        .expect("a signature");
    assert!(!line.contains(signature), "nor the signature");

    let (to, id, payload) = send(&over, 22);
    w.peer.send_direct(to, id, payload).await.expect("accepted");
    w.peer
        .send_direct(
            DirectDestination {
                peer: w.a.peer().clone(),
                endpoint: Some(endpoint("claude")),
            },
            MessageId::from_bytes([23; 16]),
            Payload::new(None, b"after the card".to_vec(), MAX_PAYLOAD_BYTES).expect("payload"),
        )
        .await
        .expect("accepted");
    let next = w.notification().await;
    assert_eq!(
        next["content"],
        json!("after the card"),
        "the dropped card wrote nothing"
    );
    let dropped = w.status().await["dropped_cards"].clone();
    let reasons = dropped.as_object().expect("an object, every reason named");
    assert_eq!(reasons.len(), 12, "{dropped}");
    for (reason, count) in reasons {
        let expected = u64::from(reason == "photo_size");
        assert_eq!(count, &json!(expected), "{reason}: {dropped}");
    }
}

/// One event's bytes as the host reads them (CHANNEL-EVENT.md §Content,
/// A 2026-10-22): a push line whole, and a pulled event as its JSON takes
/// inside the tool result's text, escaped a second time there.
async fn host_event(w: &mut World, payload: Payload) -> (Value, usize) {
    w.peer
        .send_direct(
            DirectDestination {
                peer: w.a.peer().clone(),
                endpoint: Some(endpoint("claude")),
            },
            MessageId::from_bytes([31; 16]),
            payload,
        )
        .await
        .expect("accepted");
    if w.pull {
        w.wait_depth(1).await;
        let event = w.receive(None).await["events"][0].clone();
        let once = event.to_string();
        let twice = Value::String(once).to_string();
        // The quotes around it belong to the tool result, not the event.
        (event, twice.len() - 2)
    } else {
        let line = w.notification_text().await;
        let value: Value = serde_json::from_str(&line).expect("JSON");
        (value["params"].clone(), line.len())
    }
}

/// A `;ce=br` payload decoding to 196,608 bytes of control characters --
/// about 1.18 MB escaped once -- reaches the host as the base64url of
/// those bytes, the event under 320 KiB in either mode, `meta` saying
/// base64url and the type without its encoding (j60's measurement).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_decode_of_control_characters_is_base64url_under_the_bound() {
    use interweave_claude_channel_core::{Delivery, MAX_HOST_EVENT_BYTES};
    use interweave_human_chat_protocol::{
        MAX_DECOMPRESSED_BYTES, MEDIA_TYPE_V2, encode_raw_envelope,
    };
    let controls = vec![0x01; MAX_DECOMPRESSED_BYTES];
    let encoded = encode_raw_envelope(controls.clone(), MAX_PAYLOAD_BYTES).expect("compresses");
    assert!(
        encoded.media_type.ends_with(";ce=br"),
        "the control: compressed"
    );
    for delivery in [Delivery::Push, Delivery::Pull] {
        let mut w = World::start_in(delivery).await;
        let payload = Payload::new(
            Some(interweave_transport_api::MediaType::parse(&encoded.media_type).expect("a type")),
            encoded.bytes.clone(),
            MAX_PAYLOAD_BYTES,
        )
        .expect("a payload");
        let (event, bytes) = host_event(&mut w, payload).await;
        assert!(bytes <= MAX_HOST_EVENT_BYTES, "{delivery:?}: {bytes} bytes");
        assert_eq!(
            event["meta"]["payload_encoding"],
            json!("base64url"),
            "{delivery:?}"
        );
        assert_eq!(
            event["meta"]["content_type"],
            json!(MEDIA_TYPE_V2),
            "{delivery:?}"
        );
        let content = event["content"].as_str().expect("a string");
        assert_eq!(
            interweave_transport_api::base64url::decode(content).expect("base64url"),
            controls,
            "{delivery:?}: the decoded bytes, whole"
        );
    }
}

/// The control: a plain text payload at the transport's 48 KiB limit is
/// far under the bound and stays its own text in either mode.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_48_kib_text_payload_stays_utf8() {
    use interweave_claude_channel_core::{Delivery, MAX_HOST_EVENT_BYTES};
    let text = "a plain line of text.\n".repeat(MAX_PAYLOAD_BYTES / 22);
    let text = &text[..MAX_PAYLOAD_BYTES.min(text.len())];
    for delivery in [Delivery::Push, Delivery::Pull] {
        let mut w = World::start_in(delivery).await;
        let payload = Payload::new(
            Some(interweave_transport_api::MediaType::parse("text/plain").expect("a type")),
            text.as_bytes().to_vec(),
            MAX_PAYLOAD_BYTES,
        )
        .expect("a payload");
        let (event, bytes) = host_event(&mut w, payload).await;
        assert!(bytes <= MAX_HOST_EVENT_BYTES, "{delivery:?}: {bytes} bytes");
        assert_eq!(
            event["meta"]["payload_encoding"],
            json!("utf8"),
            "{delivery:?}"
        );
        assert_eq!(event["content"], json!(text), "{delivery:?}");
    }
}

/// `status.broadcast_loss` as TOOL-SURFACE.md §status gives it: the
/// open session's two counts under the wire's names and when it opened.
fn loss(queue_overflow: u64, ingress_refused: u64, since_ms: u64) -> Value {
    json!({
        "queue_overflow": queue_overflow,
        "ingress_refused": ingress_refused,
        "since": interweave_claude_channel_core::rfc3339_utc(since_ms).expect("an instant"),
    })
}

/// The ingress gate's refusals on a channel the bridge joined reach
/// `status.broadcast_loss.ingress_refused`, kept apart from the overflow
/// count, and a later read never lowers them (A 2026-10-25). The
/// control: before the gate is on, the pair reads zero.
#[tokio::test]
async fn status_reads_the_sessions_ingress_refusals_and_never_lowers_them() {
    let mut w = World::start().await;
    w.tool("join", json!({"channel": "general"})).await;
    w.peer.join(general()).await.expect("peer joins");
    assert_eq!(w.status().await["broadcast_loss"], loss(0, 0, NOW_MS));
    w.a.limit_ingress();
    // Past the bucket's burst of 32 until a refusal is counted. One at a
    // time, a status round trip between, so the bridge drains as they
    // come and its session queue of 16 never fills. The bucket refills a
    // token every 500 ms of wall clock, so how many of a fixed run it
    // refuses depends on how fast the run goes: a fixed 40 left eight
    // refused only while the run took under half a second, and on a
    // loaded host it counted seven (#761).
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut sent: u8 = 0;
    let first = loop {
        w.peer_broadcasts(sent, 1).await;
        sent += 1;
        let read = w.status().await["broadcast_loss"].clone();
        if read["ingress_refused"].as_u64().expect("a count") > 0 {
            break read;
        }
        assert!(
            sent < 200 && tokio::time::Instant::now() < deadline,
            "no refusal counted after {sent} broadcasts: {read}"
        );
    };
    assert!(sent > 32, "the burst of 32 was admitted first: {first}");
    // A read with no send between: the fake counts a refusal when the
    // send is made, so a bridge that reported only what is new since its
    // last read would answer zero here.
    assert_eq!(
        w.status().await["broadcast_loss"],
        first,
        "a second read lowers nothing"
    );
    let refused = first["ingress_refused"].as_u64().expect("a count");
    assert_eq!(
        first["queue_overflow"],
        json!(0),
        "refusals are not overflow: {first}"
    );
    w.peer_broadcasts(sent, 8).await;
    let later = w.status().await["broadcast_loss"].clone();
    assert!(
        later["ingress_refused"].as_u64().expect("a count") >= refused,
        "never lower: {first} then {later}"
    );
    assert!(w.record.calls().contains(&"losses".to_owned()));
}

/// The session's own queue dropping its oldest is `queue_overflow`. In
/// pull mode a paused bridge does not ask -- the answer would wait behind
/// events it is not taking -- and says why rather than reporting zeros;
/// once a take lifts the pause the overflow is read. A reconnect is a new
/// session: its counts start at zero and `since` moves to its open.
#[tokio::test]
async fn a_paused_status_does_not_ask_for_losses() {
    let mut w = World::start_pull().await;
    w.tool("join", json!({"channel": "general"})).await;
    w.peer.join(general()).await.expect("peer joins");
    // Sixteen fill the bridge's queue and pause it; sixteen more fill
    // the session's queue of 16 behind it; the last four push out the
    // session's oldest, one each.
    w.peer_broadcasts(0, 16).await;
    w.wait_depth(16).await;
    w.peer_broadcasts(16, 20).await;
    let asked = w.record.calls().iter().filter(|c| *c == "losses").count();
    let status = w.status().await;
    assert_eq!(status["pull_queue"]["paused"], json!(true), "{status}");
    assert_eq!(
        status["broadcast_loss"],
        json!({"unavailable": "pull_queue_full"})
    );
    assert_eq!(
        w.record.calls().iter().filter(|c| *c == "losses").count(),
        asked,
        "not asked while paused"
    );
    // Two takes of 16: the bridge's queue, then the session's held 16.
    w.receive(Some(16)).await;
    w.wait_depth(16).await;
    w.receive(Some(16)).await;
    assert_eq!(w.status().await["broadcast_loss"], loss(4, 0, NOW_MS));

    away_and_back(&mut w, NOW_MS + 5_000, NOW_MS + 7_000).await;
    assert_eq!(
        w.status().await["broadcast_loss"],
        loss(0, 0, NOW_MS + 7_000),
        "a new session's counts, from its own open"
    );
}

/// Counts that cannot be read are never reported as zeros: a session
/// that answers `session.losses` with `ProtocolUnsupported` is
/// `protocol_unsupported` (no daemon of major 3 does, since 3.0 has the
/// method; the scripted answer keeps the mapping tested), no session
/// `no_session`.
#[tokio::test]
async fn unread_losses_say_why_and_are_never_zeros() {
    let mut w = World::start().await;
    w.record.losses_unsupported.store(true, Ordering::SeqCst);
    assert_eq!(
        w.status().await["broadcast_loss"],
        json!({"unavailable": "protocol_unsupported"})
    );
    w.record.losses_unsupported.store(false, Ordering::SeqCst);
    assert_eq!(
        w.status().await["broadcast_loss"],
        loss(0, 0, NOW_MS),
        "the control"
    );
    w.record.down.store(true, Ordering::SeqCst);
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while w.status().await["endpoint_lease_state"] != json!("daemon unavailable") {
        assert!(tokio::time::Instant::now() < deadline, "never saw it go");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(
        w.status().await["broadcast_loss"],
        json!({"unavailable": "no_session"})
    );
}

/// A losses read in flight when the pull queue fills is cancelled, as any
/// call is (`drive`), and `status` says `pull_queue_full` rather than
/// waiting behind the drain or reporting a count it did not read.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_losses_read_in_flight_when_the_queue_fills_is_cancelled() {
    let mut w = World::start_pull().await;
    fill(&mut w, 15).await;
    w.record.hold_losses.store(true, Ordering::SeqCst);
    w.record.hold_ready.store(true, Ordering::SeqCst);
    // Counted before the call is written, or a read made first is missed.
    let asked = w.record.calls().iter().filter(|c| *c == "losses").count();
    w.next_id += 1;
    let id = w.next_id;
    let line = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
        "params": {"name": "status", "arguments": {}}});
    w.host_in
        .write_all(format!("{line}\n").as_bytes())
        .await
        .expect("written");
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while w.record.calls().iter().filter(|c| *c == "losses").count() == asked {
        assert!(tokio::time::Instant::now() < deadline, "never asked");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    w.peer_sends("last").await;
    w.record.hold_ready.store(false, Ordering::SeqCst);
    let answer = w.line().await;
    assert_eq!(answer["id"], json!(id), "{answer}");
    let status: Value = serde_json::from_str(
        answer["result"]["content"][0]["text"]
            .as_str()
            .expect("a tool result"),
    )
    .expect("status is JSON");
    assert_eq!(
        status["broadcast_loss"],
        json!({"unavailable": "pull_queue_full"}),
        "{status}"
    );
    assert_eq!(status["pull_queue"]["depth"], json!(16), "{status}");
    assert!(
        w.record.calls().iter().any(|c| c == "losses cancelled"),
        "the read was dropped: {:?}",
        w.record.calls()
    );
}

/// `since` is the instant the session opened, taken before the re-joins'
/// round trips, which count into the same session: a re-join that takes
/// two seconds does not move it.
#[tokio::test]
async fn since_is_the_open_not_the_end_of_the_rejoins() {
    let mut w = World::start().await;
    w.tool("join", json!({"channel": "general"})).await;
    *w.record.clock_on_join.lock().expect("lock") = Some((Arc::clone(&w.clock), NOW_MS + 9_000));
    away_and_back(&mut w, NOW_MS + 5_000, NOW_MS + 7_000).await;
    let status = w.status().await;
    assert_eq!(
        status["joined_channels"],
        json!(["general"]),
        "re-joined: {status}"
    );
    assert_eq!(
        status["broadcast_loss"],
        loss(0, 0, NOW_MS + 7_000),
        "{status}"
    );
}
