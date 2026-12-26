// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The facade against the conformance-proven in-memory fake (plan §17
//! (2), P1): the agreed contract (relay seqs 10522, 10534, 10540), item
//! by item. The fake's network outcomes are injections (its README), so
//! these prove the facade's handling of each outcome, not that a network
//! produces it.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use interweave_test_support::endpoint_keys::endpoint_id;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use interweave_human_chat_protocol::{HumanChatV2, MessageKind};
use interweave_human_store::{HumanStore, LeaveTold, Left, StoreOptions};
use interweave_human_transport_client::{
    ClientConfig, ClientEvent, Connectivity, Destination, FirstSeed, Inbound, NodePeer, Origin,
    OutboundStatus, Received, SendError, SendProblem, SessionProblem, SessionState,
    TransportClient, TrustList, TrustProblem, TrustRow, TrustSetFailure,
};
use interweave_local_client_api::{
    AdminBinding, AdminCapability, AdminPort, DataCapability, DataSessionBinding, DataSessionPort,
    SessionEvent, SessionRequest, TrustChange, TrustRefusal,
};
use interweave_local_client_fake::{
    FakeConfig, FakeEndpoint, FakeNetwork, FakeNode, FakeTrustCall,
};
use interweave_profile_identity::ProfileIdentity;
use interweave_transport_api::{
    BroadcastMessageV1, ChannelId, DirectDestination, EndpointId, MediaType, MessageId, Payload,
    TransportError, TransportIdentity,
};

const LIMIT: usize = 49_152;

fn human() -> EndpointId {
    endpoint_id("human")
}

fn agent() -> EndpointId {
    endpoint_id("agent")
}

fn room() -> ChannelId {
    ChannelId::parse("room").expect("valid")
}

fn node_config() -> FakeConfig {
    FakeConfig {
        peer: ProfileIdentity::generate()
            .transport_identity()
            .expect("peer id"),
        endpoints: vec![
            FakeEndpoint::open(human(), false),
            FakeEndpoint::open(agent(), true),
        ],
        default_endpoint: Some(human()),
        queue_bound: 16,
    }
}

type Client = TransportClient<FakeNode, FakeNode>;

/// A client leasing `endpoint`: its store re-scoped to speak as it, as a
/// composition root does for the identity it leases, since a client
/// leases the identity its store speaks as and no other.
fn client(node: &FakeNode, endpoint: EndpointId, store: HumanStore) -> Client {
    TransportClient::new(
        node.clone(),
        node.clone(),
        store.speaking_as(endpoint.clone()),
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![endpoint],
            channels: vec![room()],
            max_payload_bytes: LIMIT,
        },
        wall(),
        0,
    )
    .expect("pending rows read")
}

/// A wall clock fixed at a known Unix time, so persisted fields are
/// checkable.
const WALL_MS: u64 = 1_786_600_000_000;

fn wall() -> interweave_human_transport_client::WallClock {
    Box::new(|| WALL_MS)
}

fn memory() -> HumanStore {
    HumanStore::open_in_memory(
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("store")
}

fn envelope(text: &str) -> HumanChatV2 {
    HumanChatV2 {
        v: 2,
        kind: MessageKind::Text,
        app_message_id: format!("{:032x}", rand_id()),
        text: text.to_owned(),
        reply_to: None,
        sent_at_ms: None,
        from_endpoint: None,
    }
}

fn rand_id() -> u128 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    u128::from(NEXT.fetch_add(1, Ordering::Relaxed)) << 64 | 0xabc
}

fn to(peer: &TransportIdentity) -> Destination {
    Destination::Direct {
        peer: peer.clone(),
        endpoint: None,
    }
}

/// Every event queued so far, oldest key first.
fn events(c: &mut Client) -> Vec<ClientEvent> {
    std::iter::from_fn(|| c.next_event()).collect()
}

/// The last status reported for any row.
fn last_status(c: &mut Client) -> OutboundStatus {
    events(c)
        .into_iter()
        .filter_map(|e| match e {
            ClientEvent::Outbound(u) => Some(u.status),
            _ => None,
        })
        .next_back()
        .expect("a row was reported")
}

async fn ready(c: &mut Client, now: u64) {
    c.tick(now).await;
    assert!(
        matches!(c.session_state(), SessionState::Ready { .. }),
        "{:?}",
        c.session_state()
    );
}

/// A raw session on `node` holding `endpoint`, for the network around
/// the facade under test.
async fn raw(
    node: &FakeNode,
    endpoint: Option<EndpointId>,
) -> interweave_local_client_fake::FakeSession {
    node.open(
        SessionRequest::new(
            "raw",
            endpoint,
            [DataCapability::Commands, DataCapability::Events],
        )
        .expect("bounds"),
    )
    .await
    .expect("opens")
}

async fn raw_direct_ids(session: &impl DataSessionPort) -> Vec<MessageId> {
    session
        .events(usize::MAX)
        .await
        .expect("events")
        .into_iter()
        .filter_map(|e| match e {
            SessionEvent::Direct(d) => Some(d.message_id),
            _ => None,
        })
        .collect()
}

// --- 1. outbound -----------------------------------------------------------

#[tokio::test]
async fn a_send_with_no_session_is_committed_and_goes_out_when_one_opens() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut sender = client(&a, agent(), memory());
    // Not yet ticked: no session, so no transport call can be made.
    let row = sender
        .send(to(b.peer()), &envelope("hello"), 0)
        .await
        .expect("committed");
    assert_eq!(
        sender.store_mut().pending_outbound().expect("read").len(),
        1
    );
    assert_eq!(
        last_status(&mut sender),
        OutboundStatus::Sending {
            attempts: 0,
            next_retry_at: Some(0),
            last_problem: None
        }
    );
    let _held = raw(&b, Some(human())).await;
    ready(&mut sender, 0).await;
    assert_eq!(
        last_status(&mut sender),
        OutboundStatus::Accepted { endpoint: human() }
    );
    assert!(
        sender
            .store_mut()
            .pending_outbound()
            .expect("read")
            .is_empty(),
        "the pending copy of row {row:?} went at transport-terminal"
    );
}

/// A send and a restore commit their row, a retry marks its row due, and
/// none of the three makes a transport call: each reports the row, and
/// the next tick attempts it. A caller shows the row
/// before an attempt to an unreachable peer has taken its time to fail
/// (the j88 device run of swipe spec section 11 item 8 saw a restored
/// row 33 s late).
#[tokio::test]
async fn the_first_attempt_waits_for_the_next_tick() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let held = raw(&b, Some(human())).await;
    let mut sender = client(&a, agent(), memory());
    ready(&mut sender, 0).await;

    sender
        .send(to(b.peer()), &envelope("sent"), 0)
        .await
        .expect("row");
    assert_eq!(
        last_status(&mut sender),
        OutboundStatus::Sending {
            attempts: 0,
            next_retry_at: Some(0),
            last_problem: None
        },
        "reported before any attempt"
    );
    assert!(raw_direct_ids(&held).await.is_empty(), "send attempted");
    sender.tick(0).await;
    assert_eq!(raw_direct_ids(&held).await.len(), 1, "the tick sends it");

    // A row whose attempt failed, retried before its backoff is up.
    a.inject_send(TransportError::Overloaded);
    let retried = sender
        .send(to(b.peer()), &envelope("retried"), 0)
        .await
        .expect("row");
    sender.tick(0).await;
    events(&mut sender);
    sender.retry(retried, 1).expect("retried");
    assert!(
        matches!(last_status(&mut sender), OutboundStatus::Sending { .. }),
        "the retry is reported"
    );
    assert!(raw_direct_ids(&held).await.is_empty(), "retry attempted");
    sender.tick(1).await;
    assert_eq!(raw_direct_ids(&held).await.len(), 1, "the tick retries it");

    // A cancelled row taken back.
    a.inject_send(TransportError::Overloaded);
    let cancelled = sender
        .send(to(b.peer()), &envelope("restored"), 2)
        .await
        .expect("row");
    sender.tick(2).await;
    let record = sender
        .cancel(cancelled)
        .expect("cancelled")
        .expect("a restore can be written");
    sender.restore(record, 3).await.expect("restored");
    assert!(raw_direct_ids(&held).await.is_empty(), "restore attempted");
    sender.tick(3).await;
    assert_eq!(raw_direct_ids(&held).await.len(), 1, "the tick sends it");
}

#[tokio::test]
async fn an_accepted_direct_message_arrives_committed_with_its_route_label() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut sender = client(&a, agent(), memory());
    let mut receiver = client(&b, human(), memory());
    ready(&mut sender, 0).await;
    ready(&mut receiver, 0).await;
    let sent = envelope("over the wire");
    sender.send(to(b.peer()), &sent, 0).await.expect("sent");
    sender.tick(0).await;
    let got = receiver.drain(16, 5).await;
    let [
        Received {
            origin,
            envelope,
            received_at,
            ..
        },
    ] = got.as_slice()
    else {
        panic!("one message: {got:?}");
    };
    assert_eq!(envelope, &sent);
    assert_eq!(
        *received_at, WALL_MS,
        "the wall clock, the order it is shown in"
    );
    assert_eq!(
        origin,
        &Origin::Direct {
            peer: a.peer().clone(),
            endpoint: agent()
        },
        "the asserted source endpoint, as a route label"
    );
    let kinds: Vec<_> = receiver
        .store_mut()
        .unread_inbound()
        .expect("read")
        .iter()
        .map(|r| r.kind)
        .collect();
    assert_eq!(
        kinds,
        [interweave_human_store::InboundKind::Text],
        "committed as unread, as text, before it was returned"
    );
}

#[tokio::test]
async fn a_transient_failure_retries_on_its_schedule_and_says_why() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let _held = raw(&b, Some(human())).await;
    let mut sender = client(&a, agent(), memory());
    ready(&mut sender, 0).await;
    // Busy: the remote answered and did not take it, so nothing may have
    // reached it and the row is still plainly sending.
    a.inject_send(TransportError::Overloaded);
    sender
        .send(to(b.peer()), &envelope("x"), 0)
        .await
        .expect("row");
    sender.tick(0).await;
    let OutboundStatus::Sending {
        attempts: 1,
        next_retry_at: Some(due),
        last_problem: Some(SendProblem::Busy),
    } = last_status(&mut sender)
    else {
        panic!("retrying, with its reason");
    };
    assert!((500..=1_000).contains(&due), "the first retry: {due}");
    sender.tick(due - 1).await;
    assert!(events(&mut sender).is_empty(), "not before it is due");
    sender.tick(due).await;
    assert_eq!(
        last_status(&mut sender),
        OutboundStatus::Accepted { endpoint: human() }
    );
}

#[tokio::test]
async fn a_problem_that_needs_the_person_is_never_retried_on_a_timer() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let held = raw(&b, Some(human())).await;
    let mut sender = client(&a, agent(), memory());
    ready(&mut sender, 0).await;
    a.inject_send(TransportError::UnauthorizedPeer);
    let row = sender
        .send(to(b.peer()), &envelope("x"), 0)
        .await
        .expect("row");
    sender.tick(0).await;
    assert_eq!(
        last_status(&mut sender),
        OutboundStatus::NeedsAttention {
            problem: SendProblem::PeerUntrusted,
            may_have_reached: false,
        }
    );
    for now in [1_000, 60_000, 3_600_000] {
        sender.tick(now).await;
    }
    assert!(
        raw_direct_ids(&held).await.is_empty(),
        "no attempt on a timer"
    );
    assert_eq!(
        sender.store_mut().pending_outbound().expect("read").len(),
        1,
        "still pending and durable: there is no failed terminal state"
    );
    sender.retry(row, 3_600_001).expect("the person retries");
    sender.tick(3_600_001).await;
    assert_eq!(
        last_status(&mut sender),
        OutboundStatus::Accepted { endpoint: human() }
    );
}

#[tokio::test]
async fn an_unconfirmed_send_is_retried_under_the_stored_transport_id() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let held = raw(&b, Some(human())).await;
    let mut sender = client(&a, agent(), memory());
    ready(&mut sender, 0).await;
    a.inject_send(TransportError::Timeout);
    sender
        .send(to(b.peer()), &envelope("x"), 0)
        .await
        .expect("row");
    sender.tick(0).await;
    let OutboundStatus::Unconfirmed {
        next_retry_at: Some(due),
        ..
    } = last_status(&mut sender)
    else {
        panic!("not confirmed, never failed");
    };
    let stored = sender.store_mut().pending_outbound().expect("read")[0].transport_message_id;
    sender.tick(due).await;
    assert_eq!(
        last_status(&mut sender),
        OutboundStatus::Accepted { endpoint: human() }
    );
    assert_eq!(
        raw_direct_ids(&held).await,
        [stored],
        "the retry went out under the id stored with the row"
    );
}

#[tokio::test]
async fn after_a_restart_a_pending_row_is_reported_once_and_resent_under_its_id() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let held = raw(&b, Some(human())).await;
    let stored = {
        let mut sender = client(
            &a,
            agent(),
            HumanStore::open(
                &path,
                &interweave_test_support::endpoint_keys::endpoint_id("human"),
                StoreOptions::default(),
            )
            .expect("store"),
        );
        ready(&mut sender, 0).await;
        a.inject_send(TransportError::Timeout);
        sender
            .send(to(b.peer()), &envelope("x"), 0)
            .await
            .expect("row");
        sender.tick(0).await;
        let id = sender.store_mut().pending_outbound().expect("read")[0].transport_message_id;
        sender.close().await;
        id
    };
    let mut restarted = client(
        &a,
        agent(),
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("reopen"),
    );
    let reported: Vec<_> = events(&mut restarted)
        .into_iter()
        .filter(|e| matches!(e, ClientEvent::Outbound(_)))
        .collect();
    assert_eq!(reported.len(), 1, "every surviving row reported once");
    ready(&mut restarted, 10).await;
    assert_eq!(
        last_status(&mut restarted),
        OutboundStatus::Accepted { endpoint: human() }
    );
    assert_eq!(
        raw_direct_ids(&held).await,
        [stored],
        "the same transport id across the restart (schema v6)"
    );
}

/// A pending row whose bytes this build cannot decode is resent all the
/// same after a restart: the facade sends the stored bytes and never reads
/// them, so a row the listing cannot show is still retried (j68 P2-1,
/// constraint (b) of design/2026-10-27-start-window.md). Mutation: the
/// row skipped at the restart's load.
#[tokio::test]
async fn a_pending_row_that_does_not_decode_is_resent_after_a_restart() {
    use interweave_human_store::{AppMessageId, NewOutbound, OutboundDestination};
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let held = raw(&b, Some(human())).await;
    let transport = MessageId::parse_hex(&format!("{:032x}", rand_id() + 7)).expect("an id");
    {
        // Planted as the identity the restarted client speaks as.
        let mut store = HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("store")
        .speaking_as(agent());
        store
            .commit_pending_outbound(&NewOutbound {
                app_message_id: AppMessageId::parse(format!("{:032x}", rand_id())).expect("an id"),
                transport_message_id: transport,
                destination: OutboundDestination::Direct(DirectDestination::to_default(
                    b.peer().clone(),
                )),
                media_type: None,
                payload: b"no envelope a build can read".to_vec(),
                created_at: 0,
            })
            .expect("committed");
    }
    let mut restarted = client(
        &a,
        agent(),
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("reopen"),
    );
    ready(&mut restarted, 10).await;
    assert_eq!(
        last_status(&mut restarted),
        OutboundStatus::Accepted { endpoint: human() }
    );
    assert_eq!(raw_direct_ids(&held).await, [transport], "resent as stored");
}

#[tokio::test]
async fn a_cancel_after_an_unconfirmed_attempt_says_it_may_have_reached() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let _held = raw(&b, Some(human())).await;
    let mut sender = client(&a, agent(), memory());
    ready(&mut sender, 0).await;
    a.inject_send(TransportError::Timeout);
    let maybe = sender
        .send(to(b.peer()), &envelope("x"), 0)
        .await
        .expect("row");
    sender.tick(0).await;
    a.inject_send(TransportError::Overloaded);
    let not = sender
        .send(to(b.peer()), &envelope("y"), 0)
        .await
        .expect("row");
    sender.tick(0).await;
    events(&mut sender);
    sender.cancel(maybe).expect("cancelled");
    sender.cancel(not).expect("cancelled");
    let statuses: Vec<_> = events(&mut sender)
        .into_iter()
        .filter_map(|e| match e {
            ClientEvent::Outbound(u) => Some((u.row, u.status)),
            _ => None,
        })
        .collect();
    assert_eq!(
        statuses,
        [
            (
                maybe,
                OutboundStatus::Cancelled {
                    may_have_reached: true
                }
            ),
            (
                not,
                OutboundStatus::Cancelled {
                    may_have_reached: false
                }
            ),
        ]
    );
    assert!(
        sender
            .store_mut()
            .pending_outbound()
            .expect("read")
            .is_empty()
    );
}

#[tokio::test]
async fn a_message_too_large_to_send_commits_nothing() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut sender = client(&a, agent(), memory());
    ready(&mut sender, 0).await;
    let huge = envelope(&"x".repeat(200_000));
    assert_eq!(
        sender.send(to(b.peer()), &huge, 0).await,
        Err(SendError::TooLarge)
    );
    assert!(
        sender
            .store_mut()
            .pending_outbound()
            .expect("read")
            .is_empty()
    );
}

#[tokio::test]
async fn a_broadcast_is_published_and_arrives_with_its_channel_and_publisher() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut sender = client(&a, agent(), memory());
    let mut receiver = client(&b, human(), memory());
    ready(&mut sender, 0).await;
    ready(&mut receiver, 0).await;
    let sent = envelope("to the room");
    sender
        .send(Destination::Broadcast(room()), &sent, 0)
        .await
        .expect("row");
    sender.tick(0).await;
    assert_eq!(last_status(&mut sender), OutboundStatus::Published);
    let got = receiver.drain(16, 1).await;
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(
        got[0].origin,
        Origin::Channel {
            channel: room(),
            publisher: a.peer().clone()
        }
    );
    assert_eq!(got[0].envelope, sent);
}

// --- 3. inbound ------------------------------------------------------------

#[tokio::test]
async fn a_malformed_inbound_is_counted_by_reason_and_never_stored() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut receiver = client(&b, human(), memory());
    ready(&mut receiver, 0).await;
    let from = raw(&a, Some(agent())).await;
    let human_chat =
        MediaType::parse("application/vnd.interweave-human-chat+json;v=2").expect("valid");
    let compressed =
        MediaType::parse("application/vnd.interweave-human-chat+json;v=2;ce=br").expect("valid");
    let cases = [
        (
            Some(MediaType::parse("text/plain").expect("valid")),
            b"hi".to_vec(),
        ),
        (None, b"{}".to_vec()),
        (Some(compressed), b"not brotli".to_vec()),
        (Some(human_chat), br#"{"v":2}"#.to_vec()),
    ];
    for (n, (media, bytes)) in cases.into_iter().enumerate() {
        from.send_direct(
            DirectDestination::to_default(b.peer().clone()),
            MessageId::from_bytes([u8::try_from(n).expect("small"); 16]),
            Payload::at_ceiling(media, bytes).expect("fits"),
        )
        .await
        .expect("accepted by the queue");
    }
    assert!(receiver.drain(16, 1).await.is_empty(), "nothing presented");
    assert!(
        receiver
            .store_mut()
            .unread_inbound()
            .expect("read")
            .is_empty(),
        "nothing stored"
    );
    let d = receiver.diagnostics();
    assert_eq!(d.malformed_unknown_media_type, 2);
    assert_eq!(d.malformed_undecodable, 1);
    assert_eq!(d.malformed_invalid_envelope, 1);
}

#[tokio::test]
async fn a_second_copy_of_a_held_message_is_not_yielded() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut receiver = client(&b, human(), memory());
    ready(&mut receiver, 0).await;
    let from = raw(&a, Some(agent())).await;
    let bytes = serde_json::to_vec(&envelope("twice")).expect("json");
    for id in [1u8, 2] {
        from.send_direct(
            DirectDestination::to_default(b.peer().clone()),
            MessageId::from_bytes([id; 16]),
            Payload::at_ceiling(
                Some(
                    MediaType::parse("application/vnd.interweave-human-chat+json;v=2")
                        .expect("valid"),
                ),
                bytes.clone(),
            )
            .expect("fits"),
        )
        .await
        .expect("accepted");
    }
    assert_eq!(receiver.drain(16, 1).await.len(), 1, "one message, not two");
    // Absorbed, not a storage failure: the session stays up and nothing
    // was counted as lost.
    assert!(matches!(
        receiver.session_state(),
        SessionState::Ready { .. }
    ));
    assert_eq!(receiver.diagnostics().dropped_unstored, 0);
}

// --- 4. session ------------------------------------------------------------

#[tokio::test]
async fn an_endpoint_in_use_is_refused_and_not_retried_until_the_person_asks() {
    let (_a, b) = FakeNetwork::pair(node_config(), node_config());
    let holder = raw(&b, Some(human())).await;
    let mut receiver = client(&b, human(), memory());
    receiver.tick(0).await;
    assert_eq!(
        receiver.session_state(),
        &SessionState::Refused {
            problem: SessionProblem::EndpointInUse
        }
    );
    for now in [1_000, 60_000] {
        receiver.tick(now).await;
    }
    assert!(
        matches!(receiver.session_state(), SessionState::Refused { .. }),
        "Reconnecting never loops on a refusal"
    );
    holder.close().await.expect("released");
    receiver.reopen(60_001);
    ready(&mut receiver, 60_001).await;
}

fn spare() -> EndpointId {
    endpoint_id("backup")
}

/// A remote node, and a node with a second endpoint this client kind may
/// lease.
fn spare_pair() -> (FakeNode, FakeNode) {
    let mut config = node_config();
    config.endpoints.push(FakeEndpoint::open(spare(), false));
    FakeNetwork::pair(node_config(), config)
}

/// A client on `node` offered `endpoints`, holding `store`.
fn offered(node: &FakeNode, store: HumanStore, endpoints: Vec<EndpointId>) -> Client {
    TransportClient::new(
        node.clone(),
        node.clone(),
        store,
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints,
            channels: vec![room()],
            max_payload_bytes: LIMIT,
        },
        wall(),
        0,
    )
    .expect("pending rows read")
}

/// The node with the spare, and a client offered both endpoints whose
/// store speaks as `human`, the first.
fn two_endpoints() -> (FakeNode, Client) {
    let (_a, b) = spare_pair();
    let client = offered(&b, memory(), vec![human(), spare()]);
    (b, client)
}

async fn set_enabled(node: &FakeNode, endpoint: EndpointId, enabled: bool) {
    node.admin(BTreeSet::from([AdminCapability::Endpoints]))
        .await
        .expect("admin")
        .set_endpoint_enabled(endpoint, enabled)
        .await
        .expect("set");
}

/// How many endpoints the node holds leased, by its admin view.
async fn leases(node: &FakeNode) -> usize {
    node.admin(BTreeSet::from([AdminCapability::Status]))
        .await
        .expect("admin")
        .status()
        .await
        .expect("status")
        .active_leases
}

/// The spare is free: a session of another client can lease it.
async fn spare_is_free(node: &FakeNode) {
    let held = raw(node, Some(spare())).await;
    held.close().await.expect("released");
}

/// The client leases the identity its store speaks as and no other: one an
/// administrator disabled is the session's refusal, and the spare the
/// configuration also offers is never leased for it (`human-client-ui.md`
/// §13: a disabled identity is off, nothing sending as it; ADR-0061
/// decisions 1 and 9). Re-enabled, the next open leases it. Mutation: the
/// open walking the configured endpoints past a disabled one.
#[tokio::test]
async fn a_disabled_store_identity_is_refused_and_no_other_is_leased() {
    let (node, mut c) = two_endpoints();
    assert_eq!(
        c.endpoint(),
        Some(&human()),
        "before any lease: the store's"
    );
    set_enabled(&node, human(), false).await;
    c.tick(0).await;
    assert_eq!(
        c.session_state(),
        &SessionState::Refused {
            problem: SessionProblem::NotAvailableToThisClient
        }
    );
    assert_eq!(leases(&node).await, 0, "nothing leased");
    spare_is_free(&node).await;
    assert_eq!(
        c.endpoint(),
        Some(&human()),
        "a send still names the store's"
    );

    set_enabled(&node, human(), true).await;
    c.reopen(1);
    c.tick(1).await;
    assert_eq!(
        c.session_state(),
        &SessionState::Ready {
            endpoint: Some(human())
        },
        "re-enabled, the store's identity is leased"
    );
}

/// Disabling the leased endpoint revokes the lease (`LOCAL-CLIENT.md`);
/// the re-open is refused and leases nothing else. Mutation: the open
/// walking the configured endpoints past a disabled one.
#[tokio::test]
async fn a_disable_while_leased_is_refused_at_the_reopen() {
    let (node, mut c) = two_endpoints();
    c.tick(0).await;
    assert_eq!(
        c.session_state(),
        &SessionState::Ready {
            endpoint: Some(human())
        }
    );
    set_enabled(&node, human(), false).await;
    c.drain(16, 10).await;
    let SessionState::Reconnecting { next_at, .. } = c.session_state().clone() else {
        panic!("reconnecting: {:?}", c.session_state());
    };
    c.tick(next_at).await;
    assert_eq!(
        c.session_state(),
        &SessionState::Refused {
            problem: SessionProblem::NotAvailableToThisClient
        }
    );
    assert_eq!(leases(&node).await, 0, "the spare is not leased instead");
    spare_is_free(&node).await;
}

/// The store's identity held by another window is this client's own,
/// busy: refused, and the spare is not taken, which would split one
/// person's conversations across two endpoints. Mutation: the open
/// walking the configured endpoints past any refusal.
#[tokio::test]
async fn an_endpoint_in_use_is_refused_and_no_other_is_leased() {
    let (node, mut c) = two_endpoints();
    let _holder = raw(&node, Some(human())).await;
    c.tick(0).await;
    assert_eq!(
        c.session_state(),
        &SessionState::Refused {
            problem: SessionProblem::EndpointInUse
        }
    );
    assert_eq!(leases(&node).await, 1, "the holder's lease alone");
    spare_is_free(&node).await;
}

/// A store identity the configuration does not offer is a composition
/// fault: refused before the runtime is asked, nothing leased, the
/// offered endpoint not taken in its place. Mutation: the check left out,
/// the open leasing the store's identity unoffered.
#[tokio::test]
async fn a_store_identity_the_config_does_not_offer_is_refused_unasked() {
    let (_a, b) = spare_pair();
    let mut c = offered(&b, memory().speaking_as(spare()), vec![human()]);
    c.tick(0).await;
    assert_eq!(
        c.session_state(),
        &SessionState::Refused {
            problem: SessionProblem::Internal
        }
    );
    assert_eq!(leases(&b).await, 0, "nothing leased");
}

/// A client whose store speaks as the spare -- the first identity's store,
/// re-scoped, as a session of the second identity composes it -- leases
/// the spare, sends the spare's pending rows and none of the first's, and
/// commits what it receives under the spare: a handle as the first lists
/// none of it. Mutation: the open leasing the first configured endpoint
/// rather than the store's identity.
#[tokio::test]
async fn a_client_speaking_as_the_spare_leases_it_and_writes_its_rows() {
    use interweave_human_store::{AppMessageId, NewOutbound, OutboundDestination};
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let (a, b) = spare_pair();
    let held = raw(&a, Some(human())).await;
    // The first identity's own pending row, which no session of the spare
    // may send.
    let firsts = MessageId::parse_hex(&format!("{:032x}", rand_id())).expect("an id");
    let mut store = HumanStore::open(&path, &human(), StoreOptions::default()).expect("store");
    store
        .commit_pending_outbound(&NewOutbound {
            app_message_id: AppMessageId::parse(format!("{:032x}", rand_id())).expect("an id"),
            transport_message_id: firsts,
            destination: OutboundDestination::Direct(DirectDestination::to_default(
                a.peer().clone(),
            )),
            media_type: None,
            payload: serde_json::to_vec(&envelope("the first's")).expect("json"),
            created_at: 0,
        })
        .expect("committed");
    let mut c = offered(&b, store.speaking_as(spare()), vec![human(), spare()]);
    assert_eq!(c.endpoint(), Some(&spare()));
    c.send(to(a.peer()), &envelope("the spare's"), 0)
        .await
        .expect("committed");
    let spares = c.store_mut().pending_outbound().expect("read");
    assert_eq!(spares.len(), 1, "the spare's row alone");
    let spares = spares[0].transport_message_id;

    ready(&mut c, 0).await;
    assert_eq!(
        c.session_state(),
        &SessionState::Ready {
            endpoint: Some(spare())
        }
    );
    c.tick(1).await;
    assert_eq!(
        raw_direct_ids(&held).await,
        [spares],
        "the spare's row went out, the first's did not"
    );

    let from = raw(&a, Some(agent())).await;
    from.send_direct(
        DirectDestination {
            peer: b.peer().clone(),
            endpoint: Some(spare()),
        },
        MessageId::from_bytes([7; 16]),
        Payload::at_ceiling(
            Some(
                MediaType::parse("application/vnd.interweave-human-chat+json;v=2").expect("valid"),
            ),
            serde_json::to_vec(&envelope("to the spare")).expect("json"),
        )
        .expect("fits"),
    )
    .await
    .expect("accepted");
    assert_eq!(c.drain(16, 2).await.len(), 1, "received");
    assert_eq!(c.store_mut().unread_inbound().expect("read").len(), 1);

    let first = HumanStore::open(&path, &human(), StoreOptions::default()).expect("first");
    assert!(
        first.unread_inbound().expect("read").is_empty(),
        "what the spare received is not the first's"
    );
    let pending: Vec<_> = first
        .pending_outbound()
        .expect("read")
        .into_iter()
        .map(|r| r.transport_message_id)
        .collect();
    assert_eq!(pending, [firsts], "the first's row is the first's alone");
}

#[tokio::test]
async fn a_revoked_lease_is_reclaimed() {
    let (_a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut receiver = client(&b, human(), memory());
    ready(&mut receiver, 0).await;
    let admin = b
        .admin(BTreeSet::from([AdminCapability::Endpoints]))
        .await
        .expect("admin");
    admin.revoke_endpoint(human()).await.expect("revoked");
    receiver.drain(16, 10).await;
    let SessionState::Reconnecting { next_at, .. } = receiver.session_state().clone() else {
        panic!("reconnecting: {:?}", receiver.session_state());
    };
    ready(&mut receiver, next_at).await;
}

#[tokio::test]
async fn a_stopped_runtime_takes_the_session_and_connectivity_to_reconnecting_and_unknown() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut sender = client(&a, agent(), memory());
    ready(&mut sender, 0).await;
    assert_eq!(
        sender.connectivity(),
        Connectivity::OnlinePartial,
        "the fake reports healthy with no verified inbound path"
    );
    a.stop();
    sender
        .send(to(b.peer()), &envelope("x"), 1)
        .await
        .expect("row");
    sender.tick(1).await;
    assert!(
        matches!(sender.session_state(), SessionState::Reconnecting { .. }),
        "{:?}",
        sender.session_state()
    );
    sender.tick(10_000).await;
    assert_eq!(
        sender.connectivity(),
        Connectivity::Unknown,
        "a status nobody can read is unknown, never offline"
    );
    assert_eq!(
        sender.store_mut().pending_outbound().expect("read").len(),
        1,
        "the row waits, durable"
    );
}

#[tokio::test]
async fn degraded_storage_refuses_a_send_and_releases_the_lease() {
    let (_a, b) = FakeNetwork::pair(node_config(), node_config());
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("create"),
    );
    // A quota below the file's size opens degraded (StoreOptions docs).
    let tight = HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions { max_pages: Some(1) },
    )
    .expect("opens degraded");
    let mut receiver = client(&b, human(), tight);
    receiver.tick(0).await;
    // Noticed on the tick, before anything was sent: no lease is taken
    // over a store that cannot hold what it would receive.
    assert_eq!(receiver.session_state(), &SessionState::StorageDegraded);
    let other = raw(&b, Some(human())).await;
    other.close().await.expect("released");
    let refused = receiver
        .send(to(b.peer()), &envelope("x"), 1)
        .await
        .expect_err("nothing can be committed");
    assert_eq!(refused, SendError::StorageUnavailable);
    assert_eq!(receiver.session_state(), &SessionState::StorageDegraded);
    // The lease is free: another session can claim the human endpoint.
    let _other = raw(&b, Some(human())).await;
}

// --- the review's findings (#167) ------------------------------------------

#[tokio::test]
async fn an_unreachable_or_lost_attempt_may_have_reached_and_never_goes_back() {
    // A1: PeerUnreachable and a connection lost mid-call can follow a
    // request that left, so the row is unconfirmed -- and stays so after
    // a later failure that says "not taken" (A1a).
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let _held = raw(&b, Some(human())).await;
    let mut sender = client(&a, agent(), memory());
    ready(&mut sender, 0).await;
    a.inject_send(TransportError::PeerUnreachable);
    let row = sender
        .send(to(b.peer()), &envelope("x"), 0)
        .await
        .expect("row");
    sender.tick(0).await;
    let OutboundStatus::Unconfirmed {
        next_retry_at: Some(due),
        last_problem: Some(SendProblem::NoNetworkPath),
    } = last_status(&mut sender)
    else {
        panic!("not confirmed, with its reason");
    };
    a.inject_send(TransportError::Overloaded);
    sender.tick(due).await;
    assert!(
        matches!(last_status(&mut sender), OutboundStatus::Unconfirmed { .. }),
        "a later Busy does not make it Sending again"
    );
    sender.cancel(row).expect("cancelled");
    assert_eq!(
        last_status(&mut sender),
        OutboundStatus::Cancelled {
            may_have_reached: true
        }
    );
}

#[tokio::test]
async fn a_send_this_client_cannot_make_is_refused_with_no_row() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut sender = client(&a, agent(), memory());
    ready(&mut sender, 0).await;
    let elsewhere = ChannelId::parse("elsewhere").expect("valid");
    assert_eq!(
        sender
            .send(Destination::Broadcast(elsewhere), &envelope("x"), 0)
            .await,
        Err(SendError::NotConfigured)
    );
    let mut no_endpoint = TransportClient::new(
        a.clone(),
        a.clone(),
        memory(),
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: Vec::new(),
            channels: vec![room()],
            max_payload_bytes: LIMIT,
        },
        wall(),
        0,
    )
    .expect("client");
    ready(&mut no_endpoint, 0).await;
    assert_eq!(
        no_endpoint.send(to(b.peer()), &envelope("y"), 0).await,
        Err(SendError::NotConfigured)
    );
    assert!(
        sender
            .store_mut()
            .pending_outbound()
            .expect("read")
            .is_empty()
    );
    assert!(
        no_endpoint
            .store_mut()
            .pending_outbound()
            .expect("read")
            .is_empty()
    );
}

#[tokio::test]
async fn a_restarted_row_the_config_no_longer_allows_needs_attention_and_keeps_the_session() {
    // P2-1: such a row used to bounce the session forever, dropping inbound
    // that was already accepted with every close.
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    {
        let mut before = client(
            &a,
            human(),
            HumanStore::open(
                &path,
                &interweave_test_support::endpoint_keys::endpoint_id("human"),
                StoreOptions::default(),
            )
            .expect("store"),
        );
        // Not ticked: committed, never attempted.
        before
            .send(Destination::Broadcast(room()), &envelope("to the room"), 0)
            .await
            .expect("row");
    }
    let mut after = TransportClient::new(
        a.clone(),
        a.clone(),
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("reopen"),
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![human()],
            channels: vec![],
            max_payload_bytes: LIMIT,
        },
        wall(),
        0,
    )
    .expect("client");
    // Inbound already accepted for this client, before the row is tried.
    let from = raw(&b, Some(agent())).await;
    ready(&mut after, 0).await;
    from.send_direct(
        DirectDestination::to_default(a.peer().clone()),
        MessageId::from_bytes([9; 16]),
        Payload::at_ceiling(
            Some(
                MediaType::parse("application/vnd.interweave-human-chat+json;v=2").expect("valid"),
            ),
            serde_json::to_vec(&envelope("for you")).expect("json"),
        )
        .expect("fits"),
    )
    .await
    .expect("accepted");
    after.tick(10).await;
    assert_eq!(
        last_status(&mut after),
        OutboundStatus::NeedsAttention {
            problem: SendProblem::NotConfigured,
            may_have_reached: false,
        }
    );
    assert!(
        matches!(after.session_state(), SessionState::Ready { .. }),
        "the session is not touched"
    );
    assert_eq!(
        after.drain(16, 20).await.len(),
        1,
        "the accepted inbound is kept"
    );
}

#[tokio::test]
async fn a_lease_loss_hands_over_everything_already_accepted() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut receiver = client(&b, human(), memory());
    let mut sender = client(&a, agent(), memory());
    ready(&mut receiver, 0).await;
    ready(&mut sender, 0).await;
    for n in 0..3 {
        sender
            .send(
                Destination::Broadcast(room()),
                &envelope(&format!("b{n}")),
                0,
            )
            .await
            .expect("published");
        sender.tick(0).await;
    }
    let admin = b
        .admin(BTreeSet::from([AdminCapability::Endpoints]))
        .await
        .expect("admin");
    admin.revoke_endpoint(human()).await.expect("revoked");
    // The ServerState owed at open (LOCAL-CLIENT.md, #175) is taken
    // first: it takes a slot and yields no message.
    assert!(receiver.drain(1, 1).await.is_empty(), "the open-time state");
    // One at a time: the lease notice comes first, the three broadcasts
    // after it, and the facade must take them all before it closes.
    let mut got = Vec::new();
    for t in 1..=4 {
        got.extend(receiver.drain(1, t).await);
    }
    assert_eq!(got.len(), 3, "{got:?}");
    assert!(matches!(
        receiver.session_state(),
        SessionState::Reconnecting { .. }
    ));
}

/// A store with room for ONE 40 KiB body and the recheck's 48 KiB probe
/// once that body is gone, but not for two bodies: SQLite's own
/// `SQLITE_FULL`, not an injected failure.
fn store_with_room_for_one(dir: &std::path::Path) -> HumanStore {
    let path = dir.join("state").join("human.sqlite3");
    drop(
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("create"),
    );
    let pages: u32 = rusqlite::Connection::open(&path)
        .expect("raw")
        .query_row("PRAGMA page_count", [], |r| r.get(0))
        .expect("pages");
    HumanStore::open(
        &path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions {
            max_pages: Some(pages + 16),
        },
    )
    .expect("opens healthy")
}

fn body(text: &str) -> HumanChatV2 {
    envelope(&format!("{text}{}", "z".repeat(40_000)))
}

async fn deliver(from: &impl DataSessionPort, to: &TransportIdentity, id: u8, text: &str) {
    from.send_direct(
        DirectDestination::to_default(to.clone()),
        MessageId::from_bytes([id; 16]),
        Payload::at_ceiling(
            Some(
                MediaType::parse("application/vnd.interweave-human-chat+json;v=2").expect("valid"),
            ),
            serde_json::to_vec(&body(text)).expect("json"),
        )
        .expect("fits"),
    )
    .await
    .expect("accepted by the queue");
}

#[tokio::test]
async fn storage_failing_mid_session_releases_the_held_lease_and_a_recheck_restores_it() {
    // P2-3: a READY session, holding its lease, whose inbound commit meets
    // a full store.
    let dir = common::private_tempdir();
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut receiver = client(&b, human(), store_with_room_for_one(dir.path()));
    ready(&mut receiver, 0).await;
    let from = raw(&a, Some(agent())).await;
    deliver(&from, b.peer(), 1, "first").await;
    let first = receiver.drain(16, 1).await;
    assert_eq!(first.len(), 1, "the first fits");
    deliver(&from, b.peer(), 2, "second").await;
    assert!(
        receiver.drain(16, 2).await.is_empty(),
        "never handed over unstored"
    );
    assert_eq!(receiver.session_state(), &SessionState::StorageDegraded);
    assert_eq!(receiver.diagnostics().dropped_unstored, 1);
    // Released: another session can claim the endpoint now.
    let other = raw(&b, Some(human())).await;
    // Still degraded on a recheck while nothing is freed: the probe is a
    // full-size durable write (HumanStore::recheck_health).
    receiver.recheck(3);
    assert_eq!(receiver.session_state(), &SessionState::StorageDegraded);
    // The person reads the first, which frees its pages.
    receiver
        .store_mut()
        .mark_read(first[0].row, 4)
        .expect("read");
    other.close().await.expect("released");
    receiver.recheck(5);
    assert!(
        matches!(receiver.session_state(), SessionState::Reconnecting { .. }),
        "{:?}",
        receiver.session_state()
    );
    ready(&mut receiver, 6).await;
}

#[tokio::test]
async fn a_degrade_returns_to_refused_and_never_leaves_closed() {
    let (_a, b) = FakeNetwork::pair(node_config(), node_config());
    let holder = raw(&b, Some(human())).await;
    let dir = common::private_tempdir();
    let mut refused = client(&b, human(), store_with_room_for_one(dir.path()));
    refused.tick(0).await;
    assert!(matches!(
        refused.session_state(),
        SessionState::Refused { .. }
    ));
    let kept = refused
        .send(Destination::Broadcast(room()), &body("one"), 1)
        .await
        .expect("the first fits");
    refused.tick(1).await;
    assert_eq!(
        refused
            .send(Destination::Broadcast(room()), &body("two"), 1)
            .await,
        Err(SendError::StorageUnavailable)
    );
    assert_eq!(refused.session_state(), &SessionState::StorageDegraded);
    refused.cancel(kept).expect("frees its pages");
    refused.recheck(2);
    assert_eq!(
        refused.session_state(),
        &SessionState::Refused {
            problem: SessionProblem::EndpointInUse
        },
        "back to Refused, not re-opening on a timer"
    );
    drop(refused);
    holder.close().await.expect("released");

    let dir = common::private_tempdir();
    let mut closed = client(&b, human(), store_with_room_for_one(dir.path()));
    ready(&mut closed, 0).await;
    closed.close().await;
    closed
        .send(Destination::Broadcast(room()), &body("one"), 1)
        .await
        .expect("committed, never sent");
    closed.tick(1).await;
    assert_eq!(
        closed
            .send(Destination::Broadcast(room()), &body("two"), 1)
            .await,
        Err(SendError::StorageUnavailable)
    );
    closed.tick(100_000).await;
    assert_eq!(closed.session_state(), &SessionState::Closed);
}

/// A degrade from a refusal the daemon answered `EndpointUnknown` returns
/// to it still reading as that refusal, so a later endpoint list naming
/// the id enabled acquires the identity again (ADR-0061 decision 5, A
/// 2026-12-26): the node configures no `stranger` endpoint. Mutation:
/// the cause not kept across the degrade -- it reads false at the
/// recovery.
#[tokio::test]
async fn a_degrade_from_endpoint_unknown_returns_to_that_refusal() {
    let (_a, b) = FakeNetwork::pair(node_config(), node_config());
    let dir = common::private_tempdir();
    let stranger = interweave_test_support::endpoint_keys::endpoint_id("stranger");
    let mut refused = client(&b, stranger, store_with_room_for_one(dir.path()));
    refused.tick(0).await;
    assert!(
        refused.refused_endpoint_unknown(),
        "{:?}",
        refused.session_state()
    );
    let kept = refused
        .send(Destination::Broadcast(room()), &body("one"), 1)
        .await
        .expect("the first fits");
    refused.tick(1).await;
    assert_eq!(
        refused
            .send(Destination::Broadcast(room()), &body("two"), 1)
            .await,
        Err(SendError::StorageUnavailable)
    );
    assert_eq!(refused.session_state(), &SessionState::StorageDegraded);
    assert!(!refused.refused_endpoint_unknown(), "degraded");
    refused.cancel(kept).expect("frees its pages");
    refused.recheck(2);
    assert!(
        refused.refused_endpoint_unknown(),
        "{:?}",
        refused.session_state()
    );
}

/// A re-open asked while the store is degraded from `Refused` -- an
/// identity turned on while its store was full -- is not lost: the
/// recovery re-opens and leases, where without the ask it returns to
/// `Refused` (`a_degrade_returns_to_refused_and_never_leaves_closed`, the
/// control). Mutation: `reopen` doing nothing in `StorageDegraded`, as
/// before (back to `Refused`).
#[tokio::test]
async fn a_reopen_while_degraded_from_refused_reopens_at_the_recovery() {
    let (_a, b) = FakeNetwork::pair(node_config(), node_config());
    let holder = raw(&b, Some(human())).await;
    let dir = common::private_tempdir();
    let mut c = client(&b, human(), store_with_room_for_one(dir.path()));
    c.tick(0).await;
    assert!(matches!(c.session_state(), SessionState::Refused { .. }));
    let kept = c
        .send(Destination::Broadcast(room()), &body("one"), 1)
        .await
        .expect("the first fits");
    c.tick(1).await;
    assert_eq!(
        c.send(Destination::Broadcast(room()), &body("two"), 1)
            .await,
        Err(SendError::StorageUnavailable)
    );
    assert_eq!(c.session_state(), &SessionState::StorageDegraded);
    // What refused it is gone, and the re-open is asked while degraded.
    holder.close().await.expect("released");
    c.reopen(2);
    assert_eq!(c.session_state(), &SessionState::StorageDegraded);
    c.cancel(kept).expect("frees its pages");
    c.recheck(2);
    assert!(
        matches!(c.session_state(), SessionState::Reconnecting { .. }),
        "re-opening, not back to Refused: {:?}",
        c.session_state()
    );
    ready(&mut c, 3).await;
}

#[tokio::test]
async fn the_transport_id_is_never_the_application_id_and_times_are_wall_clock() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let held = raw(&b, Some(human())).await;
    let mut sender = client(&a, agent(), memory());
    ready(&mut sender, 0).await;
    let sent = envelope("x");
    a.inject_send(TransportError::Overloaded);
    sender.send(to(b.peer()), &sent, 7).await.expect("row");
    sender.tick(7).await;
    let pending = &sender.store_mut().pending_outbound().expect("read")[0];
    assert_eq!(pending.created_at, WALL_MS, "persisted on the wall clock");
    assert_eq!(pending.last_attempt_at, Some(WALL_MS));
    sender.tick(10_000).await;
    let ids = raw_direct_ids(&held).await;
    assert_eq!(ids.len(), 1);
    assert_ne!(
        ids[0],
        MessageId::parse_hex(&sent.app_message_id).expect("32 hex"),
        "the dedup identity is not the application identity (HUMAN-CHAT.md:38)"
    );
}

#[tokio::test]
async fn an_envelope_a_receiver_would_discard_is_refused_with_no_row() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut sender = client(&a, agent(), memory());
    ready(&mut sender, 0).await;
    let mut bad = envelope("x");
    bad.v = 3;
    assert_eq!(
        sender.send(to(b.peer()), &bad, 0).await,
        Err(SendError::InvalidEnvelope)
    );
    let mut late = envelope("y");
    late.sent_at_ms = Some(u64::MAX);
    assert_eq!(
        sender.send(to(b.peer()), &late, 0).await,
        Err(SendError::InvalidEnvelope)
    );
    assert!(
        sender
            .store_mut()
            .pending_outbound()
            .expect("read")
            .is_empty()
    );
}

#[tokio::test]
async fn a_remote_shutdown_keeps_the_session_and_retries_the_send() {
    // TRANSPORT.md §Error model: a REMOTE shutdown reaches the caller as
    // BackendUnavailable, with this session healthy and holding accepted
    // inbound. The peer is going, not this session: its lease stays, what
    // it holds is handed over as ever, and the send is retried (j288).
    // Mutation: the facade closing the session on any send's
    // BackendUnavailable, as before j288 -- it goes Reconnecting.
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let held = raw(&a, Some(human())).await;
    let mut client_b = client(&b, human(), memory());
    ready(&mut client_b, 0).await;
    deliver(&held, b.peer(), 4, "accepted before the refusal").await;
    b.inject_send(TransportError::BackendUnavailable);
    client_b
        .send(to(a.peer()), &envelope("x"), 1)
        .await
        .expect("row");
    client_b.tick(1).await;
    assert!(
        matches!(client_b.session_state(), SessionState::Ready { .. }),
        "{:?}",
        client_b.session_state()
    );
    assert_eq!(b.open_sessions(), 1, "no re-open: the lease was kept");
    assert_eq!(
        client_b.drain(16, 2).await.len(),
        1,
        "what the live session held, handed over"
    );
    // Not confirmed (the refusal is outcome-unknown) and due again: never
    // held for the person.
    let (OutboundStatus::Unconfirmed {
        next_retry_at: Some(due),
        ..
    }
    | OutboundStatus::Sending {
        next_retry_at: Some(due),
        ..
    }) = last_status(&mut client_b)
    else {
        panic!("retried, never held");
    };
    client_b.tick(due).await;
    assert_eq!(
        last_status(&mut client_b),
        OutboundStatus::Accepted { endpoint: human() },
        "the retry is accepted on the same session"
    );
    assert_eq!(b.open_sessions(), 1);
}

#[tokio::test]
async fn a_send_on_an_ended_session_re_opens_it() {
    // The other side of the probe: BackendUnavailable from a session that
    // has ended -- its runtime gone -- is the session's end, and the
    // facade re-opens. Mutation: taking every send's BackendUnavailable
    // as remote -- it stays Ready over a dead session.
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut client_b = client(&b, human(), memory());
    ready(&mut client_b, 0).await;
    b.stop();
    client_b
        .send(to(a.peer()), &envelope("x"), 1)
        .await
        .expect("row");
    client_b.tick(1).await;
    assert!(
        matches!(client_b.session_state(), SessionState::Reconnecting { .. }),
        "{:?}",
        client_b.session_state()
    );
}

#[tokio::test]
async fn a_send_after_the_lease_was_revoked_is_retried_once_the_lease_is_reclaimed() {
    // A transport EndpointNotRegistered from a configuration that HAS an
    // endpoint means the session's lease went: re-claim and retry, never
    // "not configured" (#167 re-review N1).
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let held = raw(&b, Some(human())).await;
    let mut sender = client(&a, agent(), memory());
    ready(&mut sender, 0).await;
    let admin = a
        .admin(BTreeSet::from([AdminCapability::Endpoints]))
        .await
        .expect("admin");
    admin.revoke_endpoint(agent()).await.expect("revoked");
    // Sent before any drain has read the revocation notice.
    sender
        .send(to(b.peer()), &envelope("x"), 1)
        .await
        .expect("row");
    sender.tick(1).await;
    assert!(
        matches!(
            last_status(&mut sender),
            OutboundStatus::Sending { .. } | OutboundStatus::Unconfirmed { .. }
        ),
        "retried on its own, not parked for the person"
    );
    sender.drain(16, 2).await;
    for now in [10_000, 20_000, 40_000] {
        sender.tick(now).await;
    }
    assert_eq!(
        raw_direct_ids(&held).await.len(),
        1,
        "delivered after the re-claim"
    );
    assert!(
        sender
            .store_mut()
            .pending_outbound()
            .expect("read")
            .is_empty()
    );
}

#[tokio::test]
async fn a_pending_row_that_no_longer_reads_is_counted_not_silently_stalled() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let _held = raw(&b, Some(human())).await;
    let mut sender = client(
        &a,
        agent(),
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("store"),
    );
    ready(&mut sender, 0).await;
    a.inject_send(TransportError::Overloaded);
    sender
        .send(to(b.peer()), &envelope("x"), 0)
        .await
        .expect("row");
    sender.tick(0).await;
    // Corrupted on disk behind the facade's back.
    rusqlite::Connection::open(&path)
        .expect("raw")
        .execute(
            "UPDATE pending_outbound SET destination_peer = 'not a peer id'",
            [],
        )
        .expect("corrupt");
    assert_eq!(sender.diagnostics().pending_unreadable, 0);
    sender.tick(10_000).await;
    assert_eq!(sender.diagnostics().pending_unreadable, 1, "counted");
}

/// The facade over a store file at `path`, ready, its node, and its peer's
/// node with a raw session for its `human` endpoint.
async fn on_file(
    path: &std::path::Path,
) -> (
    Client,
    FakeNode,
    FakeNode,
    interweave_local_client_fake::FakeSession,
) {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let held = raw(&b, Some(human())).await;
    let mut sender = client(
        &a,
        agent(),
        HumanStore::open(
            path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("store"),
    );
    ready(&mut sender, 0).await;
    (sender, a, b, held)
}

/// Corrupt the oldest pending row on disk, behind the facade's back.
fn corrupt_the_oldest(path: &std::path::Path) {
    let changed = rusqlite::Connection::open(path)
        .expect("raw")
        .execute(
            "UPDATE pending_outbound SET destination_peer = 'not a peer id'
              WHERE row_id = (SELECT MIN(row_id) FROM pending_outbound)",
            [],
        )
        .expect("corrupt");
    assert_eq!(changed, 1);
}

/// A row held for the person's attention is not read again by a tick:
/// the row behind it goes, read by its own id, while the held row no
/// longer reads. Mutation: the pass walking the store from its start
/// again -- the held row's read fails, the row behind is not attempted
/// and every tick counts one (the j161 observation: every held row
/// re-read each tick, one row settled per tick). Control: the corrupted
/// row is read when it is a head,
/// `a_pending_row_that_no_longer_reads_is_counted_not_silently_stalled`.
#[tokio::test]
async fn a_row_held_for_attention_is_not_read_again_each_tick() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let (mut sender, a, b, held) = on_file(&path).await;
    a.inject_send(TransportError::UnauthorizedPeer);
    a.inject_send(TransportError::Overloaded);
    let first = sender
        .send(to(b.peer()), &envelope("held"), 0)
        .await
        .expect("row");
    let second = sender
        .send(to(b.peer()), &envelope("behind"), 0)
        .await
        .expect("row");
    sender.tick(0).await;
    sender.tick(1).await;
    let statuses: std::collections::BTreeMap<_, _> = events(&mut sender)
        .into_iter()
        .filter_map(|e| match e {
            ClientEvent::Outbound(u) => Some((u.row, u.status)),
            _ => None,
        })
        .collect();
    assert!(
        matches!(
            statuses.get(&first),
            Some(OutboundStatus::NeedsAttention { .. })
        ),
        "{statuses:?}"
    );
    assert!(
        matches!(
            statuses.get(&second),
            Some(OutboundStatus::Sending { attempts: 1, .. } | OutboundStatus::Unconfirmed { .. })
        ),
        "the row behind was attempted and backs off: {statuses:?}"
    );
    corrupt_the_oldest(&path);
    for now in [100_000, 200_000, 400_000] {
        sender.tick(now).await;
    }
    assert_eq!(sender.diagnostics().pending_unreadable, 0, "never read");
    assert_eq!(raw_direct_ids(&held).await.len(), 1, "the row behind went");
}

/// A head removed from the store behind the facade holds nothing behind
/// it: the row after it in its conversation goes, and nothing is counted.
/// Mutation: the vanished head left as the head -- the row behind is
/// never attempted.
#[tokio::test]
async fn a_head_gone_from_the_store_holds_nothing_behind_it() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let (mut sender, a, b, held) = on_file(&path).await;
    a.inject_send(TransportError::Overloaded);
    sender
        .send(to(b.peer()), &envelope("removed"), 0)
        .await
        .expect("row");
    sender
        .send(to(b.peer()), &envelope("behind"), 0)
        .await
        .expect("row");
    sender.tick(0).await;
    assert!(
        raw_direct_ids(&held).await.is_empty(),
        "the head backed off"
    );
    let removed = rusqlite::Connection::open(&path)
        .expect("raw")
        .execute(
            "DELETE FROM pending_outbound
              WHERE row_id = (SELECT MIN(row_id) FROM pending_outbound)",
            [],
        )
        .expect("delete");
    assert_eq!(removed, 1);
    for now in [100_000, 200_000] {
        sender.tick(now).await;
    }
    assert_eq!(sender.diagnostics().pending_unreadable, 0);
    assert_eq!(raw_direct_ids(&held).await.len(), 1, "the row behind went");
}

/// A conversation's head that no longer reads is counted and holds only
/// its own conversation: another conversation with the same peer goes.
/// Mutation: the pass ending at the failed read -- the other
/// conversation's row is not sent.
#[tokio::test]
async fn a_head_that_no_longer_reads_holds_only_its_conversation() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let (mut sender, a, b, held) = on_file(&path).await;
    a.inject_send(TransportError::Overloaded);
    a.inject_send(TransportError::Overloaded);
    // The peer's default, and its `human` endpoint: two conversations.
    sender
        .send(to(b.peer()), &envelope("default"), 0)
        .await
        .expect("row");
    sender
        .send(
            Destination::Direct {
                peer: b.peer().clone(),
                endpoint: Some(human()),
            },
            &envelope("named"),
            0,
        )
        .await
        .expect("row");
    // One attempt per peer at a time: the first tick sends the default's,
    // the next the named one's; both back off.
    sender.tick(0).await;
    sender.tick(1).await;
    assert!(raw_direct_ids(&held).await.is_empty(), "both backed off");
    corrupt_the_oldest(&path);
    sender.tick(100_000).await;
    assert_eq!(sender.diagnostics().pending_unreadable, 1, "counted");
    assert_eq!(
        raw_direct_ids(&held).await.len(),
        1,
        "the other conversation went"
    );
}

/// A row removed from the store behind the facade is no longer one that
/// may have reached: the retry pass that reads it gone stops counting it,
/// while the other row, attempted and unanswered the same way, stays
/// counted (the control: the count is live, not zero for every row).
/// Mutation: the count taking `may_have_reached` alone -- the gone row is
/// still counted, 2 where 1 is read after the delete.
#[tokio::test]
async fn a_row_gone_from_the_store_is_not_counted_as_may_have_reached() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let (mut sender, a, b, held) = on_file(&path).await;
    // `Timeout` may follow a request that left (`may_have_reached`).
    a.inject_send(TransportError::Timeout);
    a.inject_send(TransportError::Timeout);
    // The peer's default, and its `human` endpoint: two conversations.
    sender
        .send(to(b.peer()), &envelope("removed"), 0)
        .await
        .expect("row");
    let kept = sender
        .send(
            Destination::Direct {
                peer: b.peer().clone(),
                endpoint: Some(human()),
            },
            &envelope("kept"),
            0,
        )
        .await
        .expect("row");
    // One attempt per peer at a time: the first tick sends the default's,
    // the next the named one's; both time out.
    sender.tick(0).await;
    sender.tick(1).await;
    assert!(raw_direct_ids(&held).await.is_empty(), "both timed out");
    assert_eq!(sender.may_have_reached_count(), 2, "control: both counted");
    let removed = rusqlite::Connection::open(&path)
        .expect("raw")
        .execute(
            "DELETE FROM pending_outbound
              WHERE row_id = (SELECT MIN(row_id) FROM pending_outbound)",
            [],
        )
        .expect("delete");
    assert_eq!(removed, 1);
    assert_eq!(
        sender.may_have_reached_count(),
        2,
        "nothing has read the store since: the delete is not yet known"
    );
    // The pass reads the removed head gone, and attempts the other row
    // again, which times out again.
    a.inject_send(TransportError::Timeout);
    sender.tick(100_000).await;
    sender.tick(100_001).await;
    assert!(raw_direct_ids(&held).await.is_empty(), "none delivered");
    assert_eq!(
        sender.may_have_reached_count(),
        1,
        "the gone row is not counted; the other still is"
    );
    assert!(
        matches!(
            events(&mut sender)
                .into_iter()
                .filter_map(|e| match e {
                    ClientEvent::Outbound(u) if u.row == kept => Some(u.status),
                    _ => None,
                })
                .next_back(),
            Some(OutboundStatus::Unconfirmed { .. })
        ),
        "the counted row is the kept one, unconfirmed"
    );
}

/// A binding whose sessions answer a broadcast `Timeout`, as a post whose
/// outcome the session cannot say: a channel post the fake would
/// otherwise publish and settle.
struct BroadcastTimesOut(FakeNode);

struct BroadcastTimesOutSession(interweave_local_client_fake::FakeSession);

impl DataSessionBinding for BroadcastTimesOut {
    type Session = BroadcastTimesOutSession;

    async fn open(
        &self,
        request: SessionRequest,
    ) -> Result<BroadcastTimesOutSession, TransportError> {
        Ok(BroadcastTimesOutSession(self.0.open(request).await?))
    }
}

impl DataSessionPort for BroadcastTimesOutSession {
    fn session(&self) -> &interweave_local_client_api::LocalDataSession {
        self.0.session()
    }

    async fn join(&self, channel: ChannelId) -> Result<(), TransportError> {
        self.0.join(channel).await
    }

    async fn leave(&self, channel: ChannelId) -> Result<(), TransportError> {
        self.0.leave(channel).await
    }

    fn broadcast(
        &self,
        _channel: ChannelId,
        _message: BroadcastMessageV1,
    ) -> impl std::future::Future<Output = Result<(), TransportError>> {
        std::future::ready(Err(TransportError::Timeout))
    }

    async fn send_direct(
        &self,
        destination: DirectDestination,
        message_id: MessageId,
        payload: Payload,
    ) -> Result<EndpointId, TransportError> {
        self.0.send_direct(destination, message_id, payload).await
    }

    async fn events(&self, max: usize) -> Result<Vec<SessionEvent>, TransportError> {
        self.0.events(max).await
    }

    async fn ready(&self) -> Result<(), TransportError> {
        self.0.ready().await
    }

    async fn query_endpoints(
        &self,
        peer: TransportIdentity,
    ) -> Result<interweave_transport_api::EndpointDirectoryV1, TransportError> {
        self.0.query_endpoints(peer).await
    }

    async fn close(self) -> Result<Vec<SessionEvent>, interweave_local_client_api::CloseError> {
        self.0.close().await
    }
}

/// A channel's Leave made through another handle on the store file --
/// another process of the same identity -- deletes this client's pending
/// post to it: the post is no longer counted as one that may have
/// reached once a retry pass reads it gone, and a direct row of the same
/// client, unanswered the same way, stays counted.
/// Mutation: the count taking `may_have_reached` alone -- the removed
/// post is still counted, 2 where 1 is read after the Leave.
#[tokio::test]
async fn a_row_a_leave_through_another_handle_removed_is_not_counted() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let open = || {
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("store")
        .speaking_as(agent())
    };
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let held = raw(&b, Some(human())).await;
    let mut sender = TransportClient::new(
        BroadcastTimesOut(a.clone()),
        a.clone(),
        open(),
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![agent()],
            channels: vec![room()],
            max_payload_bytes: LIMIT,
        },
        wall(),
        0,
    )
    .expect("pending rows read");
    sender.tick(0).await;
    assert!(matches!(sender.session_state(), SessionState::Ready { .. }));
    a.inject_send(TransportError::Timeout);
    sender
        .send(Destination::Broadcast(room()), &envelope("post"), 0)
        .await
        .expect("row");
    let direct = sender
        .send(to(b.peer()), &envelope("direct"), 0)
        .await
        .expect("row");
    // A channel and a peer are different conversations: one pass sends
    // both.
    sender.tick(0).await;
    sender.tick(1).await;
    assert!(
        raw_direct_ids(&held).await.is_empty(),
        "the direct timed out"
    );
    assert_eq!(sender.may_have_reached_count(), 2, "control: both counted");

    // The other process: the identity joined the channel there, and
    // leaves it, as the person confirmed one pending post, one that may
    // have reached the channel.
    let mut other = open();
    other.add_channel_join(&room(), 0).expect("join row");
    let left = other
        .leave_channel(
            &room(),
            LeaveTold {
                pending: 1,
                may_have_reached: 1,
            },
        )
        .expect("left");
    assert!(
        matches!(&left, Left::Done { cancelled } if cancelled.len() == 1),
        "the Leave deleted the post: {left:?}"
    );
    assert_eq!(
        sender.may_have_reached_count(),
        2,
        "nothing has read the store since: the Leave is not yet known"
    );
    a.inject_send(TransportError::Timeout);
    sender.tick(100_000).await;
    sender.tick(100_001).await;
    assert_eq!(
        sender.may_have_reached_count(),
        1,
        "the removed post is not counted; the direct row still is"
    );
    assert!(
        matches!(
            std::iter::from_fn(|| sender.next_event())
                .filter_map(|e| match e {
                    ClientEvent::Outbound(u) if u.row == direct => Some(u.status),
                    _ => None,
                })
                .last(),
            Some(OutboundStatus::Unconfirmed { .. })
        ),
        "the counted row is the direct one, unconfirmed"
    );
}

/// Every unread row, a page at a time.
fn unread_rows(store: &mut HumanStore) -> usize {
    let mut n = 0;
    let mut after = None;
    loop {
        let page = store
            .unread_inbound_page(after, interweave_human_store::PageLimits::default())
            .expect("page");
        n += page.items.len();
        match page.next {
            Some(next) => after = Some(next),
            None => return n,
        }
    }
}

#[tokio::test]
async fn a_snapshot_past_the_cap_is_kept_in_the_store_and_announced() {
    // One session queue's worth is handed over through drain; the rest of
    // the snapshot stays unread in the store, is counted, and the caller
    // is told to re-list (#167 re-review F1, F2; amendment A5).
    let cap = interweave_local_client_api::MAX_EVENT_QUEUE;
    let (a, b) = FakeNetwork::pair(
        node_config(),
        FakeConfig {
            queue_bound: cap,
            ..node_config()
        },
    );
    let mut receiver = client(&b, human(), memory());
    ready(&mut receiver, 0).await;
    let from = raw(&a, Some(agent())).await;
    from.join(room()).await.expect("joined");
    let media = MediaType::parse("application/vnd.interweave-human-chat+json;v=2").expect("valid");
    for n in 0..cap {
        let id = u32::try_from(n).expect("small").to_be_bytes();
        let bytes = serde_json::to_vec(&envelope("d")).expect("json");
        from.send_direct(
            DirectDestination::to_default(b.peer().clone()),
            MessageId::from_bytes([
                id[0], id[1], id[2], id[3], 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ]),
            Payload::at_ceiling(Some(media.clone()), bytes).expect("fits"),
        )
        .await
        .expect("direct queued");
        let bytes = serde_json::to_vec(&envelope("b")).expect("json");
        from.broadcast(
            room(),
            interweave_transport_api::BroadcastMessageV1 {
                message_id: MessageId::from_bytes([
                    id[0], id[1], id[2], id[3], 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                ]),
                sent_at_ms: 0,
                payload: Payload::at_ceiling(Some(media.clone()), bytes).expect("fits"),
            },
        )
        .await
        .expect("broadcast published");
    }
    events(&mut receiver);
    // A lost lease: the facade closes the session, committing what the
    // close hands back. (Not BackendUnavailable: on a live session that is a remote
    // shutdown and closes nothing, j288.)
    b.inject_send(TransportError::EndpointNotRegistered);
    receiver
        .send(to(a.peer()), &envelope("x"), 1)
        .await
        .expect("row");
    receiver.tick(1).await;
    let overflow = u64::try_from(cap).expect("fits");
    assert_eq!(receiver.diagnostics().held_overflow, overflow);
    assert!(
        events(&mut receiver).contains(&ClientEvent::UnreadInStore {
            not_handed_over: overflow
        }),
        "the caller is told to re-list"
    );
    assert_eq!(
        receiver.drain(usize::MAX, 2).await.len(),
        cap,
        "exactly the cap"
    );
    assert!(receiver.drain(usize::MAX, 3).await.is_empty());
    assert_eq!(
        unread_rows(receiver.store_mut()),
        2 * cap,
        "every message is unread in the store, the overflow included"
    );

    // A5 rule 3: cumulative over the facade's life, never reset by a
    // re-open. Re-open, then overflow once more by one.
    receiver.tick(100_000).await;
    assert!(matches!(
        receiver.session_state(),
        SessionState::Ready { .. }
    ));
    for n in 0..cap {
        let id = u32::try_from(n).expect("small").to_be_bytes();
        from.send_direct(
            DirectDestination::to_default(b.peer().clone()),
            MessageId::from_bytes([
                id[0], id[1], id[2], id[3], 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ]),
            Payload::at_ceiling(
                Some(media.clone()),
                serde_json::to_vec(&envelope("again")).expect("json"),
            )
            .expect("fits"),
        )
        .await
        .expect("direct queued");
    }
    // The one row past the cap: the direct queue is full, so it goes as a
    // broadcast.
    from.broadcast(
        room(),
        interweave_transport_api::BroadcastMessageV1 {
            message_id: MessageId::from_bytes([9; 16]),
            sent_at_ms: 0,
            payload: Payload::at_ceiling(
                Some(media.clone()),
                serde_json::to_vec(&envelope("one more")).expect("json"),
            )
            .expect("fits"),
        },
    )
    .await
    .expect("published");
    events(&mut receiver);
    b.inject_send(TransportError::EndpointNotRegistered);
    // To another peer: "x" to a waits out its backoff (nobody holds a's
    // default endpoint), and a later row to a waits behind it (j288).
    let elsewhere = ProfileIdentity::generate()
        .transport_identity()
        .expect("peer id");
    receiver
        .send(to(&elsewhere), &envelope("y"), 100_001)
        .await
        .expect("row");
    receiver.tick(100_001).await;
    let total = overflow + 1;
    assert_eq!(receiver.diagnostics().held_overflow, total);
    assert!(
        events(&mut receiver).contains(&ClientEvent::UnreadInStore {
            not_handed_over: total
        }),
        "the count went on from {overflow}, not from one"
    );
}

#[tokio::test]
async fn a_close_whose_take_meets_a_full_store_degrades_rather_than_reconnects() {
    let dir = common::private_tempdir();
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut receiver = client(&b, human(), store_with_room_for_one(dir.path()));
    ready(&mut receiver, 0).await;
    let from = raw(&a, Some(agent())).await;
    deliver(&from, b.peer(), 1, "first").await;
    deliver(&from, b.peer(), 2, "second").await;
    // Neither drained: what the close hands back -- for a lost lease --
    // commits the first and meets a full store on the second.
    b.inject_send(TransportError::EndpointNotRegistered);
    receiver
        .send(to(a.peer()), &envelope("x"), 1)
        .await
        .expect("a small row fits");
    receiver.tick(1).await;
    assert_eq!(
        receiver.session_state(),
        &SessionState::StorageDegraded,
        "degraded, not merely reconnecting"
    );
}

/// A lost session whose close cannot commit what it hands back degrades
/// even though the store still calls itself healthy: the failed commit
/// decides, not the store's health. The commit fails on a receipt time
/// past what the store can write (`TimestampOutOfRange`), a refusal that
/// leaves the store `Healthy`, unlike the full store above. Mutation:
/// `lose_session` asking only the store's health -- `Reconnecting`.
#[tokio::test]
async fn a_lost_session_whose_remainder_fails_its_commit_degrades_on_a_healthy_store() {
    let clock = Arc::new(std::sync::atomic::AtomicU64::new(WALL_MS));
    let reads = Arc::clone(&clock);
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut receiver = TransportClient::new(
        b.clone(),
        b.clone(),
        memory().speaking_as(human()),
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![human()],
            channels: vec![room()],
            max_payload_bytes: LIMIT,
        },
        Box::new(move || reads.load(std::sync::atomic::Ordering::SeqCst)),
        0,
    )
    .expect("pending rows read");
    ready(&mut receiver, 0).await;
    let from = raw(&a, Some(agent())).await;
    deliver(&from, b.peer(), 1, "first").await;
    // Not drained: the direct reaches the client only as what the close
    // hands back, for the lease the send's answer says is lost.
    b.inject_send(TransportError::EndpointNotRegistered);
    receiver
        .send(to(a.peer()), &envelope("x"), 1)
        .await
        .expect("row");
    clock.store(u64::MAX, std::sync::atomic::Ordering::SeqCst);
    receiver.tick(1).await;
    assert_eq!(
        receiver.store_mut().health(),
        interweave_human_store::StorageHealth::Healthy,
        "the refusal left the store healthy"
    );
    assert_eq!(
        receiver.session_state(),
        &SessionState::StorageDegraded,
        "degraded on the failed commit, not merely reconnecting"
    );
    assert!(
        receiver
            .store_mut()
            .unread_inbound()
            .expect("unread")
            .is_empty(),
        "the remainder's commit failed"
    );
}

/// The close that ends the client, on a store that cannot take all of
/// what the close hands back: there is no state left to degrade, so what
/// the store refused is counted unstored and the client ends `Closed`
/// (`RETENTION.md` §4). The first message fits and is its one unread
/// row; the second meets the full store and has none. Mutation: the
/// commit's refusal not counted in `dropped_unstored` -- zero.
#[tokio::test]
async fn the_final_close_on_a_full_store_counts_the_refused_remainder_and_ends_closed() {
    let dir = common::private_tempdir();
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut receiver = client(&b, human(), store_with_room_for_one(dir.path()));
    ready(&mut receiver, 0).await;
    let from = raw(&a, Some(agent())).await;
    deliver(&from, b.peer(), 1, "first").await;
    deliver(&from, b.peer(), 2, "second").await;
    assert_eq!(receiver.diagnostics().dropped_unstored, 0, "none before");
    receiver.close().await;
    assert_eq!(receiver.session_state(), &SessionState::Closed);
    assert_eq!(
        receiver.diagnostics().dropped_unstored,
        1,
        "the refused message counted unstored"
    );
    let unread = receiver.store_mut().unread_inbound().expect("unread");
    assert_eq!(unread.len(), 1, "only what fitted is a row: {unread:?}");
}

/// A close commits unread what its session's queue still held, which the
/// close hands back (`RETENTION.md` §4, `LOCAL-CLIENT.md`): a stop is no
/// place to drop an admitted message. Nothing is drained before the
/// close, so both messages reach the client only as the close's
/// remainder. As the gap was found a close released the queue unread,
/// and as the hand-over was built the client discarded what its close
/// returned. Mutation: the close's remainder not committed.
#[tokio::test]
async fn a_close_commits_what_the_session_still_held_unread() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut receiver = client(&b, human(), memory());
    ready(&mut receiver, 0).await;
    let from = raw(&a, Some(agent())).await;
    deliver(&from, b.peer(), 1, "first").await;
    deliver(&from, b.peer(), 2, "second").await;
    receiver.close().await;
    assert_eq!(receiver.session_state(), &SessionState::Closed);
    let unread = receiver.store_mut().unread_inbound().expect("unread");
    assert_eq!(
        unread.len(),
        2,
        "both held messages kept unread: {unread:?}"
    );
}

/// An identity's Remove closes its session committing none of what the
/// close hands back: the Remove deletes that identity's messages on the
/// person's confirmed choice (ADR-0061 decision 7; `RETENTION.md` §4).
/// Mutation: `close_for_remove` committing the remainder -- two rows.
#[tokio::test]
async fn a_close_for_remove_commits_none_of_what_it_is_handed() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut receiver = client(&b, human(), memory());
    ready(&mut receiver, 0).await;
    let from = raw(&a, Some(agent())).await;
    deliver(&from, b.peer(), 1, "first").await;
    deliver(&from, b.peer(), 2, "second").await;
    receiver.close_for_remove().await;
    assert_eq!(receiver.session_state(), &SessionState::Closed);
    let unread = receiver.store_mut().unread_inbound().expect("unread");
    assert!(unread.is_empty(), "nothing committed: {unread:?}");
    assert!(
        receiver.drain(16, 1).await.is_empty(),
        "nothing handed over"
    );
    // The lease is free: what the close took is gone, and the endpoint
    // takes a new session.
    let again = raw(&b, Some(human())).await;
    assert!(
        raw_direct_ids(&again).await.is_empty(),
        "the remainder went to the closer, not to the next lease"
    );
}

/// A binding whose sessions fail their join, `accepted` messages from
/// `sender` having been accepted into the session's queue first: the
/// session the facade closes on a failed join holds something worth
/// keeping. With `late`, the join answers only at its second poll: the
/// lease is the session's while the open is still on its way. `failed`
/// counts the joins that got as far as failing.
struct JoinFails {
    node: FakeNode,
    sender: Arc<interweave_local_client_fake::FakeSession>,
    accepted: u8,
    late: bool,
    failed: Arc<std::sync::atomic::AtomicUsize>,
}

struct JoinFailsSession {
    inner: interweave_local_client_fake::FakeSession,
    sender: Arc<interweave_local_client_fake::FakeSession>,
    to: TransportIdentity,
    accepted: u8,
    late: bool,
    failed: Arc<std::sync::atomic::AtomicUsize>,
}

/// Pending once, then ready: an answer on its way that a tick's one poll
/// does not read.
struct Later(bool);

impl std::future::Future for Later {
    type Output = ();

    fn poll(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<()> {
        if self.0 {
            return std::task::Poll::Ready(());
        }
        self.0 = true;
        cx.waker().wake_by_ref();
        std::task::Poll::Pending
    }
}

impl DataSessionBinding for JoinFails {
    type Session = JoinFailsSession;

    async fn open(&self, request: SessionRequest) -> Result<JoinFailsSession, TransportError> {
        Ok(JoinFailsSession {
            inner: self.node.open(request).await?,
            sender: Arc::clone(&self.sender),
            to: self.node.peer().clone(),
            accepted: self.accepted,
            late: self.late,
            failed: Arc::clone(&self.failed),
        })
    }
}

impl DataSessionPort for JoinFailsSession {
    fn session(&self) -> &interweave_local_client_api::LocalDataSession {
        self.inner.session()
    }

    async fn join(&self, _channel: ChannelId) -> Result<(), TransportError> {
        if self.late {
            Later(false).await;
        }
        for id in 0..self.accepted {
            deliver(
                &*self.sender,
                &self.to,
                0x70 + id,
                "accepted before the join failed",
            )
            .await;
        }
        self.failed
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Err(TransportError::BackendUnavailable)
    }

    async fn leave(&self, channel: ChannelId) -> Result<(), TransportError> {
        self.inner.leave(channel).await
    }

    async fn broadcast(
        &self,
        channel: ChannelId,
        message: BroadcastMessageV1,
    ) -> Result<(), TransportError> {
        self.inner.broadcast(channel, message).await
    }

    async fn send_direct(
        &self,
        destination: DirectDestination,
        message_id: MessageId,
        payload: Payload,
    ) -> Result<EndpointId, TransportError> {
        self.inner
            .send_direct(destination, message_id, payload)
            .await
    }

    async fn events(&self, max: usize) -> Result<Vec<SessionEvent>, TransportError> {
        self.inner.events(max).await
    }

    async fn ready(&self) -> Result<(), TransportError> {
        self.inner.ready().await
    }

    async fn query_endpoints(
        &self,
        peer: TransportIdentity,
    ) -> Result<interweave_transport_api::EndpointDirectoryV1, TransportError> {
        self.inner.query_endpoints(peer).await
    }

    async fn close(self) -> Result<Vec<SessionEvent>, interweave_local_client_api::CloseError> {
        self.inner.close().await
    }
}

/// A receiver on [`JoinFails`] over `store`, its join failing after
/// `accepted` messages reached its queue.
async fn on_a_failing_join(
    accepted: u8,
    store: HumanStore,
) -> TransportClient<JoinFails, FakeNode> {
    on_a_join(accepted, store, false).await.0
}

/// As [`on_a_failing_join`], the join answering `late` if asked, with the
/// count of joins that got as far as failing.
async fn on_a_join(
    accepted: u8,
    store: HumanStore,
    late: bool,
) -> (
    TransportClient<JoinFails, FakeNode>,
    Arc<std::sync::atomic::AtomicUsize>,
) {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let sender = Arc::new(raw(&a, Some(agent())).await);
    let failed = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let client = TransportClient::new(
        JoinFails {
            node: b.clone(),
            sender,
            accepted,
            late,
            failed: Arc::clone(&failed),
        },
        b,
        store.speaking_as(human()),
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![human()],
            channels: vec![room()],
            max_payload_bytes: LIMIT,
        },
        wall(),
        0,
    )
    .expect("pending rows read");
    (client, failed)
}

/// A session closed on a failed join had leased the endpoint, so its
/// queue can hold a message accepted between the lease and the failure:
/// that close's remainder is committed unread too, and handed over at the
/// next drain. Mutation: the failed join's close discarding what it is
/// handed -- no row.
#[tokio::test]
async fn a_session_closed_on_a_failed_join_commits_what_its_close_hands_back() {
    let mut receiver = on_a_failing_join(1, memory()).await;
    receiver.tick(0).await;
    assert!(
        matches!(receiver.session_state(), SessionState::Reconnecting { .. }),
        "the join failed: {:?}",
        receiver.session_state()
    );
    let unread = receiver.store_mut().unread_inbound().expect("unread");
    assert_eq!(unread.len(), 1, "the accepted message kept: {unread:?}");
    assert_eq!(receiver.drain(16, 1).await.len(), 1, "and handed over");
}

/// A failed join whose close hands back more than the store can commit
/// degrades on that tick, as any other inbound the store cannot take
/// does (`RETENTION.md` §4), and is not merely retried. Mutation: the
/// open's store failure ignored -- `Reconnecting` with the join's cause.
#[tokio::test]
async fn a_failed_join_whose_remainder_meets_a_full_store_degrades_at_once() {
    let dir = common::private_tempdir();
    let mut receiver = on_a_failing_join(2, store_with_room_for_one(dir.path())).await;
    receiver.tick(0).await;
    assert_eq!(
        receiver.session_state(),
        &SessionState::StorageDegraded,
        "degraded, not reconnecting"
    );
    assert_eq!(
        receiver.diagnostics().dropped_unstored,
        1,
        "the one the store could not take is counted"
    );
}

/// The same, the failed join answered after the tick that asked it: the
/// open is held across ticks, and the tick that reads its failure
/// commits what the join's close handed back, and degrades on a full
/// store. Mutation: the tick discarding the failed open's remainder --
/// `Reconnecting`, nothing counted.
#[tokio::test]
async fn a_failed_join_read_at_a_later_tick_commits_its_remainder_and_degrades_on_a_full_store() {
    let dir = common::private_tempdir();
    let (mut receiver, failed) = on_a_join(2, store_with_room_for_one(dir.path()), true).await;
    receiver.tick(0).await;
    assert_eq!(
        failed.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "control: the join is still on its way"
    );
    assert!(
        matches!(
            receiver.session_state(),
            SessionState::Reconnecting { attempt: 0, .. }
        ),
        "{:?}",
        receiver.session_state()
    );
    receiver.tick(1).await;
    assert_eq!(failed.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(
        receiver.session_state(),
        &SessionState::StorageDegraded,
        "degraded, not reconnecting"
    );
    assert_eq!(receiver.diagnostics().dropped_unstored, 1);
}

/// A failed join still on its way at the final close is finished by it,
/// and what the join's close handed back is committed unread, as for a
/// held session's close. Mutation: the close dropping a failed open's
/// remainder -- no row.
#[tokio::test]
async fn a_failed_join_finished_by_the_close_commits_what_its_close_hands_back() {
    let (mut receiver, failed) = on_a_join(1, memory(), true).await;
    receiver.tick(0).await;
    assert_eq!(
        failed.load(std::sync::atomic::Ordering::SeqCst),
        0,
        "control: the join is still on its way"
    );
    receiver.close().await;
    assert_eq!(failed.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(receiver.session_state(), &SessionState::Closed);
    let unread = receiver.store_mut().unread_inbound().expect("unread");
    assert_eq!(unread.len(), 1, "the accepted message kept: {unread:?}");
}

/// A Remove's close finishes a failed join still on its way, as the
/// final close does, and commits none of what the join's close handed
/// back. Mutation: `close_for_remove` finishing the open with
/// `Remainder::Commit` -- a row.
#[tokio::test]
async fn a_failed_join_finished_by_a_close_for_remove_commits_none_of_it() {
    let (mut receiver, failed) = on_a_join(1, memory(), true).await;
    receiver.tick(0).await;
    receiver.close_for_remove().await;
    assert_eq!(
        failed.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "the open was finished, not dropped"
    );
    assert_eq!(receiver.session_state(), &SessionState::Closed);
    let unread = receiver.store_mut().unread_inbound().expect("unread");
    assert!(unread.is_empty(), "nothing committed: {unread:?}");
}

#[tokio::test]
async fn a_fabricated_row_id_is_refused_by_retry_and_cancel() {
    let (a, _b) = FakeNetwork::pair(node_config(), node_config());
    let mut sender = client(&a, agent(), memory());
    let made_up = interweave_human_core::RowId::from_stored(4_242);
    assert_eq!(
        sender.retry(made_up, 0),
        Err(interweave_human_transport_client::RowError::NoSuchRow)
    );
    assert_eq!(
        sender.cancel(made_up).err(),
        Some(interweave_human_transport_client::RowError::NoSuchRow)
    );
}

/// The runtime's pushed state reaches the connectivity indicator at the
/// next drain, with no admin status asked: the runtime stopping reads as
/// offline at once.
#[tokio::test]
async fn the_runtimes_pushed_state_reaches_connectivity_without_the_admin_port() {
    let (a, _b) = FakeNetwork::pair(node_config(), node_config());
    let mut c = client(&a, human(), memory());
    ready(&mut c, 0).await;
    let _ = c.drain(16, 1).await;
    let _ = events(&mut c);
    a.set_health(interweave_transport_api::Health::Unavailable);
    // Drained at a time before the admin port is asked again.
    let _ = c.drain(16, 2).await;
    assert!(
        events(&mut c).contains(&ClientEvent::Connectivity(Connectivity::Offline)),
        "offline, from the pushed state"
    );
    assert_eq!(c.connectivity(), Connectivity::Offline);
}

/// A path change to a peer this session has a route to is one route
/// indicator event, its newest path: no message, no disconnection.
#[tokio::test]
async fn a_path_change_is_the_peers_newest_path_and_nothing_else() {
    use interweave_transport_api::PeerPath;
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut sender = client(&a, agent(), memory());
    let mut receiver = client(&b, human(), memory());
    ready(&mut sender, 0).await;
    ready(&mut receiver, 0).await;
    sender
        .send(to(b.peer()), &envelope("a route"), 0)
        .await
        .expect("sent");
    sender.tick(0).await;
    assert_eq!(receiver.drain(16, 1).await.len(), 1, "the route is there");
    let _ = events(&mut receiver);
    b.path_changed(a.peer(), PeerPath::Relayed, PeerPath::Direct, "dcutr", 5);
    b.path_changed(
        a.peer(),
        PeerPath::Direct,
        PeerPath::Relayed,
        "direct_lost",
        6,
    );
    b.path_changed(a.peer(), PeerPath::Relayed, PeerPath::Direct, "dcutr", 7);
    let got = receiver.drain(16, 2).await;
    assert!(got.is_empty(), "no message: {got:?}");
    let raised = events(&mut receiver);
    assert_eq!(
        raised,
        [ClientEvent::PeerPath {
            peer: a.peer().clone(),
            path: PeerPath::Direct,
        }],
        "one event, the newest path"
    );
}

/// A route that begins over a relay is said at once, with nothing before
/// it (`route_established`), and a routed peer's return after a
/// disconnection is said again (`reconnected`): the indicator is set from
/// the first message and comes back with the peer, behind its
/// disconnection.
#[tokio::test]
async fn a_route_begun_or_returned_with_no_previous_path_is_the_peers_path() {
    use interweave_transport_api::PeerPath;
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut sender = client(&a, agent(), memory());
    let mut receiver = client(&b, human(), memory());
    ready(&mut sender, 0).await;
    ready(&mut receiver, 0).await;
    b.connected(a.peer(), PeerPath::Relayed);
    let _ = events(&mut receiver);
    sender
        .send(to(b.peer()), &envelope("the first message"), 0)
        .await
        .expect("sent");
    sender.tick(0).await;
    assert_eq!(receiver.drain(16, 1).await.len(), 1, "the route begins");
    assert_eq!(
        events(&mut receiver),
        [ClientEvent::PeerPath {
            peer: a.peer().clone(),
            path: PeerPath::Relayed,
        }],
        "the path the route began on"
    );
    b.disconnected(a.peer());
    b.connected(a.peer(), PeerPath::Relayed);
    assert!(receiver.drain(16, 2).await.is_empty(), "no message");
    assert_eq!(
        events(&mut receiver),
        [
            ClientEvent::PeerDisconnected {
                peer: a.peer().clone(),
            },
            ClientEvent::PeerPath {
                peer: a.peer().clone(),
                path: PeerPath::Relayed,
            },
        ],
        "the return, behind the disconnection"
    );
}

/// An admin binding over a fake node that records the capabilities each
/// connection asked for: what a trust call holds, said by the port it
/// opened rather than by the facade's word.
#[derive(Clone)]
struct Recording {
    node: FakeNode,
    asked: Arc<Mutex<Vec<BTreeSet<AdminCapability>>>>,
}

impl AdminBinding for Recording {
    type Admin = <FakeNode as AdminBinding>::Admin;

    fn admin(
        &self,
        capabilities: BTreeSet<AdminCapability>,
    ) -> impl std::future::Future<Output = Result<Self::Admin, TransportError>> + Send {
        self.asked
            .lock()
            .expect("the record")
            .push(capabilities.clone());
        let node = self.node.clone();
        async move { node.admin(capabilities).await }
    }
}

fn trusting(node: &FakeNode) -> (TransportClient<FakeNode, Recording>, Recording) {
    let recording = Recording {
        node: node.clone(),
        asked: Arc::default(),
    };
    let client = TransportClient::new(
        node.clone(),
        recording.clone(),
        memory(),
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![human()],
            channels: Vec::new(),
            max_payload_bytes: LIMIT,
        },
        wall(),
        0,
    )
    .expect("an empty store");
    (client, recording)
}

/// An identity whose own session never opened (one that reads no status
/// either) still names the node's peer as its trust list's local peer
/// when another client of the node, sharing the cell, learned it: the
/// node is one, so is its `PeerId`; without the cell the list names none
/// and the node's own peer cannot be told from any other.
#[tokio::test]
async fn a_client_without_a_session_names_the_peer_another_learned() {
    let (a, _b) = FakeNetwork::pair(node_config(), node_config());
    let cell = NodePeer::new();
    let mut first = client(&a, human(), memory())
        .seeding(FirstSeed::new(human()))
        .sharing_node_peer(cell.clone());
    let added = client(&a, human(), memory())
        .without_status()
        .seeding(FirstSeed::new(human()))
        .sharing_node_peer(cell.clone());

    let before = added.identity_trust().await.expect("the set");
    assert_eq!(before.local_peer, None, "nobody has learned it yet");

    ready(&mut first, 0).await;
    let after = added.identity_trust().await.expect("the set");
    assert_eq!(after.local_peer, Some(a.peer().clone()));
    assert_eq!(cell.get(), Some(a.peer().clone()));
}

/// The identity's trust as the daemon holds it, this node's own peer
/// beside it, once a session or a status read learned it; a change is
/// read back. A revoke for the identity changes its set alone: the
/// operator's list still holds the peer, so nothing closes and the open
/// session is told no `PeerDisconnected`, while the peer's direct to that
/// identity is refused and its direct to another endpoint is delivered
/// (`LOCAL-IPC.md`, the endpoint dimension, A 2026-11-19).
#[tokio::test]
async fn trust_is_read_allowed_and_revoked_and_read_back() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut me = client(&a, human(), memory()).seeding(FirstSeed::new(human()));
    ready(&mut me, 0).await;
    let _ = events(&mut me);

    let read = me.identity_trust().await.expect("the identity's trust");
    assert_eq!(
        read,
        TrustList {
            local_peer: Some(a.peer().clone()),
            // Seeded: every row of the identity's own set is its own.
            allowed: vec![TrustRow::added_here(b.peer().clone())],
        }
    );

    let stranger = ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer");
    let after = me
        .set_identity_trust(stranger.clone(), true)
        .await
        .expect("allowed");
    assert!(
        after
            .allowed
            .contains(&TrustRow::added_here(stranger.clone())),
        "read back with it: {after:?}"
    );

    let after = me
        .set_identity_trust(b.peer().clone(), false)
        .await
        .expect("revoked");
    assert!(!after.allows(b.peer()), "read back without it: {after:?}");
    assert_eq!(
        a.operator_list(),
        vec![b.peer().clone()],
        "the operator's list is neither the allow's nor the revoke's"
    );
    let _ = me.drain(16, 1).await;
    assert!(
        !events(&mut me).contains(&ClientEvent::PeerDisconnected {
            peer: b.peer().clone()
        }),
        "another set holds the peer: nothing closed"
    );
    let _held = raw(&a, Some(agent())).await;
    let from_b = raw(&b, Some(agent())).await;
    let send = |endpoint: EndpointId, n: u8| {
        from_b.send_direct(
            DirectDestination {
                peer: a.peer().clone(),
                endpoint: Some(endpoint),
            },
            MessageId::from_bytes([n; 16]),
            Payload::new(
                Some(MediaType::parse("text/plain").expect("valid")),
                b"x".to_vec(),
                LIMIT,
            )
            .expect("bounds"),
        )
    };
    assert_eq!(
        send(human(), 1).await,
        Err(TransportError::RemoteEndpointUnavailable),
        "the identity's route is refused to the peer"
    );
    assert_eq!(
        send(agent(), 2).await,
        Ok(agent()),
        "another endpoint's is not"
    );
}

/// A peer no other set holds -- the operator's list let go of it first,
/// and no other endpoint has a set -- is closed by the identity's revoke:
/// its last set let go, and the open session is told.
#[tokio::test]
async fn revoking_a_peer_no_other_set_holds_disconnects_it() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut me = client(&a, human(), memory()).seeding(FirstSeed::new(human()));
    ready(&mut me, 0).await;
    assert!(me.identity_trust().await.expect("read").allows(b.peer()));
    let operator = a
        .admin(BTreeSet::from([AdminCapability::Trust]))
        .await
        .expect("a port");
    assert_eq!(
        operator.set_trust(b.peer().clone(), false).await,
        Ok(TrustChange::Set)
    );
    let _ = me.drain(16, 1).await;
    let _ = events(&mut me);
    let after = me
        .set_identity_trust(b.peer().clone(), false)
        .await
        .expect("revoked");
    assert!(!after.allows(b.peer()));
    let _ = me.drain(16, 2).await;
    assert!(
        events(&mut me).contains(&ClientEvent::PeerDisconnected {
            peer: b.peer().clone()
        }),
        "the last set let go: the session was told"
    );
}

/// No trust act of the facade reads or writes the operator's list: a
/// read, an allow, a revoke, a refused set and a failing one each name
/// the identity's endpoint (architect-cto's ruling 1, 2026-11-26).
#[tokio::test]
async fn no_trust_call_reads_or_writes_the_operators_list() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let me = client(&a, agent(), memory()).seeding(FirstSeed::new(human()));
    let stranger = ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer");
    let _ = me.identity_trust().await.expect("read");
    let _ = me
        .set_identity_trust(stranger.clone(), true)
        .await
        .expect("allowed");
    let _ = me
        .set_identity_trust(stranger, false)
        .await
        .expect("revoked");
    let _ = me.set_identity_trust(b.peer().clone(), false).await;
    let _ = me.set_identity_trust(a.peer().clone(), true).await;
    let unknown = client(&a, endpoint_id("ghost"), memory());
    let _ = unknown.identity_trust().await;
    assert_eq!(a.operator_trust_calls(), 0, "{:?}", a.trust_log());
    assert!(
        a.trust_log().iter().all(|(_, call)| match call {
            FakeTrustCall::EndpointRead(endpoint, _) | FakeTrustCall::EndpointSet(endpoint, ..) => {
                *endpoint == agent() || *endpoint == endpoint_id("ghost")
            }
            FakeTrustCall::Seed(endpoint) => *endpoint == human(),
            FakeTrustCall::OperatorRead | FakeTrustCall::OperatorSet(..) => false,
        }),
        "every act names the identity it is made as: {:?}",
        a.trust_log()
    );
}

/// Each trust connection -- a read's, a write's -- asks the first
/// identity's seed before anything else on it, though the client speaks
/// as another identity.
#[tokio::test]
async fn every_trust_connection_seeds_the_first_identity_before_it_reads_or_writes() {
    let (a, _b) = FakeNetwork::pair(node_config(), node_config());
    let me = client(&a, agent(), memory()).seeding(FirstSeed::new(human()));
    let stranger = ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer");
    let _ = me.identity_trust().await.expect("read");
    let _ = me
        .set_identity_trust(stranger, true)
        .await
        .expect("allowed");
    let log = a.trust_log();
    let ports: BTreeSet<u64> = log.iter().map(|(port, _)| *port).collect();
    assert_eq!(ports.len(), 2, "one connection per act: {log:?}");
    for port in ports {
        let calls: Vec<&FakeTrustCall> = log
            .iter()
            .filter(|(on, _)| *on == port)
            .map(|(_, call)| call)
            .collect();
        assert_eq!(
            calls.first(),
            Some(&&FakeTrustCall::Seed(human())),
            "the seed first: {calls:?}"
        );
        assert_eq!(
            calls
                .iter()
                .filter(|call| matches!(call, FakeTrustCall::Seed(_)))
                .count(),
            1,
            "once per connection: {calls:?}"
        );
    }
}

/// An added identity is never seeded -- not with a set given at its add,
/// not with none -- only the first: its acts carry its own endpoint, and
/// the seed names the first's.
#[tokio::test]
async fn an_added_identity_is_never_seeded() {
    for given in [true, false] {
        let (a, b) = FakeNetwork::pair(node_config(), node_config());
        if given {
            a.give_own_set(agent(), [], []);
        }
        let seed = FirstSeed::new(human());
        let me = client(&a, agent(), memory()).seeding(seed.clone());
        let read = me.identity_trust().await.expect("read");
        assert_eq!(read.allows(b.peer()), !given, "{read:?}");
        let _ = me
            .set_identity_trust(b.peer().clone(), true)
            .await
            .expect("allowed");
        assert!(
            a.seeds().iter().all(|(endpoint, _)| *endpoint == human()),
            "{:?}",
            a.seeds()
        );
        assert!(
            !a.trust_log()
                .iter()
                .any(|(_, call)| *call == FakeTrustCall::Seed(agent())),
            "{:?}",
            a.trust_log()
        );
        assert!(seed.answered());
    }
}

/// A seed that fails draws no state: the read and the write after it on
/// the same connection answer what they answer without one, still for
/// the identity's endpoint, and `answered` stays false until a seed is
/// answered -- here `present`, since the write made the set.
#[tokio::test]
async fn a_failed_seed_changes_nothing_the_read_or_the_write_says() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let seed = FirstSeed::new(human());
    let failing = faulty_client(
        &a,
        FaultyBinding {
            seed: Some(TransportError::BackendUnavailable),
            ..FaultyBinding::clean(&a)
        },
    )
    .seeding(seed.clone());
    let read = failing.identity_trust().await.expect("read");
    assert_eq!(
        read.allowed,
        vec![TrustRow::configured(b.peer().clone())],
        "the inherited set, as read with no seed"
    );
    assert!(!seed.answered());
    let stranger = ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer");
    let after = failing
        .set_identity_trust(stranger.clone(), true)
        .await
        .expect("allowed");
    assert!(
        after.allows(&stranger) && after.allows(b.peer()),
        "{after:?}"
    );
    assert!(!seed.answered(), "still no seed answered");
    assert!(a.seeds().is_empty());
    let me = client(&a, human(), memory()).seeding(seed.clone());
    let _ = me.identity_trust().await.expect("read");
    assert_eq!(
        a.seeds(),
        vec![(human(), interweave_local_client_api::TrustSeed::Present)]
    );
    assert!(seed.answered(), "present is an answer");
}

/// The person's view is the peers BOTH members hold: a peer one member
/// alone holds is not listed, and trusting it writes it into both.
#[tokio::test]
async fn a_peer_one_member_alone_holds_is_not_listed_and_trusting_it_writes_both() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let half = ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer");
    a.give_own_set(
        human(),
        [b.peer().clone(), half.clone()],
        [b.peer().clone()],
    );
    let me = client(&a, human(), memory());
    let read = me.identity_trust().await.expect("read");
    assert_eq!(read.allowed, vec![TrustRow::added_here(b.peer().clone())]);
    let after = me
        .set_identity_trust(half.clone(), true)
        .await
        .expect("allowed");
    assert!(after.allows(&half), "{after:?}");
    let port = a
        .admin(BTreeSet::from([AdminCapability::Trust]))
        .await
        .expect("a port");
    for direction in interweave_local_client_api::TrustDirection::ALL {
        let view = port.endpoint_trust(human(), direction).await.expect("read");
        assert!(
            view.allowed.iter().any(|row| row.peer == half),
            "{direction:?}: {view:?}"
        );
    }
}

/// An identity no entry of the daemon holds is `EndpointUnknown`, and a
/// page without its `set` is refused by `ipc-client` as `Internal`
/// (`admin.rs`'s `endpoint_trust_pages`): both are `Internal` to the
/// person, a read and a write alike -- never the operator's list read in
/// its place.
#[tokio::test]
async fn an_unknown_endpoint_or_a_page_without_its_set_is_internal() {
    let (a, _b) = FakeNetwork::pair(node_config(), node_config());
    let unknown = client(&a, endpoint_id("ghost"), memory());
    assert_eq!(unknown.identity_trust().await, Err(TrustProblem::Internal));
    let stranger = ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer");
    assert_eq!(
        unknown.set_identity_trust(stranger, true).await,
        Err(TrustSetFailure::NotMade(TrustProblem::Internal))
    );
    let pageless = faulty_client(
        &a,
        FaultyBinding {
            read: Some(TransportError::Internal),
            ..FaultyBinding::clean(&a)
        },
    );
    assert_eq!(pageless.identity_trust().await, Err(TrustProblem::Internal));
    assert_eq!(a.operator_trust_calls(), 0);
}

/// This profile's own identity is never a peer to trust: the daemon's
/// refusal is one the person can act on, and nothing changed.
#[tokio::test]
async fn trusting_this_profiles_own_identity_is_refused() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let (settings, _) = trusting(&a);
    assert_eq!(
        settings.set_identity_trust(a.peer().clone(), true).await,
        Err(TrustSetFailure::NotMade(TrustProblem::Refused))
    );
    assert_eq!(
        settings
            .identity_trust()
            .await
            .expect("the identity's trust")
            .allowed,
        vec![TrustRow::configured(b.peer().clone())]
    );
}

/// Every connection a trust call opens holds `admin.trust` and nothing
/// else, and one is opened per call: no trust authority is held between
/// a person's settings actions, and none rides the status connection.
#[tokio::test]
async fn a_trust_call_opens_a_connection_holding_admin_trust_alone() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let (mut settings, recording) = trusting(&a);
    let _ = settings
        .identity_trust()
        .await
        .expect("the identity's trust");
    let _ = settings
        .set_identity_trust(b.peer().clone(), true)
        .await
        .expect("a no-op allow");
    let trust_only = BTreeSet::from([AdminCapability::Trust]);
    assert_eq!(
        *recording.asked.lock().expect("the record"),
        vec![trust_only.clone(), trust_only],
        "one connection per call, each holding admin.trust alone"
    );
    // Control: the facade's own status read asks for status alone.
    settings.tick(0).await;
    assert_eq!(
        recording.asked.lock().expect("the record").last(),
        Some(&BTreeSet::from([AdminCapability::Status])),
    );
}

/// An admin port over a fake node's that fails the seed, the set, or a
/// read -- every read, or the read-back after the set -- with a chosen
/// error: the failures a fake never produces.
struct Faulty {
    inner: <FakeNode as AdminBinding>::Admin,
    /// Every read fails with it, as a daemon below 3.0 answers one.
    read: Option<TransportError>,
    set: Option<TransportError>,
    read_back: Option<TransportError>,
    seed: Option<TransportError>,
    /// The set is refused `superseded`, writing nothing (IPC 2.10).
    superseded: bool,
    set_called: std::sync::atomic::AtomicBool,
}

impl AdminPort for Faulty {
    fn port(&self) -> &interweave_local_client_api::LocalAdminPort {
        self.inner.port()
    }
    async fn status(&self) -> Result<interweave_local_client_api::AdminStatus, TransportError> {
        self.inner.status().await
    }
    async fn leases(
        &self,
    ) -> Result<Vec<interweave_local_client_api::EndpointAdminView>, TransportError> {
        self.inner.leases().await
    }
    async fn revoke_endpoint(&self, endpoint: EndpointId) -> Result<(), TransportError> {
        self.inner.revoke_endpoint(endpoint).await
    }
    async fn set_endpoint_enabled(
        &self,
        endpoint: EndpointId,
        enabled: bool,
    ) -> Result<Option<interweave_local_client_api::Generation>, TransportError> {
        self.inner.set_endpoint_enabled(endpoint, enabled).await
    }
    async fn set_default_endpoint(
        &self,
        endpoint: Option<EndpointId>,
    ) -> Result<(), TransportError> {
        self.inner.set_default_endpoint(endpoint).await
    }
    async fn trust(&self) -> Result<interweave_local_client_api::TrustAdminView, TransportError> {
        self.inner.trust().await
    }
    async fn set_trust(
        &self,
        peer: TransportIdentity,
        allowed: bool,
    ) -> Result<TrustChange, TransportError> {
        self.inner.set_trust(peer, allowed).await
    }
    async fn endpoint_trust(
        &self,
        endpoint: EndpointId,
        direction: interweave_local_client_api::TrustDirection,
    ) -> Result<interweave_local_client_api::EndpointTrustView, TransportError> {
        if let Some(error) = self.read {
            return Err(error);
        }
        if self.set_called.load(std::sync::atomic::Ordering::SeqCst)
            && let Some(error) = self.read_back
        {
            return Err(error);
        }
        self.inner.endpoint_trust(endpoint, direction).await
    }
    async fn set_endpoint_trust(
        &self,
        endpoint: EndpointId,
        peer: TransportIdentity,
        allowed: bool,
    ) -> Result<TrustChange, TransportError> {
        if let Some(error) = self.set {
            return Err(error);
        }
        self.set_called
            .store(true, std::sync::atomic::Ordering::SeqCst);
        if self.superseded {
            return Ok(TrustChange::Refused(TrustRefusal::Superseded));
        }
        self.inner.set_endpoint_trust(endpoint, peer, allowed).await
    }
    async fn seed_endpoint_trust(
        &self,
        endpoint: EndpointId,
    ) -> Result<interweave_local_client_api::TrustSeed, TransportError> {
        if let Some(error) = self.seed {
            return Err(error);
        }
        self.inner.seed_endpoint_trust(endpoint).await
    }
    async fn shutdown(&self, grace: std::time::Duration) -> Result<(), TransportError> {
        self.inner.shutdown(grace).await
    }
}

#[derive(Clone)]
struct FaultyBinding {
    node: FakeNode,
    read: Option<TransportError>,
    set: Option<TransportError>,
    read_back: Option<TransportError>,
    seed: Option<TransportError>,
    superseded: bool,
}

impl FaultyBinding {
    /// No fault: each test names the one it wants.
    fn clean(node: &FakeNode) -> Self {
        Self {
            node: node.clone(),
            read: None,
            set: None,
            read_back: None,
            seed: None,
            superseded: false,
        }
    }
}

impl AdminBinding for FaultyBinding {
    type Admin = Faulty;

    fn admin(
        &self,
        capabilities: BTreeSet<AdminCapability>,
    ) -> impl std::future::Future<Output = Result<Faulty, TransportError>> + Send {
        let this = self.clone();
        async move {
            Ok(Faulty {
                inner: this.node.admin(capabilities).await?,
                read: this.read,
                set: this.set,
                read_back: this.read_back,
                seed: this.seed,
                superseded: this.superseded,
                set_called: std::sync::atomic::AtomicBool::new(false),
            })
        }
    }
}

/// A client speaking as `human` whose admin connections are `binding`'s.
fn faulty_client(
    node: &FakeNode,
    binding: FaultyBinding,
) -> TransportClient<FakeNode, FaultyBinding> {
    TransportClient::new(
        node.clone(),
        binding,
        memory(),
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![human()],
            channels: Vec::new(),
            max_payload_bytes: LIMIT,
        },
        wall(),
        0,
    )
    .expect("an empty store")
}

/// A trust change's failure says whether it was made, by where it failed:
/// a set refused before anything left was not made; one that failed after
/// it may have reached the daemon is unconfirmed; one whose read-back
/// alone failed was made -- and the daemon holds it.
#[tokio::test]
async fn a_trust_failure_says_whether_the_change_was_made() {
    for (set, read_back, superseded, expected, made) in [
        (
            Some(TransportError::CapabilityDenied),
            None,
            false,
            TrustSetFailure::NotMade(TrustProblem::NotPermitted),
            false,
        ),
        (
            Some(TransportError::Timeout),
            None,
            false,
            TrustSetFailure::Unconfirmed(TrustProblem::Unavailable),
            false,
        ),
        (
            None,
            Some(TransportError::BackendUnavailable),
            false,
            TrustSetFailure::MadeNotReadBack(TrustProblem::Unavailable),
            true,
        ),
        // Refused because a later admin connection's change stands:
        // nothing written, and no list read back as this change's.
        (None, None, true, TrustSetFailure::Superseded, false),
    ] {
        let (a, _b) = FakeNetwork::pair(node_config(), node_config());
        let client = faulty_client(
            &a,
            FaultyBinding {
                set,
                read_back,
                superseded,
                ..FaultyBinding::clean(&a)
            },
        );
        let stranger = ProfileIdentity::generate()
            .transport_identity()
            .expect("a peer");
        assert_eq!(
            client.set_identity_trust(stranger.clone(), true).await,
            Err(expected)
        );
        let (settings, _) = trusting(&a);
        let held = settings
            .identity_trust()
            .await
            .expect("the identity's trust");
        assert_eq!(held.allows(&stranger), made, "{expected:?}");
    }
}

/// A daemon that does not speak trust's version -- one below IPC 3.0
/// answers the endpoint read `ProtocolUnsupported` -- reads as
/// `Incompatible`, the cause the person can act on, never the generic
/// failure; a change made there is reported made but not read back, under
/// the same cause.
#[tokio::test]
async fn a_daemon_without_trusts_version_reads_as_incompatible() {
    let (a, _b) = FakeNetwork::pair(node_config(), node_config());
    let client = faulty_client(
        &a,
        FaultyBinding {
            read: Some(TransportError::ProtocolUnsupported),
            ..FaultyBinding::clean(&a)
        },
    );
    assert_eq!(
        client.identity_trust().await,
        Err(TrustProblem::Incompatible)
    );
    let stranger = ProfileIdentity::generate()
        .transport_identity()
        .expect("a peer");
    assert_eq!(
        client.set_identity_trust(stranger, true).await,
        Err(TrustSetFailure::MadeNotReadBack(TrustProblem::Incompatible))
    );
}

#[tokio::test]
async fn an_undone_cancel_sends_the_same_message_under_its_ids() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let held = raw(&b, Some(human())).await;
    let mut sender = client(&a, agent(), memory());
    ready(&mut sender, 0).await;
    a.inject_send(TransportError::Timeout);
    let row = sender
        .send(to(b.peer()), &envelope("x"), 0)
        .await
        .expect("row");
    sender.tick(0).await;
    let before = sender.store_mut().pending_outbound().expect("read")[0].clone();
    events(&mut sender);
    let cancelled = sender
        .cancel(row)
        .expect("cancelled")
        .expect("a restore can be written");
    assert_eq!(cancelled.row(), row);
    assert!(
        sender
            .store_mut()
            .pending_outbound()
            .expect("read")
            .is_empty()
    );

    // The restored attempt fails too, so the restored record can be read
    // before anything is accepted -- and fails as "not taken", so the
    // Unconfirmed below is what the restore carried, not what this
    // attempt found.
    a.inject_send(TransportError::Overloaded);
    let restored = sender.restore(cancelled, 1).await.expect("restored");
    sender.tick(1).await;
    assert_ne!(restored, row, "a new row id");
    let OutboundStatus::Unconfirmed {
        next_retry_at: Some(due),
        ..
    } = last_status(&mut sender)
    else {
        panic!("the cancelled attempt may have reached: so may the restored one");
    };
    let after = sender.store_mut().pending_outbound().expect("read")[0].clone();
    assert_eq!(after.row_id, restored);
    assert_eq!(after.app_message_id, before.app_message_id);
    assert_eq!(after.transport_message_id, before.transport_message_id);
    assert_eq!(after.destination, before.destination);
    assert_eq!(after.media_type, before.media_type);
    assert_eq!(after.payload, before.payload, "the stored bytes, as sent");
    assert_eq!(after.created_at, before.created_at);
    assert_eq!(
        after.attempts,
        before.attempts + 1,
        "the carried count, plus the restore's own attempt"
    );

    sender.tick(due).await;
    assert_eq!(
        last_status(&mut sender),
        OutboundStatus::Accepted { endpoint: human() }
    );
    assert_eq!(
        raw_direct_ids(&held).await,
        [before.transport_message_id],
        "the undone send went out as the cancelled message"
    );
}

#[tokio::test]
async fn a_cancel_on_degraded_storage_offers_no_restore() {
    let (_a, b) = FakeNetwork::pair(node_config(), node_config());
    let dir = common::private_tempdir();
    let mut sender = client(&b, human(), store_with_room_for_one(dir.path()));
    let kept = sender
        .send(Destination::Broadcast(room()), &body("one"), 1)
        .await
        .expect("the first fits");
    sender.tick(1).await;
    assert_eq!(
        sender
            .send(Destination::Broadcast(room()), &body("two"), 1)
            .await,
        Err(SendError::StorageUnavailable)
    );
    assert_eq!(sender.session_state(), &SessionState::StorageDegraded);
    assert!(
        sender.cancel(kept).expect("cancelled").is_none(),
        "a restore could not be written, so none is offered"
    );
}

// --- cards (plan §29 step 2) -------------------------------------------------

/// `endpoint`'s TEST-ONLY key: the key its id derives from (ADR-0067).
fn signing_key(endpoint: &str) -> ed25519_dalek::SigningKey {
    interweave_test_support::endpoint_keys::signing_key(endpoint)
}

/// A card for `name` from the endpoint `endpoint` names, signed by that
/// endpoint's own key for the route `sender` / `endpoint`.
fn card_text(sender: &TransportIdentity, endpoint: &str, name: &str) -> String {
    card_signed_by(&signing_key(endpoint), sender, &endpoint_id(endpoint), name)
}

/// A card for `name`, signed by `key` for the route `sender` / `endpoint`.
fn card_signed_by(
    key: &ed25519_dalek::SigningKey,
    sender: &TransportIdentity,
    endpoint: &EndpointId,
    name: &str,
) -> String {
    use ed25519_dalek::Signer as _;
    interweave_human_chat_protocol::build_card(
        &format!("{:032x}", rand_id()),
        interweave_human_chat_protocol::CardDraft {
            name,
            surname: None,
            photo: None,
        },
        key.verifying_key().to_bytes(),
        interweave_human_chat_protocol::CardRoute {
            source_peer: sender,
            source_endpoint: endpoint,
        },
        None,
        |m| key.sign(m).to_bytes(),
    )
    .expect("a card within bounds")
}

fn human_chat_media() -> MediaType {
    MediaType::parse("application/vnd.interweave-human-chat+json;v=2").expect("valid")
}

#[tokio::test]
async fn a_shared_card_arrives_verified_as_a_card_and_is_held_unread() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut sender = client(&a, agent(), memory());
    let mut receiver = client(&b, human(), memory());
    ready(&mut sender, 0).await;
    ready(&mut receiver, 0).await;
    assert_eq!(
        sender.local_peer(),
        Some(a.peer()),
        "the session says this node's PeerId"
    );
    let text = card_text(a.peer(), "agent", "Ada");
    sender
        .send_card(b.peer().clone(), human(), &text, 0)
        .await
        .expect("a pending row");
    sender.tick(0).await;
    let got = receiver.drain_inbound(16, 1).await;
    assert_eq!(got.len(), 1, "{got:?}");
    let Inbound::Card(card) = &got[0] else {
        panic!("a card, got {got:?}");
    };
    assert_eq!(&card.peer, a.peer());
    assert_eq!(card.endpoint, agent(), "the remote identity it presents");
    assert_eq!(card.card.name, "Ada");
    assert_eq!(
        card.card.identity_key,
        signing_key("agent").verifying_key().to_bytes()
    );
    // Stored as a card (schema v10's kind), which the badge counts.
    let kinds: Vec<_> = receiver
        .store_mut()
        .unread_inbound()
        .expect("read")
        .iter()
        .map(|r| r.kind)
        .collect();
    assert_eq!(
        kinds,
        [interweave_human_store::InboundKind::Card],
        "inbound content under RETENTION.md until the person acts, as a card"
    );
}

/// The share sheet's fit (contact-cards design section 5.3, "Too large
/// for this profile") asks `card_fits`, and Share sends through
/// `send_card`: at every limit around a card's raw and compressed sizes
/// the two answer alike -- the free function, the client's own at its
/// configured limit, and the send itself, which at a limit it does not
/// fit leaves no row. The card's photo is all zero bytes, so it fits a
/// limit under its raw size only compressed: an answer from the raw
/// length alone would be wrong there. Mutations (as run): `card_fits`
/// answering `card.len() <= max_payload_bytes` -- the raw-size-minus-one
/// limit answers false while the send goes; `send_card` encoding at its
/// limit plus 16 bytes -- the send at the compressed size less 8 goes
/// while `card_fits` says it does not.
#[tokio::test]
async fn card_fits_answers_as_send_card_does_at_every_limit() {
    use ed25519_dalek::Signer as _;
    let photo = vec![0_u8; 20_000];
    let card = |peer: &TransportIdentity| {
        let key = signing_key("agent");
        interweave_human_chat_protocol::build_card(
            &format!("{:032x}", rand_id()),
            interweave_human_chat_protocol::CardDraft {
                name: "Ada",
                surname: None,
                photo: Some(("image/jpeg", &photo)),
            },
            key.verifying_key().to_bytes(),
            interweave_human_chat_protocol::CardRoute {
                source_peer: peer,
                source_endpoint: &agent(),
            },
            None,
            |m| key.sign(m).to_bytes(),
        )
        .expect("a card within bounds")
    };
    let sized = card(
        &ProfileIdentity::generate()
            .transport_identity()
            .expect("peer id"),
    );
    let raw = sized.len();
    let compressed =
        interweave_human_chat_protocol::encode_raw_envelope(sized.into_bytes(), raw - 1)
            .expect("fits compressed")
            .bytes
            .len();
    assert!(compressed < raw / 2, "the zero photo compresses");
    // A margin of 8 bytes either side of the compressed size: the ids
    // in each card differ, and brotli's output with them.
    for (limit, fits) in [
        (raw, true),
        (raw - 1, true),
        (compressed + 8, true),
        (compressed - 8, false),
        (200, false),
    ] {
        let (a, b) = FakeNetwork::pair(node_config(), node_config());
        let mut sender = TransportClient::new(
            a.clone(),
            a.clone(),
            memory().speaking_as(agent()),
            ClientConfig {
                client_kind: "human-client".to_owned(),
                endpoints: vec![agent()],
                channels: vec![],
                max_payload_bytes: limit,
            },
            wall(),
            0,
        )
        .expect("pending rows read");
        ready(&mut sender, 0).await;
        let text = card(a.peer());
        assert_eq!(
            interweave_human_transport_client::card_fits(&text, limit),
            fits,
            "at {limit}"
        );
        assert_eq!(sender.card_fits(&text), fits, "at {limit}");
        let sent = sender.send_card(b.peer().clone(), human(), &text, 0).await;
        assert_eq!(sent.is_ok(), fits, "at {limit}: {sent:?}");
        if !fits {
            assert_eq!(sent, Err(SendError::TooLarge));
            assert!(
                sender
                    .store_mut()
                    .pending_outbound()
                    .expect("read")
                    .is_empty(),
                "nothing committed at {limit}"
            );
        }
    }
}

/// TEST/DEBUG BUILDS ONLY: the payload limit a test lowers
/// (`limit_payload_for_test`, app-core's
/// `INTERWEAVE_TEST_PAYLOAD_LIMIT_FILE`, contact-cards acceptance 31
/// (d)) is the one `card_fits` and `send_card` both answer by, lifted by
/// `None`, and never raises the configured one. Mutations (as run):
/// `payload_limit` taking the test's limit whole (no `min`) -- fails on
/// "never raised"; `card_fits` left on the configured limit -- fails on
/// "lowered: does not fit".
#[cfg(feature = "test-hooks")]
#[tokio::test]
async fn a_test_limit_lowers_what_fits_and_never_raises_it() {
    for (configured, lowered, fits) in [
        (49_152, Some(200), false),
        (49_152, None, true),
        (200, Some(1_000_000), false),
    ] {
        let (a, b) = FakeNetwork::pair(node_config(), node_config());
        let mut sender = TransportClient::new(
            a.clone(),
            a.clone(),
            memory().speaking_as(agent()),
            ClientConfig {
                client_kind: "human-client".to_owned(),
                endpoints: vec![agent()],
                channels: vec![],
                max_payload_bytes: configured,
            },
            wall(),
            0,
        )
        .expect("pending rows read");
        ready(&mut sender, 0).await;
        let text = card_text(a.peer(), "agent", "Ada");
        sender.limit_payload_for_test(Some(200));
        sender.limit_payload_for_test(lowered);
        let case = format!("{configured} lowered to {lowered:?}");
        assert_eq!(sender.card_fits(&text), fits, "{case}");
        let sent = sender.send_card(b.peer().clone(), human(), &text, 0).await;
        assert_eq!(sent.is_ok(), fits, "{case}: {sent:?}");
        if !fits {
            assert_eq!(sent, Err(SendError::TooLarge), "{case}");
        }
    }
}

#[tokio::test]
async fn a_card_that_would_not_verify_on_its_own_route_is_refused_before_any_row() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut sender = client(&a, agent(), memory());
    ready(&mut sender, 0).await;
    // Signed as if sent from another identity of this node.
    let text = card_text(a.peer(), "human", "Ada");
    assert_eq!(
        sender.send_card(b.peer().clone(), human(), &text, 0).await,
        Err(SendError::InvalidEnvelope)
    );
    assert!(
        sender
            .store_mut()
            .pending_outbound()
            .expect("read")
            .is_empty()
    );
}

#[tokio::test]
async fn a_malformed_card_is_counted_as_a_card_and_never_stored() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut receiver = client(&b, human(), memory());
    ready(&mut receiver, 0).await;
    let from = raw(&a, Some(agent())).await;
    // Signed for another PeerId: a replay from another node.
    let replayed = card_text(b.peer(), "agent", "Ada");
    from.send_direct(
        DirectDestination::to_default(b.peer().clone()),
        MessageId::from_bytes([7; 16]),
        Payload::at_ceiling(Some(human_chat_media()), replayed.into_bytes()).expect("fits"),
    )
    .await
    .expect("accepted by the queue");
    assert!(
        receiver.drain_inbound(16, 1).await.is_empty(),
        "nothing presented"
    );
    assert!(
        receiver
            .store_mut()
            .unread_inbound()
            .expect("read")
            .is_empty(),
        "nothing stored"
    );
    let d = receiver.diagnostics();
    assert_eq!(d.malformed_card, 1);
    assert_eq!(
        d.malformed_invalid_envelope, 0,
        "counted as a card, not as an unknown kind"
    );
}

/// A card whose signature verifies over its route but whose key is not the
/// one the route's endpoint derives from presents that endpoint's name
/// under another endpoint's key: malformed, counted as a card, never
/// stored or presented (ADR-0067 decision 5). The control: the same draft
/// under the endpoint's own key arrives as a card. Mutation: chat-protocol's
/// derivation check left out, which presents the first.
#[tokio::test]
async fn a_card_under_another_endpoints_key_is_counted_and_never_stored() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut receiver = client(&b, human(), memory());
    ready(&mut receiver, 0).await;
    let from = raw(&a, Some(agent())).await;
    let foreign = card_signed_by(&signing_key("other"), a.peer(), &agent(), "Ada");
    let own = card_text(a.peer(), "agent", "Ada");
    for (n, card) in [(8u8, foreign), (9, own)] {
        from.send_direct(
            DirectDestination::to_default(b.peer().clone()),
            MessageId::from_bytes([n; 16]),
            Payload::at_ceiling(Some(human_chat_media()), card.into_bytes()).expect("fits"),
        )
        .await
        .expect("accepted by the queue");
    }
    let got = receiver.drain_inbound(16, 2).await;
    assert_eq!(got.len(), 1, "the control alone: {got:?}");
    assert!(matches!(&got[0], Inbound::Card(card) if card.endpoint == agent()));
    assert_eq!(
        receiver.store_mut().unread_inbound().expect("read").len(),
        1,
        "the control alone stored"
    );
    let d = receiver.diagnostics();
    assert_eq!(d.malformed_card, 1);
    assert_eq!(d.malformed_invalid_envelope, 0);
}

/// What `session` has received from the network, directs and broadcasts:
/// its own notices are not traffic.
async fn raw_traffic(session: &impl DataSessionPort) -> Vec<SessionEvent> {
    session
        .events(usize::MAX)
        .await
        .expect("events")
        .into_iter()
        .filter(|e| !matches!(e, SessionEvent::Local(_)))
        .collect()
}

#[tokio::test]
async fn a_card_of_an_unknown_kind_or_over_a_bound_is_rejected_with_no_network_effect() {
    // Plan §29 (b). The sender's node is watched on both its endpoints and
    // on the room the receiver joins, so a reply, a receipt or a broadcast
    // the rejection caused would land on one of them.
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut receiver = client(&b, human(), memory());
    ready(&mut receiver, 0).await;
    let from = raw(&a, Some(agent())).await;
    let beside = raw(&a, Some(human())).await;
    from.join(room()).await.expect("joined");
    beside.join(room()).await.expect("joined");

    let valid = card_text(a.peer(), "agent", "Ada");
    let unknown_kind = valid.replacen(
        &format!(
            "\"kind\":\"{}\"",
            interweave_human_chat_protocol::CONTACT_CARD_KIND
        ),
        "\"kind\":\"contact_card_v3\"",
        1,
    );
    let long = "A".repeat(interweave_human_chat_protocol::MAX_CARD_NAME_SCALARS + 1);
    let over_bound = valid.replacen("\"name\":\"Ada\"", &format!("\"name\":\"{long}\""), 1);
    let route = interweave_human_chat_protocol::CardRoute {
        source_peer: a.peer(),
        source_endpoint: &agent(),
    };
    // Each is the rejection it is named for, not some other fault.
    assert_eq!(
        interweave_human_chat_protocol::classify(&unknown_kind, route),
        interweave_human_chat_protocol::Classified::NotCard
    );
    assert!(HumanChatV2::parse(&unknown_kind).is_err(), "nor a message");
    assert_eq!(
        interweave_human_chat_protocol::classify(&over_bound, route),
        interweave_human_chat_protocol::Classified::MalformedCard(
            interweave_human_chat_protocol::CardFault::Name
        )
    );

    for (seq, text) in [(1u8, unknown_kind), (2, over_bound)] {
        from.send_direct(
            DirectDestination::to_default(b.peer().clone()),
            MessageId::from_bytes([seq; 16]),
            Payload::at_ceiling(Some(human_chat_media()), text.into_bytes()).expect("fits"),
        )
        .await
        .expect("accepted by the queue");
    }
    assert!(
        receiver.drain_inbound(16, 1).await.is_empty(),
        "nothing presented"
    );
    receiver.tick(1).await;
    receiver.tick(2).await;
    let d = receiver.diagnostics();
    assert_eq!(d.malformed_invalid_envelope, 1, "the unknown kind");
    assert_eq!(d.malformed_card, 1, "the card over its bound");
    let store = receiver.store_mut();
    assert!(store.unread_inbound().expect("read").is_empty(), "stored");
    assert!(store.pending_outbound().expect("read").is_empty(), "queued");
    assert!(raw_traffic(&from).await.is_empty(), "sent to the sender");
    assert!(raw_traffic(&beside).await.is_empty(), "sent to its node");

    // The control: what the receiver does send reaches every lane watched
    // -- a direct to each endpoint and a broadcast on the room.
    for destination in [
        Destination::Direct {
            peer: a.peer().clone(),
            endpoint: Some(agent()),
        },
        to(a.peer()),
        Destination::Broadcast(room()),
    ] {
        receiver
            .send(destination, &envelope("seen"), 3)
            .await
            .expect("row");
    }
    // The two directs are to one peer, so they go one at a time: the
    // second in the tick after the first lands (j288).
    receiver.tick(3).await;
    receiver.tick(4).await;
    let lanes = |seen: Vec<SessionEvent>| {
        let direct = seen
            .iter()
            .filter(|e| matches!(e, SessionEvent::Direct(_)))
            .count();
        (direct, seen.len() - direct)
    };
    assert_eq!(
        lanes(raw_traffic(&from).await),
        (1, 1),
        "the sender's watch"
    );
    assert_eq!(
        lanes(raw_traffic(&beside).await),
        (1, 1),
        "its node's watch"
    );
}

#[tokio::test]
async fn a_card_received_over_broadcast_is_ignored_and_shows_nothing() {
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut receiver = client(&b, human(), memory());
    ready(&mut receiver, 0).await;
    let from = raw(&a, Some(agent())).await;
    from.join(room()).await.expect("joined");
    let valid = card_text(a.peer(), "agent", "Ada");
    from.broadcast(
        room(),
        BroadcastMessageV1 {
            message_id: MessageId::from_bytes([8; 16]),
            sent_at_ms: 0,
            payload: Payload::at_ceiling(Some(human_chat_media()), valid.into_bytes())
                .expect("fits"),
        },
    )
    .await
    .expect("published");
    assert!(
        receiver.drain_inbound(16, 1).await.is_empty(),
        "nothing presented"
    );
    assert!(
        receiver
            .store_mut()
            .unread_inbound()
            .expect("read")
            .is_empty(),
        "nothing stored"
    );
    assert_eq!(receiver.diagnostics().card_over_broadcast, 1);
}

/// A file store holding 64 of `peer`'s endpoints: 63 direct
/// conversations, `agent` among them, and one contact's route.
fn store_at_the_bound(path: &std::path::Path, peer: &TransportIdentity) -> HumanStore {
    use interweave_human_store::{
        AcceptedCard, AppMessageId, InboundKind, InboundOrigin, NewInbound,
    };
    let mut store = HumanStore::open(
        path,
        &interweave_test_support::endpoint_keys::endpoint_id("human"),
        StoreOptions::default(),
    )
    .expect("store");
    let names: Vec<EndpointId> = std::iter::once(agent())
        .chain((1..63).map(|n| endpoint_id(&format!("e{n}"))))
        .collect();
    for (n, endpoint) in names.iter().enumerate() {
        store
            .commit_unread_inbound(&NewInbound {
                app_message_id: AppMessageId::parse(format!("{:032x}", 9_000 + n)).expect("id"),
                origin: InboundOrigin {
                    peer: peer.clone(),
                    endpoint: Some(endpoint.clone()),
                    channel: None,
                },
                media_type: None,
                payload: vec![1],
                received_at: 1,
                kind: InboundKind::Text,
            })
            .expect("a conversation");
    }
    store
        .accept_card(
            &AcceptedCard {
                peer,
                endpoint: &endpoint_id("e63"),
                name: "Ada",
                surname: None,
                identity_key: [1; 32],
                photo: None,
            },
            1,
        )
        .expect("a contact's route");
    assert_eq!(store.remote_endpoints(peer).expect("count"), 64, "control");
    store
}

/// HUMAN-CHAT.md's malformed rule, its receive side: with 64 of a peer's
/// endpoints held -- conversations and a contact's route together -- a
/// message from one of them is stored and one from a 65th is discarded
/// unstored and counted under its reason, and stays refused after the
/// facade reopens on the same store. Mutations: the check removed; `<`
/// read as `<=` against the profile's most endpoints.
#[tokio::test]
async fn a_65th_source_endpoint_of_a_peer_is_discarded_and_counted() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut receiver = client(&b, human(), store_at_the_bound(&path, a.peer()));
    ready(&mut receiver, 0).await;
    let unread = |c: &mut Client| c.store_mut().unread_inbound().expect("read").len();
    let before = unread(&mut receiver);

    let mut from_held = client(&a, agent(), memory());
    ready(&mut from_held, 0).await;
    from_held
        .send(to(b.peer()), &envelope("from a held endpoint"), 0)
        .await
        .expect("sent");
    from_held.tick(0).await;
    assert_eq!(
        receiver.drain(16, 1).await.len(),
        1,
        "a held endpoint's message"
    );
    assert_eq!(unread(&mut receiver), before + 1);

    let mut from_new = client(&a, human(), memory());
    ready(&mut from_new, 0).await;
    from_new
        .send(to(b.peer()), &envelope("from a 65th"), 0)
        .await
        .expect("sent");
    from_new.tick(0).await;
    assert!(receiver.drain(16, 2).await.is_empty(), "nothing presented");
    assert_eq!(unread(&mut receiver), before + 1, "nothing stored");
    assert_eq!(receiver.diagnostics().malformed_endpoint_bound, 1);

    receiver.close().await;
    let mut reopened = client(
        &b,
        human(),
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("reopen"),
    );
    ready(&mut reopened, 3).await;
    from_new
        .send(to(b.peer()), &envelope("from a 65th again"), 3)
        .await
        .expect("sent");
    from_new.tick(3).await;
    assert!(reopened.drain(16, 4).await.is_empty(), "still refused");
    assert_eq!(reopened.diagnostics().malformed_endpoint_bound, 1);
}

/// The bound's send side: the person's own send to a 65th endpoint of a
/// peer is refused before a pending row is written, while one to a held
/// endpoint or to the peer's default endpoint is not. Mutation: the
/// send-side check removed.
#[tokio::test]
async fn a_send_that_would_open_a_65th_endpoint_is_refused_before_a_row() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut sender = client(&b, human(), store_at_the_bound(&path, a.peer()));
    ready(&mut sender, 0).await;
    let pending = |c: &mut Client| c.store_mut().pending_outbound().expect("read").len();
    let at_a = |endpoint: Option<EndpointId>| Destination::Direct {
        peer: a.peer().clone(),
        endpoint,
    };

    assert_eq!(
        sender
            .send(at_a(Some(human())), &envelope("to a 65th"), 0)
            .await,
        Err(SendError::EndpointBound)
    );
    assert_eq!(pending(&mut sender), 0, "no row written");
    sender
        .send(at_a(Some(agent())), &envelope("to a held one"), 0)
        .await
        .expect("a held endpoint");
    sender
        .send(at_a(None), &envelope("to the default"), 0)
        .await
        .expect("the default names no endpoint");
    assert_eq!(pending(&mut sender), 2);
}

/// A store read the bound's check needs that fails is a commit failure,
/// as RETENTION.md's degrade rule says: the inbound is discarded unstored
/// and counted so, never committed past the check. The read is made to
/// fail by taking the contacts' routes, which the check reads and the
/// commit does not write, from under the open store. Mutation: a failed
/// read taken as admitting the endpoint.
#[tokio::test]
async fn a_failed_read_behind_the_endpoint_check_stores_nothing() {
    let dir = common::private_tempdir();
    let path = dir.path().join("state").join("human.sqlite3");
    let (a, b) = FakeNetwork::pair(node_config(), node_config());
    let mut receiver = client(
        &b,
        human(),
        HumanStore::open(
            &path,
            &interweave_test_support::endpoint_keys::endpoint_id("human"),
            StoreOptions::default(),
        )
        .expect("store"),
    );
    ready(&mut receiver, 0).await;
    rusqlite::Connection::open(&path)
        .expect("a second connection")
        .execute_batch("DROP TABLE contact_routes;")
        .expect("the read's table gone");

    let mut sender = client(&a, agent(), memory());
    ready(&mut sender, 0).await;
    sender
        .send(to(b.peer()), &envelope("behind a failing read"), 0)
        .await
        .expect("sent");
    sender.tick(0).await;
    assert!(receiver.drain(16, 1).await.is_empty(), "nothing presented");
    let d = receiver.diagnostics();
    assert_eq!(d.dropped_unstored, 1, "counted as a commit failure");
    assert_eq!(d.malformed_endpoint_bound, 0, "not as the bound");
}

/// An admin binding that counts every status connection it is asked to
/// open: the advertise assertion's own short connections, which hold
/// `admin.endpoints` alone, are not the status reader's.
#[derive(Clone)]
struct Counting {
    node: FakeNode,
    opened: Arc<std::sync::atomic::AtomicUsize>,
}

impl AdminBinding for Counting {
    type Admin = <FakeNode as AdminBinding>::Admin;

    fn admin(
        &self,
        capabilities: BTreeSet<AdminCapability>,
    ) -> impl std::future::Future<Output = Result<Self::Admin, TransportError>> + Send {
        if capabilities.contains(&AdminCapability::Status) {
            self.opened
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }
        let node = self.node.clone();
        async move { node.admin(capabilities).await }
    }
}

/// Ticks a fresh client through many status intervals, a session open and
/// a reconnect, and says how many admin connections it asked for and what
/// connectivity events it queued.
async fn admin_opens_over_a_life(without_status: bool) -> (usize, usize, Connectivity) {
    let (a, _b) = FakeNetwork::pair(node_config(), node_config());
    let counting = Counting {
        node: a.clone(),
        opened: Arc::default(),
    };
    let mut c = TransportClient::new(
        a.clone(),
        counting.clone(),
        memory(),
        ClientConfig {
            client_kind: "human-client".to_owned(),
            endpoints: vec![human()],
            channels: Vec::new(),
            max_payload_bytes: LIMIT,
        },
        wall(),
        0,
    )
    .expect("an empty store");
    if without_status {
        c = c.without_status();
    }
    let mut connectivity_events = 0;
    let mut now = 0;
    for _ in 0..4 {
        c.tick(now).await;
        now += 1;
    }
    assert!(
        matches!(c.session_state(), SessionState::Ready { .. }),
        "the session opened: {:?}",
        c.session_state()
    );
    // The runtime says it is unavailable, as a push on the open session:
    // a default client reads that as offline, this one takes none.
    a.set_health(interweave_transport_api::Health::Unavailable);
    let _ = c.drain(16, now).await;
    // The runtime goes: the session is lost and re-opened.
    a.stop();
    for _ in 0..10 {
        now += 5_001;
        c.tick(now).await;
    }
    for _ in 0..10 {
        now += 5_001;
        c.tick(now).await;
    }
    connectivity_events += std::iter::from_fn(|| c.next_event())
        .filter(|e| matches!(e, ClientEvent::Connectivity(_)))
        .count();
    (
        counting.opened.load(std::sync::atomic::Ordering::SeqCst),
        connectivity_events,
        c.connectivity(),
    )
}

/// One status reader per process: a client built `without_status` never
/// opens a status connection over its whole life, and its connectivity
/// stays unknown; the default client in the same setup does open one.
#[tokio::test]
async fn a_client_that_reads_no_status_opens_no_admin_connection() {
    let (opened, events, connectivity) = admin_opens_over_a_life(true).await;
    assert_eq!(opened, 0, "no status connection, ever");
    assert_eq!(
        events, 1,
        "only the `Unknown` every client queues at construction"
    );
    assert_eq!(connectivity, Connectivity::Unknown);

    let (control, _, _) = admin_opens_over_a_life(false).await;
    assert!(control >= 1, "the default client reads status: {control}");
}
