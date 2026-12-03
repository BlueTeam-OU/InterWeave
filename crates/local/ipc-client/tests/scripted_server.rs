// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The client against a server that is a script: frames written by hand,
//! so each case reaches exactly the state it names. The conformance suite
//! (`tests/local-client-conformance`, the IPC runner) is where the client
//! meets the real server; these are the behaviours of the client itself.

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::time::Duration;

use interweave_ipc_client::{CLOSE_WAIT, IpcBinding, SocketPaths};
use interweave_ipc_protocol::{DecodedFrame, Frame, FrameError, decode_frame, encode_frame};
use interweave_local_client_api::{
    CloseError, DataCapability, DataSessionBinding as _, DataSessionPort as _, LocalSessionEvent,
    SessionEvent, SessionRequest,
};
use interweave_transport_api::{ChannelId, TransportError};
use serde_json::json;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{UnixListener, UnixStream};

const PEER: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";
const PATIENCE: Duration = Duration::from_secs(5);

struct Script {
    _root: tempfile::TempDir,
    listener: UnixListener,
    admin: UnixListener,
    binding: IpcBinding,
}

impl Script {
    fn new() -> Self {
        let root = tempfile::tempdir().expect("tempdir");
        let data: PathBuf = root.path().join("data.sock");
        let listener = UnixListener::bind(&data).expect("binds");
        let admin_path = root.path().join("admin.sock");
        let admin = UnixListener::bind(&admin_path).expect("binds");
        let binding = IpcBinding::new(
            SocketPaths {
                data,
                admin: admin_path,
            },
            "scripted-admin",
        );
        Self {
            _root: root,
            listener,
            admin,
            binding,
        }
    }
}

/// The server's end of one connection.
struct Server {
    stream: UnixStream,
    buf: Vec<u8>,
}

impl Server {
    async fn accept(listener: &UnixListener) -> Self {
        let (stream, _) = listener.accept().await.expect("accepts");
        Self {
            stream,
            buf: Vec::new(),
        }
    }

    async fn write(&mut self, body: &serde_json::Value) {
        let frame = encode_frame(&body.to_string()).expect("a frame");
        self.stream.write_all(&frame).await.expect("written");
    }

    /// The client's next frame, or `None` at its end of stream.
    async fn read(&mut self) -> Option<Frame> {
        tokio::time::timeout(PATIENCE, async {
            loop {
                match decode_frame(&self.buf) {
                    Ok(DecodedFrame { body, consumed }) => {
                        self.buf.drain(..consumed);
                        return Some(Frame::parse(&body).expect("the client writes frames"));
                    }
                    Err(FrameError::Incomplete { .. }) => {}
                    Err(e) => panic!("a bad frame: {e:?}"),
                }
                let mut chunk = [0_u8; 4096];
                let n = self.stream.read(&mut chunk).await.expect("reads");
                if n == 0 {
                    return None;
                }
                self.buf.extend_from_slice(&chunk[..n]);
            }
        })
        .await
        .expect("the client writes in time")
    }

    /// Read the hello and grant `human` with an event queue of `bound`.
    async fn grant(&mut self, bound: u32) {
        self.grant_with(bound, &["events", "commands"]).await;
    }

    async fn grant_with(&mut self, bound: u32, capabilities: &[&str]) {
        self.grant_at(0, bound, capabilities).await;
    }

    /// Grant as [`Server::grant_with`], selecting IPC 3.`minor`.
    async fn grant_at(&mut self, minor: u64, bound: u32, capabilities: &[&str]) {
        assert!(matches!(self.read().await, Some(Frame::Hello(_))));
        self.write(&json!({
            "type": "hello_response",
            "ipc_version": {"major": 3, "minor": minor},
            "transport_contract_version": "3.0",
            "peer": PEER,
            "endpoint": HUMAN,
            "endpoint_lease_epoch": "AAAAAAAAAAAAAAAAAAAAAQ",
            "event_queue": bound,
            "granted_capabilities": capabilities
        }))
        .await;
    }

    async fn event(&mut self, sequence: u64) {
        self.write(&json!({
            "type": "event", "sequence": sequence, "event_type": "peer.disconnected",
            "data": {"peer": PEER, "reason_class": "policy"}
        }))
        .await;
    }

    /// The next request's id.
    async fn request_id(&mut self) -> String {
        match self.read().await {
            Some(Frame::Request(request)) => request.id.as_str().to_owned(),
            other => panic!("a request, got {other:?}"),
        }
    }
}

/// TEST-ONLY: the derived id `endpoint_keys::endpoint_id("human")`, the
/// endpoint `request()` claims and the scripted server grants
/// (`the_scripted_human_is_the_support_crates`).
const HUMAN: &str = "12D3KooWK26ch85cLfzj6U4MegkVaGjpTcecHrnDX1zeFV3DCycr";

#[test]
fn the_scripted_human_is_the_support_crates() {
    assert_eq!(
        interweave_test_support::endpoint_keys::endpoint_id("human").as_str(),
        HUMAN
    );
}

fn request() -> SessionRequest {
    SessionRequest::new(
        "k",
        Some(interweave_test_support::endpoint_keys::endpoint_id("human")),
        [DataCapability::Events, DataCapability::Commands],
    )
    .expect("a request")
}

fn general() -> ChannelId {
    ChannelId::parse("general").expect("channel")
}

/// The receive buffer holds the granted `event_queue`, and the reader one
/// more in hand when it pauses: past that the client stops reading, so a
/// response the server wrote BEHIND the undrained events waits for them,
/// and arrives once they are taken (LOCAL-IPC.md, A 2026-09-30).
#[tokio::test]
async fn a_full_receive_buffer_holds_the_response_behind_it_until_drained() {
    let script = Script::new();
    let (session, mut server) = tokio::join!(script.binding.open(request()), async {
        let mut server = Server::accept(&script.listener).await;
        server.grant(2).await;
        server
    });
    let session = session.expect("opens");
    assert_eq!(session.session().event_queue(), 2, "the granted bound");
    // Three events -- one past the bound -- then the join's answer.
    for sequence in 0..3 {
        server.event(sequence).await;
    }
    let join = session.join(general());
    tokio::pin!(join);
    let id = tokio::select! {
        id = server.request_id() => id,
        _ = &mut join => panic!("answered before the server wrote an answer"),
    };
    server
        .write(&json!({"type": "response", "id": id, "ok": true, "result": {}}))
        .await;
    assert!(
        tokio::time::timeout(Duration::from_millis(300), &mut join)
            .await
            .is_err(),
        "the answer waits behind the third event while the buffer is full"
    );
    let taken = session.events(usize::MAX).await.expect("events");
    assert_eq!(taken.len(), 2, "exactly the bound was held: {taken:?}");
    tokio::time::timeout(PATIENCE, &mut join)
        .await
        .expect("drained, the reader goes on to the answer")
        .expect("joined");
    let rest = session.events(usize::MAX).await.expect("events");
    assert_eq!(rest.len(), 1, "the third event, read after the drain");
}

/// A call dropped before its answer tells the server, with its own id.
#[tokio::test]
async fn a_dropped_call_is_cancelled_by_id() {
    let script = Script::new();
    let (session, mut server) = tokio::join!(script.binding.open(request()), async {
        let mut server = Server::accept(&script.listener).await;
        server.grant(8).await;
        server
    });
    let session = session.expect("opens");
    let id = {
        let join = session.join(general());
        tokio::pin!(join);
        tokio::select! {
            id = server.request_id() => id,
            _ = &mut join => panic!("answered with no answer written"),
        }
        // `join` is dropped here, unanswered.
    };
    match server.read().await {
        Some(Frame::Cancel(cancel)) => assert_eq!(cancel.id.as_str(), id),
        other => panic!("a cancel for {id}, got {other:?}"),
    }
}

/// `close` returns only once the server has closed its side -- which it
/// does after releasing the session's lease -- so a client reopening on
/// its return finds the lease free.
#[tokio::test]
async fn close_waits_for_the_server_to_close() {
    const SERVER_TAKES: Duration = Duration::from_millis(400);
    let script = Script::new();
    let (session, mut server) = tokio::join!(script.binding.open(request()), async {
        let mut server = Server::accept(&script.listener).await;
        server.grant(8).await;
        server
    });
    let session = session.expect("opens");
    let started = tokio::time::Instant::now();
    // Timed inside its own branch: `join!` waits for the server's branch
    // too, so the time after it would be the server's, not close's.
    let (took, ()) = tokio::join!(
        async {
            session.close().await.expect("closes");
            started.elapsed()
        },
        async {
            assert!(server.read().await.is_none(), "the client shut its side");
            tokio::time::sleep(SERVER_TAKES).await;
            drop(server);
        }
    );
    assert!(
        took >= SERVER_TAKES,
        "close returned before the server closed: {took:?}"
    );
}

/// A client's close (`LOCAL-IPC.md` §Disconnect/reconnect, A
/// 2026-11-28) returns what the server wrote after the client shut its
/// write half, with what the buffer already held, the server's state
/// first: the buffer is kept, and drained while the reader runs, so a
/// remainder past the buffer's bound arrives whole. As the gap was found,
/// the buffer was dropped before the close and every one was lost.
#[tokio::test]
async fn close_returns_what_the_server_wrote_after_the_finish() {
    const BEFORE: u64 = 2;
    const AFTER: u64 = 10;
    let script = Script::new();
    let (session, mut server) = opened(&script, 2, &["events", "commands"]).await;
    server
        .write(&json!({"type": "server_state", "health": "healthy"}))
        .await;
    for sequence in 0..BEFORE {
        server.event(sequence).await;
    }
    let (closed, ()) = tokio::join!(session.close(), async {
        assert!(server.read().await.is_none(), "the client shut its side");
        // More than the buffer holds: only a buffer drained while the
        // reader runs lets it read on to the end.
        for sequence in BEFORE..BEFORE + AFTER {
            server.event(sequence).await;
        }
        drop(server);
    });
    let remainder = closed.expect("closes");
    assert!(
        matches!(
            remainder.first(),
            Some(interweave_local_client_api::SessionEvent::Local(
                interweave_local_client_api::LocalSessionEvent::ServerState { .. }
            ))
        ),
        "the state first: {remainder:?}"
    );
    let disconnects = remainder
        .iter()
        .filter(|event| {
            matches!(
                event,
                interweave_local_client_api::SessionEvent::Local(
                    interweave_local_client_api::LocalSessionEvent::PeerDisconnected { .. }
                )
            )
        })
        .count();
    assert_eq!(
        disconnects,
        usize::try_from(BEFORE + AFTER).expect("fits"),
        "what the buffer held and what the server wrote after the finish"
    );
}

/// Open a session against a script that grants with `bound` and
/// `capabilities`, returning both ends.
async fn opened(
    script: &Script,
    bound: u32,
    capabilities: &[&str],
) -> (interweave_ipc_client::IpcSession, Server) {
    let (session, server) = tokio::join!(script.binding.open(request()), async {
        let mut server = Server::accept(&script.listener).await;
        server.grant_with(bound, capabilities).await;
        server
    });
    (session.expect("opens"), server)
}

/// A call made after the connection ended is answered at once with the
/// end, not registered where no answer can come.
#[tokio::test]
async fn a_call_on_an_ended_connection_is_refused_not_left_waiting() {
    let script = Script::new();
    let (session, server) = opened(&script, 8, &["events", "commands"]).await;
    drop(server);
    // Until the reader has seen the end, a call may still go out and be
    // answered by it; either way it must come back.
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let answer = tokio::time::timeout(PATIENCE, session.join(general()))
            .await
            .expect("a call on an ended connection comes back");
        assert!(answer.is_err(), "no server, no join: {answer:?}");
        if session.events(1).await.is_err() {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the end was never seen"
        );
    }
    assert_eq!(
        session.close().await.map_err(|e| e.code),
        Err(interweave_transport_api::TransportError::BackendUnavailable),
        "closing an ended connection reports it"
    );
}

/// A write that fails ends the connection though the server stops
/// reading and keeps its write half open, so nothing it sends will end the
/// reader: the reader reads what has arrived and ends, and the call comes
/// back. The call's error and the session's end are one fact (#199's
/// carried risk: a call failed while `events(0)` read live, so a caller
/// asking whether the session ended took the failure for a refusal). The
/// control is the session reading live before the write.
#[tokio::test]
async fn a_failed_write_ends_the_session_though_the_server_keeps_writing_open() {
    let script = Script::new();
    let (session, server) = opened(&script, 8, &["events", "commands"]).await;
    assert!(session.events(0).await.is_ok(), "the control: live");
    let held = server.stream.into_std().expect("a std stream");
    held.shutdown(std::net::Shutdown::Read)
        .expect("the server stops reading");
    // A session already waiting in `ready` is woken by the end too.
    let (ready, answer) = tokio::join!(
        tokio::time::timeout(PATIENCE, session.ready()),
        tokio::time::timeout(PATIENCE, session.join(general())),
    );
    assert_eq!(
        answer.expect("the call comes back"),
        Err(interweave_transport_api::TransportError::BackendUnavailable)
    );
    ready.expect("ready is woken by the end").ok();
    assert_eq!(
        session.events(0).await.map(|e| e.len()),
        Err(interweave_transport_api::TransportError::BackendUnavailable),
        "ended as the call failed"
    );
    drop(held);
}

/// The server's own `close` decides the code the session ends with, even
/// when a write of the client's fails against the socket the server is
/// closing first (#224 review B F1): the writer's end is provisional and
/// the `close` read after it replaces it. The call that met the failed
/// write answers that same code, not the writer's (architect-cto,
/// 01a11be2): it is answered when the reader has read what arrived.
/// Current-thread, so the writer runs before the reader is polled -- the
/// order that loses the code. The control is the same script with no
/// `close` written: the call and the end are `BackendUnavailable`.
#[tokio::test(flavor = "current_thread")]
async fn a_failed_write_keeps_the_servers_close_code() {
    use interweave_transport_api::TransportError;
    for (close, expected) in [
        (true, TransportError::ShuttingDown),
        (false, TransportError::BackendUnavailable),
    ] {
        let script = Script::new();
        let (session, mut server) = opened(&script, 8, &["events", "commands"]).await;
        if close {
            server
                .write(&json!({"type": "close", "code": "ShuttingDown"}))
                .await;
        }
        drop(server);
        let answer = tokio::time::timeout(PATIENCE, session.join(general()))
            .await
            .expect("the call comes back");
        assert_eq!(answer, Err(expected), "the call answers the session's end");
        assert_eq!(
            session.events(0).await.map(|e| e.len()),
            Err(expected),
            "the session ends with the same code"
        );
    }
}

/// After a failed write the reader does not wait for room: with the
/// buffer full and an event in hand, the reading ends there and the call
/// is answered, though the server's `close` sits unread behind that event
/// -- a session that never drains would otherwise hold the call for good.
/// What fitted before the end is still delivered, then the end.
#[tokio::test]
async fn a_failed_write_with_a_full_buffer_answers_without_waiting_for_room() {
    use interweave_transport_api::TransportError;
    let script = Script::new();
    let (session, mut server) = opened(&script, 1, &["events", "commands"]).await;
    server.event(0).await;
    server.event(1).await;
    server
        .write(&json!({"type": "close", "code": "ShuttingDown"}))
        .await;
    drop(server);
    let answer = tokio::time::timeout(PATIENCE, session.join(general()))
        .await
        .expect("the call comes back without the buffer drained");
    assert_eq!(answer, Err(TransportError::BackendUnavailable));
    assert_eq!(
        session.events(usize::MAX).await.map(|e| e.len()),
        Ok(1),
        "what fitted is delivered"
    );
    assert_eq!(
        session.events(usize::MAX).await.map(|e| e.len()),
        Err(TransportError::BackendUnavailable),
        "then the end"
    );
}

/// A daemon that shuts its read half and keeps writing -- pings here,
/// as fast as it can -- feeds the reader after a failed write for as long
/// as it likes: the reader is cut off at its drain budget, ends
/// `BackendUnavailable`, and the waiting call comes back. Whether the
/// budget or a stall in the flood ends the reading here is the
/// scheduler's; the budget itself is pinned by the unit test
/// `the_drain_stops_at_its_budget_however_much_keeps_arriving`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_server_that_keeps_writing_after_a_failed_write_is_cut_off() {
    use interweave_transport_api::TransportError;
    use std::io::Write as _;
    let script = Script::new();
    let (session, server) = opened(&script, 8, &["events", "commands"]).await;
    let held = server.stream.into_std().expect("a std stream");
    held.set_nonblocking(false).expect("blocking");
    held.shutdown(std::net::Shutdown::Read)
        .expect("the server stops reading");
    let ping =
        encode_frame(r#"{"type":"ping","nonce":"AAAAAAAAAAAAAAAAAAAAAA"}"#).expect("a frame");
    let batch: Vec<u8> = ping
        .iter()
        .copied()
        .cycle()
        .take(ping.len() * 4096)
        .collect();
    let flood = std::thread::spawn(move || {
        let mut held = held;
        // Until the client goes: then the write fails and the flood ends.
        while held.write_all(&batch).is_ok() {}
    });
    let answer = tokio::time::timeout(PATIENCE, session.join(general()))
        .await
        .expect("the call comes back though the server never stops writing");
    assert_eq!(answer, Err(TransportError::BackendUnavailable));
    drop(session);
    flood.join().expect("the flood ends with the client");
}

/// A frame the client refuses, read in the drain after a failed write,
/// ends the connection `ProtocolViolation`, as the same frame does with no
/// write failing first (`an_event_to_a_session_without_events_is_a_protocol_violation`,
/// the control): one server behaviour, one code, whichever half saw the
/// end first. Current-thread, so the writer fails before the reader runs.
#[tokio::test(flavor = "current_thread")]
async fn a_refused_frame_read_after_a_failed_write_is_the_violation() {
    use interweave_transport_api::TransportError;
    let script = Script::new();
    let (session, mut server) = opened(&script, 8, &["commands"]).await;
    server.event(0).await;
    drop(server);
    let answer = tokio::time::timeout(PATIENCE, session.join(general()))
        .await
        .expect("the call comes back");
    assert_eq!(answer, Err(TransportError::ProtocolViolation));
}

/// A server granting more than a session may hold is capped, not trusted.
#[tokio::test]
async fn a_grant_past_the_session_ceiling_is_capped() {
    let script = Script::new();
    let (session, _server) = opened(&script, 5_000, &["events", "commands"]).await;
    assert_eq!(
        session.session().event_queue(),
        interweave_local_client_api::MAX_EVENT_QUEUE
    );
}

/// An event pushed to a session not granted `events` could never be
/// drained, so it ends the connection as the server's protocol violation.
#[tokio::test]
async fn an_event_to_a_session_without_events_is_a_protocol_violation() {
    let script = Script::new();
    let (session, mut server) = opened(&script, 8, &["commands"]).await;
    server.event(0).await;
    assert_eq!(
        server.read().await.map(|_| ()),
        None,
        "the client ended the connection"
    );
    assert_eq!(
        session.join(general()).await,
        Err(interweave_transport_api::TransportError::ProtocolViolation)
    );
}

/// A dropped admin port ends its connection.
#[tokio::test]
async fn a_dropped_admin_port_ends_its_connection() {
    use interweave_local_client_api::{AdminBinding as _, AdminCapability};
    let script = Script::new();
    let (admin, mut server) = tokio::join!(
        script.binding.admin([AdminCapability::Status].into()),
        async {
            let (stream, _) = script.admin.accept().await.expect("accepts");
            let mut server = Server {
                stream,
                buf: Vec::new(),
            };
            assert!(matches!(server.read().await, Some(Frame::Hello(_))));
            server
                .write(&json!({
                    "type": "hello_response",
                    "ipc_version": {"major": 3, "minor": 0},
                    "transport_contract_version": "3.0",
                    "peer": PEER,
                    "granted_capabilities": ["admin.status"]
                }))
                .await;
            server
        }
    );
    drop(admin.expect("an admin port"));
    assert!(server.read().await.is_none(), "the port's connection ended");
}

/// A ping is echoed with its own nonce.
#[tokio::test]
async fn a_ping_is_echoed_with_its_nonce() {
    let script = Script::new();
    let (_session, mut server) = opened(&script, 8, &["events", "commands"]).await;
    for nonce in ["AAAAAAAAAAAAAAAAAAAAAA", "BBBBBBBBBBBBBBBBBBBBBB"] {
        server.write(&json!({"type": "ping", "nonce": nonce})).await;
        match server.read().await {
            Some(Frame::Pong(pong)) => {
                assert_eq!(
                    serde_json::to_value(&pong).expect("ser")["nonce"],
                    nonce,
                    "the echo carries the ping's own nonce"
                );
            }
            other => panic!("a pong, got {other:?}"),
        }
    }
}

/// Write a ping and read its echo: the server runs keepalive.
async fn ping(server: &mut Server) {
    server
        .write(&json!({"type": "ping", "nonce": "AAAAAAAAAAAAAAAAAAAAAA"}))
        .await;
    assert!(matches!(server.read().await, Some(Frame::Pong(_))));
}

/// No ping read, no silence bound: a daemon with keepalive off never
/// pings, and its idle client is bounded only by OS liveness and the
/// caller's own timeouts (`LOCAL-IPC.md`, A 2026-10-08).
#[tokio::test(start_paused = true)]
async fn no_ping_read_never_times_out() {
    let script = Script::new();
    let (session, _server) = opened(&script, 8, &["events", "commands"]).await;
    tokio::time::sleep(Duration::from_secs(600)).await;
    assert_eq!(
        session.events(0).await.map(|e| e.len()),
        Ok(0),
        "live after ten silent minutes"
    );
}

/// A ping read arms the bound: 120 s with no frame read then ends the
/// connection `Timeout`, and the call waiting on the silent server
/// answers the same code -- at the bound, not before.
#[tokio::test(start_paused = true)]
async fn a_ping_then_silence_ends_timeout() {
    use interweave_ipc_protocol::CLIENT_SILENCE_TIMEOUT;
    use interweave_transport_api::TransportError;
    let script = Script::new();
    let (session, mut server) = opened(&script, 8, &["events", "commands"]).await;
    // Taken before the ping is written, so the bound is armed after it;
    // the paused clock may move while the echo is read, within PATIENCE.
    let armed = tokio::time::Instant::now();
    ping(&mut server).await;
    let answer = tokio::time::timeout(Duration::from_secs(600), session.join(general()))
        .await
        .expect("the call comes back");
    let waited = armed.elapsed();
    assert_eq!(answer, Err(TransportError::Timeout));
    assert!(
        waited >= CLIENT_SILENCE_TIMEOUT && waited < CLIENT_SILENCE_TIMEOUT + PATIENCE,
        "at the bound: {waited:?}"
    );
    assert_eq!(
        session.events(0).await.map(|e| e.len()),
        Err(TransportError::Timeout),
        "the session ends with the same code"
    );
    drop(server);
}

/// A reader paused on a full buffer is not reading: the bound is
/// suspended, and the fate of a client that never drains is the server's
/// wedge close. Drained, the reader reads again and the bound starts
/// afresh -- the control, ending `Timeout` once it has.
#[tokio::test(start_paused = true)]
async fn a_paused_reader_does_not_time_out() {
    use interweave_ipc_protocol::CLIENT_SILENCE_TIMEOUT;
    use interweave_transport_api::TransportError;
    let script = Script::new();
    let (session, mut server) = opened(&script, 1, &["events", "commands"]).await;
    ping(&mut server).await;
    server.event(0).await;
    server.event(1).await;
    tokio::time::sleep(Duration::from_secs(600)).await;
    assert_eq!(
        session.events(0).await.map(|e| e.len()),
        Ok(0),
        "paused for ten minutes, still live"
    );
    assert!(
        !session
            .events(usize::MAX)
            .await
            .expect("drained")
            .is_empty()
    );
    tokio::time::sleep(CLIENT_SILENCE_TIMEOUT / 2).await;
    assert_eq!(
        session.events(0).await.map(|e| e.len()),
        Ok(0),
        "the bound starts afresh as the reader resumes, not from before the pause"
    );
    tokio::time::sleep(CLIENT_SILENCE_TIMEOUT / 2 + Duration::from_secs(1)).await;
    assert_eq!(
        session.events(0).await.map(|e| e.len()),
        Err(TransportError::Timeout),
        "reading again, the bound ran"
    );
    drop(server);
}

/// A healthy server pinging at the default interval never lets the bound
/// fire.
#[tokio::test(start_paused = true)]
async fn a_server_pinging_at_the_default_interval_never_times_out() {
    let script = Script::new();
    let (session, mut server) = opened(&script, 8, &["events", "commands"]).await;
    for _ in 0..20 {
        ping(&mut server).await;
        tokio::time::sleep(Duration::from_secs(30)).await;
    }
    assert_eq!(
        session.events(0).await.map(|e| e.len()),
        Ok(0),
        "live after ten minutes of pings"
    );
}

/// A server that ends the connection itself with a `close` frame -- here
/// answering the client's Finish, after `close` asked -- is reported by
/// `close`, however the timing falls.
#[tokio::test]
async fn close_reports_a_server_end_even_after_it_asked() {
    let script = Script::new();
    let (session, mut server) = opened(&script, 8, &["events", "commands"]).await;
    let (closed, ()) = tokio::join!(session.close(), async {
        assert!(server.read().await.is_none(), "the client sent its Finish");
        server
            .write(&json!({"type": "close", "code": "ShuttingDown"}))
            .await;
        drop(server);
    });
    assert_eq!(
        closed,
        Err(CloseError::empty(TransportError::ShuttingDown)),
        "the server's own end, not the answer to the Finish"
    );
}

/// How many of `events` are the scripted server's `peer.disconnected`.
fn disconnects(events: &[SessionEvent]) -> usize {
    events
        .iter()
        .filter(|event| {
            matches!(
                event,
                SessionEvent::Local(LocalSessionEvent::PeerDisconnected { .. })
            )
        })
        .count()
}

/// A close the server ends with a `close` frame after its Finish -- a
/// stop racing the close (`ShuttingDown`, after the stop's own
/// hand-over), a hand-over its bounds cut short (`Timeout`), or the
/// server's own session close failing (that failure's code,
/// `BackendUnavailable` when the runtime is gone: the reader takes any
/// code from the frame) -- is an error, and the error carries everything the close received: the
/// server's state first, what the buffer held and what was written after
/// the Finish, more than the buffer's bound. The control is the clean
/// end, which answers the same events as `Ok`. As the gap was found, an
/// error return dropped every event the close had already read.
#[tokio::test]
async fn a_close_ended_another_way_carries_what_it_read() {
    const BEFORE: u64 = 2;
    const AFTER: u64 = 10;
    for code in [
        None,
        Some("ShuttingDown"),
        Some("Timeout"),
        Some("BackendUnavailable"),
    ] {
        let script = Script::new();
        let (session, mut server) = opened(&script, 2, &["events", "commands"]).await;
        server
            .write(&json!({"type": "server_state", "health": "healthy"}))
            .await;
        for sequence in 0..BEFORE {
            server.event(sequence).await;
        }
        let (closed, ()) = tokio::join!(session.close(), async {
            assert!(server.read().await.is_none(), "the client sent its Finish");
            for sequence in BEFORE..BEFORE + AFTER {
                server.event(sequence).await;
            }
            if let Some(code) = code {
                server.write(&json!({"type": "close", "code": code})).await;
            }
            drop(server);
        });
        let (remainder, failed) = match closed {
            Ok(remainder) => (remainder, None),
            Err(failed) => (failed.remainder, Some(failed.code)),
        };
        let want = code.map(|code| match code {
            "ShuttingDown" => TransportError::ShuttingDown,
            "BackendUnavailable" => TransportError::BackendUnavailable,
            _ => TransportError::Timeout,
        });
        assert_eq!(failed, want, "the server's code, or Ok at a clean end");
        assert!(
            matches!(
                remainder.first(),
                Some(SessionEvent::Local(LocalSessionEvent::ServerState { .. }))
            ),
            "{code:?}: the state first: {remainder:?}"
        );
        assert_eq!(
            disconnects(&remainder),
            usize::try_from(BEFORE + AFTER).expect("fits"),
            "{code:?}: what the buffer held and what the server wrote after the finish"
        );
    }
}

/// A server that never ends the stream is given up on after `CLOSE_WAIT`,
/// `Timeout`, and the error carries what the close had read by then.
#[tokio::test(start_paused = true)]
async fn a_close_that_times_out_carries_what_it_read() {
    const AFTER: u64 = 5;
    let script = Script::new();
    let (session, mut server) = opened(&script, 2, &["events", "commands"]).await;
    let started = tokio::time::Instant::now();
    let (closed, _held_open) = tokio::join!(session.close(), async {
        assert!(server.read().await.is_none(), "the client sent its Finish");
        for sequence in 0..AFTER {
            server.event(sequence).await;
        }
        // Returned, not dropped: the stream stays open past the wait.
        server
    });
    assert!(started.elapsed() >= CLOSE_WAIT, "{:?}", started.elapsed());
    let failed = closed.expect_err("no end in time");
    assert_eq!(failed.code, TransportError::Timeout);
    assert_eq!(
        disconnects(&failed.remainder),
        usize::try_from(AFTER).expect("fits"),
        "what was read before the wait ran out: {:?}",
        failed.remainder
    );
}

/// Closing a connection that has already ended hands back what its
/// buffer still held, with the end's code: received, so not dropped.
#[tokio::test]
async fn closing_an_ended_connection_hands_back_its_buffer() {
    const HELD: u64 = 3;
    let script = Script::new();
    let (session, mut server) = opened(&script, 8, &["events", "commands"]).await;
    for sequence in 0..HELD {
        server.event(sequence).await;
    }
    drop(server);
    let deadline = tokio::time::Instant::now() + PATIENCE;
    // `events(0)` answers the end without taking what is buffered.
    while session.events(0).await.is_ok() {
        assert!(tokio::time::Instant::now() < deadline, "the end is seen");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let failed = session.close().await.expect_err("an ended connection");
    assert_eq!(failed.code, TransportError::BackendUnavailable);
    assert_eq!(
        disconnects(&failed.remainder),
        usize::try_from(HELD).expect("fits"),
        "{:?}",
        failed.remainder
    );
}

/// `status_result` hands back the result object whole: the IPC server's
/// counters, which the neutral `AdminStatus` has no field for, arrive as
/// the daemon sent them.
#[tokio::test]
async fn the_status_result_carries_the_servers_counters() {
    use interweave_local_client_api::{AdminBinding as _, AdminCapability};
    let script = Script::new();
    let (admin, mut server) = tokio::join!(
        script.binding.admin([AdminCapability::Status].into()),
        async {
            let (stream, _) = script.admin.accept().await.expect("accepts");
            let mut server = Server {
                stream,
                buf: Vec::new(),
            };
            assert!(matches!(server.read().await, Some(Frame::Hello(_))));
            server
                .write(&json!({
                    "type": "hello_response",
                    "ipc_version": {"major": 3, "minor": 0},
                    "transport_contract_version": "3.0",
                    "peer": PEER,
                    "granted_capabilities": ["admin.status"]
                }))
                .await;
            server
        }
    );
    let admin = admin.expect("an admin port");
    let (status, ()) = tokio::join!(admin.status_result(), async {
        let id = server.request_id().await;
        server
            .write(
                &json!({"type": "response", "id": id, "ok": true, "result": {
                    "health": "healthy",
                    "peer": PEER,
                    "connectivity": {
                        "direct_inbound": "unknown",
                        "relay_inbound": "unavailable",
                        "active_relay_reservations": 0,
                        "target_relay_reservations": 0,
                        "active_relayed_peer_paths": 0,
                        "hole_punch_inflight": 0,
                        "preferred_path_policy": "direct_first",
                        "updated_at": 0
                    },
                    "ipc": {
                        "data_connections": 3,
                        "admin_connections": 1,
                        "active_leases": 2,
                        "cross_domain_capability_denied_total": 5,
                        "peer_credential_refused_total": 7
                    }
                }}),
            )
            .await;
    });
    let status = status.expect("answered");
    assert_eq!(
        (
            status.ipc.data_connections,
            status.ipc.cross_domain_capability_denied_total,
            status.ipc.peer_credential_refused_total,
        ),
        (3, 5, 7),
        "the server's counters, whole"
    );
}

/// A shutdown with no grace sends none -- the daemon's default -- and one
/// with a grace sends it, capped at the wire's ceiling.
#[tokio::test]
async fn a_shutdown_without_a_grace_leaves_it_to_the_daemon() {
    use interweave_local_client_api::{AdminBinding as _, AdminCapability, AdminPort as _};
    let script = Script::new();
    let (admin, mut server) = tokio::join!(
        script.binding.admin([AdminCapability::Shutdown].into()),
        async {
            let (stream, _) = script.admin.accept().await.expect("accepts");
            let mut server = Server {
                stream,
                buf: Vec::new(),
            };
            assert!(matches!(server.read().await, Some(Frame::Hello(_))));
            server
                .write(&json!({
                    "type": "hello_response",
                    "ipc_version": {"major": 3, "minor": 0},
                    "transport_contract_version": "3.0",
                    "peer": PEER,
                    "granted_capabilities": ["admin.shutdown"]
                }))
                .await;
            server
        }
    );
    let admin = admin.expect("an admin port");
    let mut sent = Vec::new();
    for grace in [None, Some(Duration::from_secs(3600))] {
        let (asked, ()) = tokio::join!(admin.request_shutdown(grace), async {
            let Some(Frame::Request(request)) = server.read().await else {
                panic!("a request");
            };
            sent.push(
                request
                    .params
                    .as_ref()
                    .map(|p| p.get().to_owned())
                    .unwrap_or_default(),
            );
            server
                .write(&json!({"type": "response", "id": request.id.as_str(), "ok": true, "result": {}}))
                .await;
        });
        asked.expect("asked");
    }
    let (asked, ()) = tokio::join!(admin.shutdown(Duration::from_millis(250)), async {
        let Some(Frame::Request(request)) = server.read().await else {
            panic!("a request");
        };
        sent.push(
            request
                .params
                .as_ref()
                .map(|p| p.get().to_owned())
                .unwrap_or_default(),
        );
        server
            .write(
                &json!({"type": "response", "id": request.id.as_str(), "ok": true, "result": {}}),
            )
            .await;
    });
    asked.expect("asked");
    assert_eq!(
        sent,
        ["{}", r#"{"grace_ms":600000}"#, r#"{"grace_ms":250}"#],
        "absent, capped, as given"
    );
}

/// Every frame written before a ping has been read once its pong comes
/// back: the reader handles frames in order.
async fn settled(server: &mut Server) {
    server
        .write(&json!({"type": "ping", "nonce": "SSSSSSSSSSSSSSSSSSSSSS"}))
        .await;
    assert!(matches!(server.read().await, Some(Frame::Pong(_))));
}

/// The server's `server_state` is held as the session's newest
/// `ServerState`, replaced and never queued: three pushed unread are one,
/// the last, taken ahead of the events buffered beside it, and taken once.
#[tokio::test]
async fn the_newest_server_state_is_held_once() {
    use interweave_local_client_api::{LocalSessionEvent, SessionEvent};
    use interweave_transport_api::Health;
    let script = Script::new();
    let (session, mut server) = opened(&script, 8, &["events", "commands"]).await;
    for health in ["healthy", "degraded", "unavailable"] {
        server
            .write(&json!({"type": "server_state", "health": health}))
            .await;
    }
    server.event(0).await;
    settled(&mut server).await;
    let taken = session.events(usize::MAX).await.expect("events");
    let states: Vec<Health> = taken
        .iter()
        .filter_map(|e| match e {
            SessionEvent::Local(LocalSessionEvent::ServerState {
                health,
                connectivity,
            }) => {
                assert!(connectivity.is_none(), "none was sent");
                Some(*health)
            }
            _ => None,
        })
        .collect();
    assert_eq!(states, [Health::Unavailable], "{taken:?}");
    assert!(
        matches!(
            taken.as_slice(),
            [
                SessionEvent::Local(LocalSessionEvent::ServerState { .. }),
                SessionEvent::Local(LocalSessionEvent::PeerDisconnected { .. })
            ]
        ),
        "the state first, then the event: {taken:?}"
    );
    assert!(session.events(usize::MAX).await.expect("events").is_empty());
}

/// `ready` waits while nothing is owed, resolves on an event buffered
/// without taking it -- `events` after it takes exactly that event -- and
/// resolves at the connection's end, where `events` reports it.
#[tokio::test]
async fn ready_waits_wakes_without_taking_and_resolves_at_the_end() {
    let script = Script::new();
    let (session, mut server) = opened(&script, 8, &["events", "commands"]).await;
    assert!(
        tokio::time::timeout(Duration::from_millis(300), session.ready())
            .await
            .is_err(),
        "nothing owed: it waits"
    );
    let waiting = session.ready();
    tokio::pin!(waiting);
    assert!(
        tokio::time::timeout(Duration::from_millis(50), &mut waiting)
            .await
            .is_err()
    );
    server.event(0).await;
    tokio::time::timeout(PATIENCE, &mut waiting)
        .await
        .expect("woken by the event")
        .expect("ready");
    // Taken nothing: it is still there, once.
    tokio::time::timeout(PATIENCE, session.ready())
        .await
        .expect("still owed")
        .expect("ready");
    assert_eq!(session.events(usize::MAX).await.expect("events").len(), 1);

    drop(server);
    tokio::time::timeout(PATIENCE, session.ready())
        .await
        .expect("the end ends the wait")
        .expect("ready");
    assert!(session.events(1).await.is_err(), "and events reports it");
}

/// A session not granted `events` has nothing to wait for.
#[tokio::test]
async fn ready_needs_events() {
    let script = Script::new();
    let (session, _server) = opened(&script, 8, &["commands"]).await;
    assert_eq!(
        session.ready().await,
        Err(interweave_transport_api::TransportError::CapabilityDenied)
    );
}

/// `ready` takes `&self`, so two tasks may wait on one session: the
/// connection's end ends BOTH waits, not the first alone.
#[tokio::test]
async fn every_concurrent_ready_ends_with_the_connection() {
    let script = Script::new();
    let (session, server) = opened(&script, 8, &["events", "commands"]).await;
    let (a, b) = (session.ready(), session.ready());
    tokio::pin!(a);
    tokio::pin!(b);
    for wait in [a.as_mut(), b.as_mut()] {
        assert!(
            tokio::time::timeout(Duration::from_millis(50), wait)
                .await
                .is_err(),
            "both wait while nothing is owed"
        );
    }
    drop(server);
    let both = async { tokio::join!(a, b) };
    let (a, b) = tokio::time::timeout(PATIENCE, both)
        .await
        .expect("the end ends every wait");
    assert!(a.is_ok() && b.is_ok());
}

/// A `peer.path_changed` event (2.1) reads back as the session's
/// `PeerPathChanged`, its fields as the server sent them.
#[tokio::test]
async fn a_path_change_reads_back_as_the_sessions_notice() {
    use interweave_local_client_api::{LocalSessionEvent, SessionEvent};
    use interweave_transport_api::PeerPath;
    let script = Script::new();
    let (session, mut server) = opened_at(&script, 0).await;
    server.write(&path_changed()).await;
    settled(&mut server).await;
    let taken = session.events(usize::MAX).await.expect("events");
    assert!(
        matches!(
            taken.as_slice(),
            [SessionEvent::Local(LocalSessionEvent::PeerPathChanged {
                previous: Some(PeerPath::Relayed),
                current: PeerPath::Direct,
                observed_at: 7,
                reason_class,
                ..
            })] if reason_class == "dcutr"
        ),
        "{taken:?}"
    );
}

/// A route's begin -- `peer.path_changed` with no `previous` -- reads
/// back on a 3.0 connection: the shape 2.4 brought is the one 3.0 holds.
#[tokio::test]
async fn a_route_notice_reads_back_on_a_three_zero_connection() {
    use interweave_local_client_api::{LocalSessionEvent, SessionEvent};
    use interweave_transport_api::PeerPath;
    let script = Script::new();
    let (session, mut server) = opened_at(&script, 0).await;
    server
        .write(&json!({
            "type": "event", "sequence": 0, "event_type": "peer.path_changed",
            "data": {"peer": PEER, "current": "relayed",
                     "reason_class": "route_established", "observed_at": 7}
        }))
        .await;
    settled(&mut server).await;
    let taken = session.events(usize::MAX).await.expect("events");
    assert!(
        matches!(
            taken.as_slice(),
            [SessionEvent::Local(LocalSessionEvent::PeerPathChanged {
                previous: None,
                current: PeerPath::Relayed,
                ..
            })]
        ),
        "{taken:?}"
    );
}

/// A session opened with events, the server selecting IPC 3.`minor`.
async fn opened_at(script: &Script, minor: u64) -> (interweave_ipc_client::IpcSession, Server) {
    let (session, server) = tokio::join!(script.binding.open(request()), async {
        let mut server = Server::accept(&script.listener).await;
        server.grant_at(minor, 8, &["events", "commands"]).await;
        server
    });
    (session.expect("opens"), server)
}

fn path_changed() -> serde_json::Value {
    json!({
        "type": "event", "sequence": 0, "event_type": "peer.path_changed",
        "data": {"peer": PEER, "previous": "relayed", "current": "direct",
                 "reason_class": "dcutr", "observed_at": 7}
    })
}

/// The server's end of the next admin connection, its hello read: the
/// capabilities it asked, in wire order.
async fn admin_hello(script: &Script) -> (Server, Vec<String>) {
    // Bounded: a client that never connects is the result, not a hang.
    let (stream, _) = tokio::time::timeout(PATIENCE, script.admin.accept())
        .await
        .expect("the client connects in time")
        .expect("accepts");
    let mut server = Server {
        stream,
        buf: Vec::new(),
    };
    let Some(Frame::Hello(hello)) = server.read().await else {
        panic!("a hello");
    };
    let asked = hello
        .requested_capabilities
        .iter()
        .map(|c| {
            serde_json::to_value(c)
                .expect("ser")
                .as_str()
                .expect("a name")
                .to_owned()
        })
        .collect();
    (server, asked)
}

async fn admin_response(server: &mut Server, minor: u64, granted: &[&str]) {
    server
        .write(&json!({
            "type": "hello_response",
            "ipc_version": {"major": 3, "minor": minor},
            "transport_contract_version": "3.0",
            "peer": PEER,
            "granted_capabilities": granted
        }))
        .await;
}

/// `admin.trust` (2.1 on major 2) is a 3.0 capability (LOCAL-IPC.md
/// §Version negotiation and phases): a port names it in its first hello,
/// with no probe connection, and holds it; a second port on the same
/// binding asks the same way.
#[tokio::test]
async fn a_trust_port_asks_in_its_first_hello() {
    use interweave_local_client_api::{AdminBinding as _, AdminCapability, AdminPort as _};
    let script = Script::new();
    let wanted = || [AdminCapability::Status, AdminCapability::Trust].into();
    for _ in 0..2 {
        let (admin, _held) = tokio::join!(script.binding.admin(wanted()), async {
            let (mut real, asked) = admin_hello(&script).await;
            assert_eq!(asked, ["admin.status", "admin.trust"], "no probe first");
            admin_response(&mut real, 0, &["admin.status", "admin.trust"]).await;
            real
        });
        assert!(admin.expect("a port").port().holds(AdminCapability::Trust));
    }
}

/// `trust` reads every page through its cursor and joins them, the local
/// peer from the first; a daemon whose cursor does not advance is not
/// followed.
#[tokio::test]
async fn trust_reads_every_page_and_refuses_a_cursor_that_does_not_move() {
    use interweave_local_client_api::{AdminBinding as _, AdminCapability, AdminPort as _};
    use interweave_transport_api::{TransportError, TransportIdentity};
    const OTHER: &str = "QmYyQSo1c1Ym7orWxLYvCrM2EmxFTANf8wXmmE7DWjhx5N";
    const THIRD: &str = "QmZyQSo1c1Ym7orWxLYvCrM2EmxFTANf8wXmmE7DWjhx5N";
    let script = Script::new();
    let (admin, mut server) = tokio::join!(
        script.binding.admin([AdminCapability::Trust].into()),
        async {
            let (mut real, _) = admin_hello(&script).await;
            admin_response(&mut real, 0, &["admin.trust"]).await;
            real
        }
    );
    let admin = admin.expect("a port");
    let answer = async |server: &mut Server, result: serde_json::Value| -> Option<String> {
        let Some(Frame::Request(request)) = server.read().await else {
            panic!("a request");
        };
        let after = request.params.as_ref().map(|p| p.get().to_owned());
        server
            .write(&json!({"type": "response", "id": request.id.as_str(), "ok": true, "result": result}))
            .await;
        after
    };
    let (view, afters) = tokio::join!(admin.trust(), async {
        let first = answer(
            &mut server,
            json!({"local_peer": PEER, "allowed": [{"peer": OTHER, "persisted": true, "source": "configured"}], "next": OTHER}),
        )
        .await;
        let second = answer(
            &mut server,
            json!({"allowed": [{"peer": THIRD, "persisted": true, "source": "administered"}]}),
        )
        .await;
        (first, second)
    });
    let view = view.expect("the policy");
    let id = |s: &str| TransportIdentity::parse(s).expect("peer");
    assert_eq!(view.local_peer, Some(id(PEER)));
    assert_eq!(
        view.allowed,
        [
            interweave_local_client_api::TrustedPeer {
                peer: id(OTHER),
                persisted: true,
                source: interweave_local_client_api::TrustSource::Configured,
            },
            interweave_local_client_api::TrustedPeer {
                peer: id(THIRD),
                persisted: true,
                source: interweave_local_client_api::TrustSource::Administered,
            },
        ]
    );
    assert_eq!(afters.0.as_deref(), Some("{}"), "the first page names none");
    assert_eq!(afters.1, Some(format!(r#"{{"after":"{OTHER}"}}"#)));

    let (stuck, ()) = tokio::join!(tokio::time::timeout(PATIENCE, admin.trust()), async {
        for _ in 0..2 {
            answer(
                &mut server,
                json!({"allowed": [{"peer": OTHER, "persisted": true, "source": "configured"}], "next": OTHER}),
            )
            .await;
        }
    });
    assert_eq!(
        stuck.expect("refused, not followed"),
        Err(TransportError::Internal)
    );
}

/// The selected version is checked, not adopted (LOCAL-IPC.md §Version
/// negotiation): the client offers 3.`IPC_MAX_MINOR`, so a server may
/// select that major and a minor no higher. A minor above the offer
/// (refused by the client) or another major -- major 2 among them, 2.13
/// included -- (refused by the frame's parser) opens nothing and is the
/// server's violation; the controls, every minor up to the offer, open.
#[tokio::test]
async fn a_selected_version_the_client_did_not_offer_is_a_protocol_violation() {
    use interweave_ipc_protocol::IPC_MAX_MINOR;
    use interweave_transport_api::TransportError;
    let script = Script::new();
    for (major, minor) in [
        (3, IPC_MAX_MINOR + 1),
        (2, 0),
        (2, 13),
        (4, 0),
        (1, 0),
        (3, u64::MAX),
    ] {
        let (session, ()) = tokio::join!(script.binding.open(request()), async {
            let mut server = Server::accept(&script.listener).await;
            assert!(matches!(server.read().await, Some(Frame::Hello(_))));
            server
                .write(&json!({
                    "type": "hello_response",
                    "ipc_version": {"major": major, "minor": minor},
                    "transport_contract_version": "3.0",
                    "peer": PEER,
                    "endpoint": HUMAN,
                    "endpoint_lease_epoch": "AAAAAAAAAAAAAAAAAAAAAQ",
                    "event_queue": 8,
                    "granted_capabilities": ["events", "commands"]
                }))
                .await;
            assert!(server.read().await.is_none(), "{major}.{minor}: ended");
        });
        assert_eq!(
            session.err(),
            Some(TransportError::ProtocolViolation),
            "{major}.{minor}"
        );
    }
    for minor in 0..=IPC_MAX_MINOR {
        // The control: `opened_at` expects it to open.
        let _opened = opened_at(&script, minor).await;
    }
}

/// An admin hello answered with a minor above the offer is refused; the
/// next port on the binding is opened as any other (the control).
#[tokio::test]
async fn an_admin_answer_above_the_offer_is_refused() {
    use interweave_ipc_protocol::IPC_MAX_MINOR;
    use interweave_local_client_api::{AdminBinding as _, AdminCapability, AdminPort as _};
    use interweave_transport_api::TransportError;
    let script = Script::new();
    let wanted = || [AdminCapability::Status, AdminCapability::Trust].into();
    let (admin, ()) = tokio::join!(script.binding.admin(wanted()), async {
        let (mut first, _) = admin_hello(&script).await;
        admin_response(&mut first, IPC_MAX_MINOR + 1, &["admin.status"]).await;
        assert!(first.read().await.is_none(), "ended");
    });
    assert_eq!(admin.err(), Some(TransportError::ProtocolViolation));

    let (admin, _held) = tokio::join!(script.binding.admin(wanted()), async {
        let (mut real, asked) = admin_hello(&script).await;
        assert_eq!(asked, ["admin.status", "admin.trust"]);
        admin_response(&mut real, 0, &["admin.status", "admin.trust"]).await;
        real
    });
    assert!(
        admin
            .expect("the control: a port")
            .port()
            .holds(AdminCapability::Trust)
    );
}

/// `peers` reads every page through its cursor on a 3.0 connection and
/// joins them (`admin.peers.list` was 2.2's on major 2).
#[tokio::test]
async fn peers_reads_every_page_at_three_zero() {
    use interweave_local_client_api::{
        AdminBinding as _, AdminCapability, AdminPort as _, PeerOutcome,
    };
    use interweave_transport_api::TransportIdentity;
    const OTHER: &str = "QmYyQSo1c1Ym7orWxLYvCrM2EmxFTANf8wXmmE7DWjhx5N";
    const THIRD: &str = "QmZyQSo1c1Ym7orWxLYvCrM2EmxFTANf8wXmmE7DWjhx5N";
    {
        let minor = 0;
        let script = Script::new();
        let (admin, mut server) = tokio::join!(
            script.binding.admin([AdminCapability::Status].into()),
            async {
                let (mut server, _) = admin_hello(&script).await;
                admin_response(&mut server, minor, &["admin.status"]).await;
                server
            }
        );
        let admin = admin.expect("a port");
        let answer = async |server: &mut Server, result: serde_json::Value| -> Option<String> {
            let Some(Frame::Request(request)) = server.read().await else {
                panic!("a request");
            };
            let after = request.params.as_ref().map(|p| p.get().to_owned());
            server
                .write(&json!({"type": "response", "id": request.id.as_str(), "ok": true, "result": result}))
                .await;
            after
        };
        let (rows, afters) = tokio::join!(admin.peers(), async {
            let first = answer(
                &mut server,
                json!({"peers": [{"peer": OTHER, "connected": true, "last_outcome": "connected"}], "next": OTHER}),
            )
            .await;
            let second = answer(
                &mut server,
                json!({"peers": [{"peer": THIRD, "connected": false, "backoff_until": 7, "last_outcome": "denied"}]}),
            )
            .await;
            (first, second)
        });
        let rows = rows.expect("the rows");
        let id = |s: &str| TransportIdentity::parse(s).expect("peer");
        assert_eq!(
            rows.iter().map(|r| r.peer.clone()).collect::<Vec<_>>(),
            [id(OTHER), id(THIRD)]
        );
        assert_eq!(rows[1].backoff_until, Some(7));
        assert_eq!(rows[1].last_outcome, Some(PeerOutcome::Denied));
        assert_eq!(afters.0.as_deref(), Some("{}"), "the first page names none");
        assert_eq!(afters.1, Some(format!(r#"{{"after":"{OTHER}"}}"#)));
    }
}

/// The endpoint list is read in the one row 3.0 serves, the 2.5 row,
/// `persisted: true`; a row `persisted: false` -- the 2.0 row -- is
/// refused `Internal`, never read as a value.
#[tokio::test]
async fn an_endpoint_row_is_read_only_in_the_shape_three_zero_serves() {
    use interweave_local_client_api::{AdminBinding as _, AdminCapability, AdminPort as _};
    use interweave_transport_api::TransportError;
    for (minor, persisted, read) in [
        (0, true, Ok(true)),
        (0, false, Err(TransportError::Internal)),
    ] {
        let case = format!("3.{minor} persisted={persisted}");
        let script = Script::new();
        let (admin, mut server) = tokio::join!(
            script.binding.admin([AdminCapability::Endpoints].into()),
            async {
                let (mut server, _) = admin_hello(&script).await;
                admin_response(&mut server, minor, &["admin.endpoints"]).await;
                server
            }
        );
        let admin = admin.expect("a port");
        let (rows, ()) = tokio::join!(tokio::time::timeout(PATIENCE, admin.leases()), async {
            let Some(Frame::Request(request)) = server.read().await else {
                panic!("a request");
            };
            assert_eq!(request.method.as_str(), "admin.endpoints.list");
            server
                .write(
                    &json!({"type": "response", "id": request.id.as_str(), "ok": true,
                    "result": {"endpoints": [{"id": HUMAN, "source": "authored", "advertise": false, "enabled": false,
                        "default": false, "persisted": persisted}]}}),
                )
                .await;
        });
        let rows = rows.expect("answered");
        assert_eq!(
            rows.map(|rows| rows.iter().map(|r| r.persisted).collect::<Vec<_>>()),
            read.map(|p| vec![p]),
            "{case}"
        );
        // The same gate on transportctl's raw read, which leases() wraps:
        // a row in the other shape is refused there too (#261
        // review area 2 F2).
        let (list, ()) = tokio::join!(
            tokio::time::timeout(PATIENCE, admin.endpoints_result()),
            async {
                let Some(Frame::Request(request)) = server.read().await else {
                    panic!("a request");
                };
                server
                    .write(
                        &json!({"type": "response", "id": request.id.as_str(), "ok": true,
                        "result": {"endpoints": [{"id": HUMAN, "source": "authored", "advertise": false, "enabled": false,
                            "default": false, "persisted": persisted}]}}),
                    )
                    .await;
            }
        );
        assert_eq!(
            list.expect("answered").map(|list| list
                .endpoints
                .iter()
                .map(|r| r.persisted)
                .collect::<Vec<_>>()),
            read.map(|p| vec![p]),
            "{case}: endpoints_result"
        );
    }
}

/// A set's result is `trust-set-result` (the 2.10 shape, the one 3.0
/// serves): a superseded set read as the refusal it names, and the 2.1
/// empty result refused as a shape 3.0 does not have. The scripted daemon
/// answers each.
#[tokio::test]
async fn a_set_reads_trust_set_result() {
    use interweave_local_client_api::{
        AdminBinding as _, AdminCapability, AdminPort as _, TrustChange, TrustRefusal,
    };
    use interweave_transport_api::{TransportError, TransportIdentity};
    const OTHER: &str = "QmYyQSo1c1Ym7orWxLYvCrM2EmxFTANf8wXmmE7DWjhx5N";
    let since = 0;
    for (minor, result, read) in [
        (
            since,
            json!({"outcome": "refused", "refused": "superseded"}),
            Ok(TrustChange::Refused(TrustRefusal::Superseded)),
        ),
        (since, json!({"outcome": "set"}), Ok(TrustChange::Set)),
        (since, json!({}), Err(TransportError::ProtocolViolation)),
    ] {
        let script = Script::new();
        let (admin, mut server) = tokio::join!(
            script.binding.admin([AdminCapability::Trust].into()),
            async {
                let (mut server, _) = admin_hello(&script).await;
                admin_response(&mut server, minor, &["admin.trust"]).await;
                server
            }
        );
        let admin = admin.expect("a port");
        let (set, ()) = tokio::join!(
            tokio::time::timeout(
                PATIENCE,
                admin.set_trust(TransportIdentity::parse(OTHER).expect("peer"), false)
            ),
            async {
                let Some(Frame::Request(request)) = server.read().await else {
                    panic!("the set reaches the daemon");
                };
                server
                    .write(&json!({"type": "response", "id": request.id.as_str(), "ok": true, "result": result}))
                    .await;
            }
        );
        assert_eq!(set.expect("answered"), read, "3.{minor}: {result}");
    }
}

/// The endpoint dimension over the wire (IPC 3.0, ADR-0067 decision 6):
/// each of the three port methods sends the request frame the contract
/// names and reads its answer. The list pages through the cursor, one
/// direction a call, and joins the rows with the `set` the daemon names;
/// the operator's list is the control in the same run, its frame carrying
/// neither new member.
#[tokio::test]
async fn the_endpoint_methods_send_their_frames_and_read_their_answers() {
    use interweave_local_client_api::{
        AdminBinding as _, AdminCapability, AdminPort as _, EndpointSetKind, TrustChange,
        TrustDirection, TrustSeed,
    };
    use interweave_transport_api::{EndpointId, TransportIdentity};
    const OTHER: &str = "QmYyQSo1c1Ym7orWxLYvCrM2EmxFTANf8wXmmE7DWjhx5N";
    const THIRD: &str = "QmZyQSo1c1Ym7orWxLYvCrM2EmxFTANf8wXmmE7DWjhx5N";
    let endpoint = interweave_test_support::endpoint_keys::endpoint_id("human");
    let script = Script::new();
    let (admin, mut server) = tokio::join!(
        script.binding.admin([AdminCapability::Trust].into()),
        async {
            let (mut real, _) = admin_hello(&script).await;
            admin_response(&mut real, 0, &["admin.trust"]).await;
            real
        }
    );
    let admin = admin.expect("a port");
    let answer = async |server: &mut Server, result: serde_json::Value| -> (String, String) {
        let Some(Frame::Request(request)) = server.read().await else {
            panic!("a request");
        };
        let frame = (
            request.method.clone(),
            request
                .params
                .as_ref()
                .map(|p| p.get().to_owned())
                .unwrap_or_default(),
        );
        server
            .write(&json!({"type": "response", "id": request.id.as_str(), "ok": true, "result": result}))
            .await;
        frame
    };
    let id = |s: &str| TransportIdentity::parse(s).expect("peer");
    let ep: &EndpointId = &endpoint;

    let (view, frames) = tokio::join!(
        admin.endpoint_trust(endpoint.clone(), TrustDirection::Outbound),
        async {
            let first = answer(
            &mut server,
            json!({"set": "own", "allowed": [{"peer": OTHER, "persisted": true, "source": "administered"}], "next": OTHER}),
        )
        .await;
            let second = answer(
            &mut server,
            json!({"set": "own", "allowed": [{"peer": THIRD, "persisted": true, "source": "administered"}]}),
        )
        .await;
            (first, second)
        }
    );
    let view = view.expect("the set");
    assert_eq!(view.set, EndpointSetKind::Own);
    assert_eq!(
        view.allowed
            .iter()
            .map(|row| row.peer.clone())
            .collect::<Vec<_>>(),
        [id(OTHER), id(THIRD)]
    );
    assert_eq!(frames.0.0, "admin.trust.list");
    assert_eq!(
        frames.0.1,
        format!(r#"{{"endpoint":"{}","direction":"outbound"}}"#, ep.as_str())
    );
    assert_eq!(
        frames.1.1,
        format!(
            r#"{{"after":"{OTHER}","endpoint":"{}","direction":"outbound"}}"#,
            ep.as_str()
        ),
        "the cursor rides with the endpoint and direction"
    );

    let (change, frame) = tokio::join!(
        admin.set_endpoint_trust(endpoint.clone(), id(OTHER), true),
        answer(&mut server, json!({"outcome": "set"}))
    );
    assert_eq!(change, Ok(TrustChange::Set));
    assert_eq!(frame.0, "admin.trust.set");
    assert_eq!(
        frame.1,
        format!(
            r#"{{"peer":"{OTHER}","allowed":true,"endpoint":"{}"}}"#,
            ep.as_str()
        )
    );
    let (change, frame) = tokio::join!(
        admin.set_trust(id(OTHER), false),
        answer(&mut server, json!({"outcome": "set"}))
    );
    assert_eq!(change, Ok(TrustChange::Set));
    assert_eq!(
        frame.1,
        format!(r#"{{"peer":"{OTHER}","allowed":false}}"#),
        "the control: the operator's set names no endpoint"
    );

    for (outcome, seed) in [
        ("seeded", TrustSeed::Seeded),
        ("present", TrustSeed::Present),
    ] {
        let (read, frame) = tokio::join!(
            admin.seed_endpoint_trust(endpoint.clone()),
            answer(&mut server, json!({ "outcome": outcome }))
        );
        assert_eq!(read, Ok(seed));
        assert_eq!(frame.0, "admin.trust.seed");
        assert_eq!(frame.1, format!(r#"{{"endpoint":"{}"}}"#, ep.as_str()));
    }
}

/// A daemon that answers an endpoint list without `set`, or with a `set`
/// that changes between pages, is read as the operator's list would be
/// misread: `Internal`. A daemon that does not know `admin.trust.seed`
/// answers it as it answers any unknown method, `ProtocolUnsupported`,
/// which the client passes on as it does for an absent method; an unknown
/// endpoint is the daemon's `EndpointUnknown`, passed on.
#[tokio::test]
async fn an_endpoint_answer_is_checked_and_a_daemons_refusals_are_passed_on() {
    use interweave_local_client_api::{
        AdminBinding as _, AdminCapability, AdminPort as _, TrustDirection,
    };
    use interweave_transport_api::TransportError;
    const OTHER: &str = "QmYyQSo1c1Ym7orWxLYvCrM2EmxFTANf8wXmmE7DWjhx5N";
    const THIRD: &str = "QmZyQSo1c1Ym7orWxLYvCrM2EmxFTANf8wXmmE7DWjhx5N";
    let endpoint = interweave_test_support::endpoint_keys::endpoint_id("human");
    let script = Script::new();
    let (admin, mut server) = tokio::join!(
        script.binding.admin([AdminCapability::Trust].into()),
        async {
            let (mut real, _) = admin_hello(&script).await;
            admin_response(&mut real, 0, &["admin.trust"]).await;
            real
        }
    );
    let admin = admin.expect("a port");
    let reply = async |server: &mut Server, body: serde_json::Value| {
        let Some(Frame::Request(request)) = server.read().await else {
            panic!("a request");
        };
        let mut frame = json!({"type": "response", "id": request.id.as_str()});
        frame
            .as_object_mut()
            .expect("object")
            .extend(body.as_object().expect("object").clone());
        server.write(&frame).await;
    };
    let row = |peer: &str| json!({"peer": peer, "persisted": true, "source": "administered"});

    // No `set`: the operator's page, which this request did not ask for.
    let (read, ()) = tokio::join!(
        tokio::time::timeout(
            PATIENCE,
            admin.endpoint_trust(endpoint.clone(), TrustDirection::Inbound)
        ),
        reply(
            &mut server,
            json!({"ok": true, "result": {"allowed": [row(OTHER)]}})
        )
    );
    assert_eq!(read.expect("answered"), Err(TransportError::Internal));
    // A `set` that moves between pages.
    let (read, ()) = tokio::join!(
        tokio::time::timeout(
            PATIENCE,
            admin.endpoint_trust(endpoint.clone(), TrustDirection::Inbound)
        ),
        async {
            reply(&mut server, json!({"ok": true, "result": {"set": "own", "allowed": [row(OTHER)], "next": OTHER}})).await;
            reply(&mut server, json!({"ok": true, "result": {"set": "inherited", "allowed": [{"peer": THIRD, "persisted": true, "source": "configured"}]}})).await;
        }
    );
    assert_eq!(read.expect("answered"), Err(TransportError::Internal));
    // The control: the same two pages with one `set` are read.
    let (read, ()) = tokio::join!(
        tokio::time::timeout(
            PATIENCE,
            admin.endpoint_trust(endpoint.clone(), TrustDirection::Inbound)
        ),
        async {
            reply(&mut server, json!({"ok": true, "result": {"set": "inherited", "allowed": [row(OTHER)], "next": OTHER}})).await;
            reply(&mut server, json!({"ok": true, "result": {"set": "inherited", "allowed": [{"peer": THIRD, "persisted": true, "source": "configured"}]}})).await;
        }
    );
    assert_eq!(read.expect("answered").expect("read").allowed.len(), 2);
    // The daemon's refusals, passed on.
    for code in ["ProtocolUnsupported", "EndpointUnknown"] {
        let (read, ()) = tokio::join!(
            admin.seed_endpoint_trust(endpoint.clone()),
            reply(&mut server, json!({"ok": false, "error": {"code": code}}))
        );
        assert_eq!(
            read,
            Err(match code {
                "ProtocolUnsupported" => TransportError::ProtocolUnsupported,
                _ => TransportError::EndpointUnknown,
            })
        );
    }
}

/// A trust row without its source -- the 2.1 row -- is a daemon this
/// client cannot read truthfully on 3.0: `Internal`, not a guessed
/// source.
#[tokio::test]
async fn a_trust_row_without_its_source_is_refused() {
    use interweave_local_client_api::{AdminBinding as _, AdminCapability, AdminPort as _};
    use interweave_transport_api::TransportError;
    const OTHER: &str = "QmYyQSo1c1Ym7orWxLYvCrM2EmxFTANf8wXmmE7DWjhx5N";
    {
        let minor = 0;
        let script = Script::new();
        let (admin, mut server) = tokio::join!(
            script.binding.admin([AdminCapability::Trust].into()),
            async {
                let (mut server, _) = admin_hello(&script).await;
                admin_response(&mut server, minor, &["admin.trust"]).await;
                server
            }
        );
        let admin = admin.expect("a port");
        let (read, ()) = tokio::join!(tokio::time::timeout(PATIENCE, admin.trust()), async {
            let Some(Frame::Request(request)) = server.read().await else {
                panic!("a request");
            };
            server
                .write(
                    &json!({"type": "response", "id": request.id.as_str(), "ok": true,
                    "result": {"allowed": [{"peer": OTHER, "persisted": false}]}}),
                )
                .await;
        });
        assert_eq!(
            read.expect("answered"),
            Err(TransportError::Internal),
            "a 2.1 row on a 3.0 connection"
        );
    }
}

/// The `admin.peers` address methods (2.7 on major 2) are 3.0's: the
/// capability is asked in the first hello, a refusal reads back as the
/// rule it names, and the list as its rows.
#[tokio::test]
async fn the_address_methods_are_sent_at_three_zero_and_a_refusal_reads_back_by_name() {
    use interweave_local_client_api::{
        AddressChange, AddressRefusal, AddressSource, AdminBinding as _, AdminCapability,
        AdminPort as _,
    };
    const ADDRESS: &str =
        "/ip4/127.0.0.1/tcp/4001/p2p/QmYyQSo1c1Ym7orWxLYvCrM2EmxFTANf8wXmmE7DWjhx5N";
    {
        let minor = 0;
        let script = Script::new();
        let (admin, (mut server, asked)) = tokio::join!(
            script.binding.admin([AdminCapability::Peers].into()),
            async {
                let (mut server, asked) = admin_hello(&script).await;
                let granted: Vec<&str> = asked.iter().map(String::as_str).collect();
                admin_response(&mut server, minor, &granted).await;
                (server, asked)
            }
        );
        let admin = admin.expect("a port");
        assert_eq!(asked, ["admin.peers"]);
        let (add, ()) = tokio::join!(
            tokio::time::timeout(PATIENCE, admin.add_bootstrap_address(ADDRESS.to_owned())),
            async {
                let Some(Frame::Request(request)) = server.read().await else {
                    panic!("the add reaches the daemon");
                };
                assert_eq!(request.method.as_str(), "admin.peers.add_address");
                server
                    .write(&json!({"type": "response", "id": request.id.as_str(), "ok": true,
                        "result": {"outcome": "refused", "refused": "special_use", "detail": "loopback"}}))
                    .await;
            }
        );
        assert_eq!(
            add.expect("answered"),
            Ok(AddressChange::Refused {
                reason: AddressRefusal::SpecialUse,
                detail: "loopback".to_owned()
            })
        );
        let (list, ()) = tokio::join!(
            tokio::time::timeout(PATIENCE, admin.bootstrap_addresses()),
            async {
                let Some(Frame::Request(request)) = server.read().await else {
                    panic!("the list reaches the daemon");
                };
                assert_eq!(request.method.as_str(), "admin.peers.list_addresses");
                server
                    .write(&json!({"type": "response", "id": request.id.as_str(), "ok": true,
                        "result": {"addresses": [{"address": ADDRESS, "source": "added", "dialled": true}]}}))
                    .await;
            }
        );
        let list = list.expect("answered").expect("the rows");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].source, AddressSource::Added);
        assert!(list[0].dialled);
    }
}

/// `admin.peers.own_addresses` (2.8 on major 2) is a 3.0 method: sent on
/// a 3.0 connection that granted `admin.peers`, the list read back in the
/// order the daemon gave it.
#[tokio::test]
async fn the_own_addresses_read_is_sent_at_three_zero_and_reads_back_in_order() {
    use interweave_local_client_api::{
        AdminBinding as _, AdminCapability, AdminPort as _, OwnAddressKind,
    };
    const PEER: &str = "QmYyQSo1c1Ym7orWxLYvCrM2EmxFTANf8wXmmE7DWjhx5N";
    {
        let minor = 0;
        let script = Script::new();
        let (admin, (mut server, asked)) = tokio::join!(
            script.binding.admin([AdminCapability::Peers].into()),
            async {
                let (mut server, asked) = admin_hello(&script).await;
                let granted: Vec<&str> = asked.iter().map(String::as_str).collect();
                admin_response(&mut server, minor, &granted).await;
                (server, asked)
            }
        );
        let admin = admin.expect("a port");
        assert_eq!(asked, ["admin.peers"], "the capability is 3.0's");
        let (own, ()) = tokio::join!(
            tokio::time::timeout(PATIENCE, admin.own_addresses()),
            async {
                let Some(Frame::Request(request)) = server.read().await else {
                    panic!("the read reaches the daemon");
                };
                assert_eq!(request.method.as_str(), "admin.peers.own_addresses");
                server
                    .write(&json!({"type": "response", "id": request.id.as_str(), "ok": true,
                        "result": {"peer": PEER, "truncated": false, "addresses": [
                            {"address": format!("/ip4/8.8.8.8/tcp/4001/p2p/{PEER}"), "kind": "confirmed_external"},
                            {"address": format!("/ip4/192.168.1.20/tcp/4001/p2p/{PEER}"), "kind": "listen"}
                        ]}}))
                    .await;
            }
        );
        let own = own.expect("answered").expect("the list");
        assert_eq!(own.peer.as_str(), PEER);
        assert_eq!(
            own.addresses.iter().map(|r| r.kind).collect::<Vec<_>>(),
            [OwnAddressKind::ConfirmedExternal, OwnAddressKind::Listen]
        );
        assert!(!own.truncated);
    }
}

/// `admin.peers.add_addresses` (2.9 on major 2) is a 3.0 method: a list
/// of no line or of 17 is refused `InvalidArgument` with nothing sent; a
/// good list is sent whole, a refusal reads back with its line, and an
/// answer whose rows do not match the lines one for one is the daemon's
/// `ProtocolViolation`; the control is the same answer with the right
/// count, read back row for row.
#[tokio::test]
async fn the_all_or_none_add_is_sent_at_three_zero_and_reads_back_line_for_line() {
    use interweave_local_client_api::{
        AddressRefusal, AddressesChange, AdminBinding as _, AdminCapability, AdminPort as _,
        LineChange,
    };
    use interweave_transport_api::TransportError;
    const PEER: &str = "QmYyQSo1c1Ym7orWxLYvCrM2EmxFTANf8wXmmE7DWjhx5N";
    let lines = || {
        vec![
            format!("/ip4/192.168.1.20/tcp/4001/p2p/{PEER}"),
            format!("/ip4/192.168.1.21/tcp/4001/p2p/{PEER}"),
        ]
    };
    {
        let minor = 0;
        let script = Script::new();
        let (admin, mut server) = tokio::join!(
            script.binding.admin([AdminCapability::Peers].into()),
            async {
                let (mut server, asked) = admin_hello(&script).await;
                let granted: Vec<&str> = asked.iter().map(String::as_str).collect();
                admin_response(&mut server, minor, &granted).await;
                server
            }
        );
        let admin = admin.expect("a port");
        let refused_locally = |list: Vec<String>, want: TransportError| {
            let admin = &admin;
            async move {
                assert_eq!(
                    tokio::time::timeout(PATIENCE, admin.add_bootstrap_addresses(list))
                        .await
                        .expect("answered without the daemon"),
                    Err(want)
                );
            }
        };
        let ((), (), nothing) = tokio::join!(
            refused_locally(Vec::new(), TransportError::InvalidArgument),
            refused_locally(
                vec![lines()[0].clone(); 17],
                TransportError::InvalidArgument
            ),
            async { tokio::time::timeout(Duration::from_millis(200), server.read()).await }
        );
        assert!(nothing.is_err(), "no request reached the daemon");

        for (result, want) in [
            (
                json!({"outcome": "refused", "refused": "special_use", "index": 1, "detail": "loopback"}),
                Ok(AddressesChange::Refused {
                    reason: AddressRefusal::SpecialUse,
                    line: Some(1),
                    detail: "loopback".to_owned(),
                }),
            ),
            (
                json!({"outcome": "refused", "refused": "bound", "index": 2}),
                Err(TransportError::ProtocolViolation),
            ),
            (
                json!({"outcome": "added", "lines": [{"outcome": "added"}]}),
                Err(TransportError::ProtocolViolation),
            ),
            (
                json!({"outcome": "added", "lines": [{"outcome": "added"}, {"outcome": "unchanged"}]}),
                Ok(AddressesChange::Added(vec![
                    LineChange::Added,
                    LineChange::Unchanged,
                ])),
            ),
        ] {
            let (got, ()) = tokio::join!(
                tokio::time::timeout(PATIENCE, admin.add_bootstrap_addresses(lines())),
                async {
                    let Some(Frame::Request(request)) = server.read().await else {
                        panic!("the add reaches the daemon");
                    };
                    assert_eq!(request.method.as_str(), "admin.peers.add_addresses");
                    let params: serde_json::Value =
                        serde_json::from_str(request.params.as_ref().expect("params").get())
                            .expect("json");
                    assert_eq!(
                        params,
                        json!({"addresses": lines()}),
                        "sent whole, in order"
                    );
                    server
                        .write(
                            &json!({"type": "response", "id": request.id.as_str(), "ok": true,
                            "result": result}),
                        )
                        .await;
                }
            );
            assert_eq!(got.expect("answered"), want, "{result}");
        }
    }
}

/// `session.losses` (2.11 on major 2) is sent on a 3.0 connection and
/// read as the schema's two counts.
#[tokio::test]
async fn session_losses_is_sent_at_three_zero() {
    let script = Script::new();
    let (session, mut server) = opened_at(&script, 0).await;
    let (answer, ()) = tokio::join!(session.losses(), async {
        let Some(Frame::Request(request)) = server.read().await else {
            panic!("a request");
        };
        assert_eq!(request.method, "session.losses");
        server
            .write(
                &json!({"type": "response", "id": request.id.as_str(), "ok": true,
                           "result": {"queue_overflow": 2, "ingress_refused": 7}}),
            )
            .await;
    });
    assert_eq!(
        answer,
        Ok(interweave_local_client_api::SessionLosses {
            queue_overflow: 2,
            ingress_refused: 7,
        })
    );
}

/// One exchange of `the_endpoint_set_methods_round_trip`: the request's
/// method and params, answered `ok` with `result`, or with the error
/// `code` when one is given.
async fn exchange(
    server: &mut Server,
    result: serde_json::Value,
    code: Option<&str>,
) -> (String, serde_json::Value) {
    let Some(Frame::Request(request)) = server.read().await else {
        panic!("a request");
    };
    let params = request
        .params
        .as_ref()
        .map_or(serde_json::Value::Null, |p| {
            serde_json::from_str(p.get()).expect("json")
        });
    let reply = match code {
        Some(code) => json!({"type": "response", "id": request.id.as_str(), "ok": false,
            "error": {"code": code}}),
        None => json!({"type": "response", "id": request.id.as_str(), "ok": true,
            "result": result}),
    };
    server.write(&reply).await;
    (request.method.clone(), params)
}

/// The endpoint set's four methods (IPC 3.0) round trip: each sends its
/// method with its params and reads its result back -- a refusal as the
/// answer naming its rule, never an error; an error frame as the error.
#[tokio::test]
async fn the_endpoint_set_methods_round_trip() {
    use interweave_local_client_api::{
        AdminBinding as _, AdminCapability, AdminPort as _, AliasChange, AliasRefusal,
        EndpointAddChange, EndpointAddRefusal, EndpointRemoveChange,
    };
    use interweave_transport_api::{EndpointId, TransportError};
    let script = Script::new();
    let (admin, mut server) = tokio::join!(
        script.binding.admin([AdminCapability::Endpoints].into()),
        async {
            let (mut server, _) = admin_hello(&script).await;
            admin_response(&mut server, 0, &["admin.endpoints"]).await;
            server
        }
    );
    let admin = admin.expect("a port");
    let human = EndpointId::parse_derived(HUMAN).expect("derived");
    let key = format!("{HUMAN}.key");

    let (added, sent) = tokio::join!(
        admin.add_endpoint(key.clone(), "work".into(), vec!["human-client".into()]),
        exchange(
            &mut server,
            json!({"outcome": "added", "endpoint": HUMAN}),
            None
        )
    );
    assert_eq!(added, Ok(EndpointAddChange::Added(human.clone())));
    assert_eq!(
        sent,
        (
            "admin.endpoints.add".to_owned(),
            json!({"key": key, "alias": "work", "allowed_client_kinds": ["human-client"]})
        )
    );
    let (refused, _) = tokio::join!(
        admin.add_endpoint(key.clone(), "work".into(), vec![]),
        exchange(
            &mut server,
            json!({"outcome": "refused", "refused": "key_missing", "detail": "gone"}),
            None
        )
    );
    assert_eq!(
        refused,
        Ok(EndpointAddChange::Refused {
            reason: EndpointAddRefusal::KeyMissing,
            detail: "gone".into()
        })
    );

    let (removed, sent) = tokio::join!(
        admin.remove_endpoint(human.clone()),
        exchange(
            &mut server,
            json!({"outcome": "removed", "revoked_epoch": "AAAAAAAAAAAAAAAA"}),
            None
        )
    );
    assert_eq!(
        sent,
        (
            "admin.endpoints.remove".to_owned(),
            json!({"endpoint": HUMAN})
        )
    );
    assert!(matches!(
        removed,
        Ok(EndpointRemoveChange::Removed {
            revoked_epoch: Some(_)
        })
    ));
    let (unknown, _) = tokio::join!(
        admin.remove_endpoint(human.clone()),
        exchange(&mut server, json!(null), Some("EndpointUnknown"))
    );
    assert_eq!(unknown, Err(TransportError::EndpointUnknown));

    let (advertised, sent) = tokio::join!(
        admin.set_endpoint_advertise(human.clone(), true),
        exchange(&mut server, json!({}), None)
    );
    assert_eq!(advertised, Ok(()));
    assert_eq!(
        sent,
        (
            "admin.endpoints.set_advertise".to_owned(),
            json!({"endpoint": HUMAN, "advertise": true})
        )
    );

    let (renamed, sent) = tokio::join!(
        admin.set_endpoint_alias(human.clone(), "office".into()),
        exchange(
            &mut server,
            json!({"outcome": "refused", "refused": "authored"}),
            None
        )
    );
    assert_eq!(
        sent,
        (
            "admin.endpoints.set_alias".to_owned(),
            json!({"endpoint": HUMAN, "alias": "office"})
        )
    );
    assert_eq!(
        renamed,
        Ok(AliasChange::Refused {
            reason: AliasRefusal::Authored,
            detail: String::new()
        })
    );
}

/// An admin port opened against the script, with the server's end of its
/// connection.
async fn admin_opened(script: &Script) -> (interweave_ipc_client::IpcAdmin, Server) {
    use interweave_local_client_api::{AdminBinding as _, AdminCapability};
    let (admin, server) = tokio::join!(
        script.binding.admin([AdminCapability::Status].into()),
        async {
            let (mut server, _) = admin_hello(script).await;
            admin_response(&mut server, 0, &["admin.status"]).await;
            server
        }
    );
    (admin.expect("an admin port"), server)
}

/// An admin port's close (`LOCAL-CLIENT.md` §5, A 2026-12-02) shuts the
/// write half and answers `Ok` only at the server's end of stream: the
/// close is still waiting after the server read the client's end and
/// before it ended its own half, and answers once it did. The server
/// frees the place before that end (`LOCAL-IPC.md` §Multiple clients), so
/// the end is the client's signal that the place is free.
#[tokio::test]
async fn an_admin_close_answers_ok_at_the_servers_end() {
    use interweave_local_client_api::AdminPort as _;
    let script = Script::new();
    let (admin, mut server) = admin_opened(&script).await;
    let mut closing = tokio::spawn(admin.close());
    assert!(
        server.read().await.is_none(),
        "the client shut its write half"
    );
    // The control: with the server's half still open, the close waits.
    assert!(
        tokio::time::timeout(Duration::from_millis(200), &mut closing)
            .await
            .is_err(),
        "answered before the server ended the stream"
    );
    server.stream.shutdown().await.expect("the server's end");
    let closed = tokio::time::timeout(PATIENCE, closing)
        .await
        .expect("answered at the end")
        .expect("joins");
    assert_eq!(closed, Ok(()));
}

/// A server that ends the connection another way -- a stop racing the
/// close, `close{ShuttingDown}` -- is the close's error, carrying that
/// code: the place is then not known to be free.
#[tokio::test]
async fn an_admin_close_answers_the_code_the_server_ended_it_with() {
    use interweave_local_client_api::AdminPort as _;
    let script = Script::new();
    let (admin, mut server) = admin_opened(&script).await;
    let (closed, ()) = tokio::join!(admin.close(), async {
        assert!(server.read().await.is_none(), "the client sent its Finish");
        server
            .write(&json!({"type": "close", "code": "ShuttingDown"}))
            .await;
        drop(server);
    });
    assert_eq!(closed, Err(TransportError::ShuttingDown));
}

/// A server that never ends the stream is given up on after `CLOSE_WAIT`,
/// `Timeout`, and not before.
#[tokio::test(start_paused = true)]
async fn an_admin_close_that_is_not_answered_times_out() {
    use interweave_local_client_api::AdminPort as _;
    let script = Script::new();
    let (admin, mut server) = admin_opened(&script).await;
    let started = tokio::time::Instant::now();
    let (closed, _held_open) = tokio::join!(admin.close(), async {
        assert!(server.read().await.is_none(), "the client sent its Finish");
        // Returned, not dropped: the stream stays open past the wait.
        server
    });
    assert!(started.elapsed() >= CLOSE_WAIT, "{:?}", started.elapsed());
    assert_eq!(closed, Err(TransportError::Timeout));
}
