// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! The client's link to its daemon: it outlives a daemon restart, taking
//! the lease again and receiving again; and its two connections keep the
//! split IPC authority (ADR-0040) -- no `admin.*` method on the data
//! socket, and on the admin socket only reads: `admin.status`, the
//! facade's status connection, and the one read of the trust list and the
//! address list a ready session makes for the no-reach notice (ADR-0062
//! decision 8), and the endpoint list the roster reads at its moments
//! (ADR-0061 decision 7) -- with the advertise assertion before each
//! lease (decision 5) the one change, each on a connection of its own;
//! never a lease or a send.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{UnixListener, UnixStream};

use crate::common::{PATIENCE, human};
use crate::harness::{self as app, human_lease, until_lease};
use crate::world::{self, Peer, envelope, ids, two_daemons, until_rows};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_client_takes_its_lease_again_after_its_daemon_restarts_and_receives() {
    let mut world = two_daemons().await;
    let mut client = app::start(&world.a);
    until_lease(&world.a.binding(), true, &client).await;

    assert!(
        world.a_daemon.terminate().await.success(),
        "{}",
        world.a_daemon.log()
    );
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(
        client.running(),
        "the client outlives its daemon: {}",
        client.report()
    );

    world.a_daemon = world.a.start(&[]);
    world.a_daemon.serving(&world.a).await;
    until_lease(&world.a.binding(), true, &client).await;

    let mut peer = Peer::new(&world.b);
    peer.until("B ready", || world.logs(), Peer::is_ready).await;
    let message = envelope(51, "after the daemon came back");
    peer.deliver(&world.a_peer, Some(human()), &message, || world.logs())
        .await;
    until_rows(&world.a, "unread_inbound", 1, || client.log()).await;
    assert_eq!(
        ids(&world.a, "unread_inbound"),
        [message.app_message_id.clone()].into()
    );
    assert!(client.terminate().success(), "{}", client.log());
}

/// One accepted connection: the connecting process, and every byte it
/// sent.
#[derive(Debug, Default)]
struct Seen {
    pid: Option<i32>,
    sent: Vec<u8>,
}

/// A recording proxy standing at a daemon socket's path: the daemon's
/// socket moves aside, and every connection made to the path is passed
/// through to it, recording who connected and what they sent.
pub(crate) struct Tap {
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl Tap {
    pub(crate) fn install(socket: &Path) -> Self {
        let real = PathBuf::from(format!("{}.real", socket.display()));
        std::fs::rename(socket, &real).expect("the daemon's socket moves aside");
        let listener = UnixListener::bind(socket).expect("the tap listens at the path");
        let seen = Arc::new(Mutex::new(Vec::<Seen>::new()));
        let record = Arc::clone(&seen);
        tokio::spawn(async move {
            while let Ok((mut from, _)) = listener.accept().await {
                let pid = from.peer_cred().ok().and_then(|c| c.pid());
                let index = {
                    let mut seen = record.lock().expect("the record");
                    seen.push(Seen {
                        pid,
                        sent: Vec::new(),
                    });
                    seen.len() - 1
                };
                let record = Arc::clone(&record);
                let real = real.clone();
                tokio::spawn(async move {
                    let Ok(mut to) = UnixStream::connect(&real).await else {
                        return;
                    };
                    let (mut from_read, mut from_write) = from.split();
                    let (mut to_read, mut to_write) = to.split();
                    let upstream = async {
                        let mut buffer = [0_u8; 8192];
                        loop {
                            let n = match from_read.read(&mut buffer).await {
                                Ok(0) | Err(_) => break,
                                Ok(n) => n,
                            };
                            record.lock().expect("the record")[index]
                                .sent
                                .extend_from_slice(&buffer[..n]);
                            if to_write.write_all(&buffer[..n]).await.is_err() {
                                break;
                            }
                        }
                        let _ = to_write.shutdown().await;
                    };
                    let downstream = async {
                        let _ = tokio::io::copy(&mut to_read, &mut from_write).await;
                        let _ = from_write.shutdown().await;
                    };
                    tokio::join!(upstream, downstream);
                });
            }
        });
        Self { seen }
    }

    /// What `pid`'s connections sent, each connection's bytes apart.
    pub(crate) fn from(&self, pid: i32) -> Vec<Vec<u8>> {
        self.seen
            .lock()
            .expect("the record")
            .iter()
            .filter(|s| s.pid == Some(pid))
            .map(|s| s.sent.clone())
            .collect()
    }

    /// Wait until what `pid`'s connections asked, each read apart,
    /// satisfies `done`, failing with `what`, what was seen and `log()`
    /// when `PATIENCE` runs out. A case that asserts what a client asked
    /// on its own schedule waits here before it stops the client: what
    /// the case otherwise waits on says nothing about when those reads go
    /// out, and under load they came after the stop (merge-queue run
    /// 47009573433). A stop between a connection's `hello` and its
    /// request leaves a connection that asked a capability and nothing
    /// else, so `done` names every connection it waits for, not only
    /// the union of what was asked.
    pub(crate) async fn until_asked(
        &self,
        pid: i32,
        what: &str,
        done: impl Fn(&[Asked]) -> bool,
        log: impl Fn() -> String,
    ) {
        let deadline = tokio::time::Instant::now() + PATIENCE;
        loop {
            let seen: Vec<Asked> = self
                .from(pid)
                .iter()
                .map(|c| asked(std::slice::from_ref(c)))
                .collect();
            if done(&seen) {
                return;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "the client never asked {what}: {seen:?}\n{}",
                log()
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
}

/// What one connection asked for: the capabilities its `hello`
/// requested, and every request method it sent. The IPC frame is a
/// four-byte big-endian length and that many bytes of JSON.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Asked {
    pub(crate) capabilities: BTreeSet<String>,
    pub(crate) endpoint: Option<String>,
    pub(crate) methods: BTreeSet<String>,
}

pub(crate) fn asked(connections: &[Vec<u8>]) -> Asked {
    let mut asked = Asked::default();
    for mut rest in connections.iter().map(Vec::as_slice) {
        while rest.len() >= 4 {
            let len = usize::try_from(u32::from_be_bytes(rest[..4].try_into().expect("four")))
                .expect("a length");
            let Some(frame) = rest.get(4..4 + len) else {
                break;
            };
            rest = &rest[4 + len..];
            let frame: serde_json::Value = serde_json::from_slice(frame).expect("a JSON frame");
            match frame["type"].as_str() {
                Some("hello") => {
                    asked.capabilities.extend(
                        frame["requested_capabilities"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|c| c.as_str().map(str::to_owned)),
                    );
                    if let Some(id) = frame["endpoint"]["id"].as_str() {
                        asked.endpoint = Some(id.to_owned());
                    }
                }
                Some("request") => {
                    if let Some(method) = frame["method"].as_str() {
                        asked.methods.insert(method.to_owned());
                    }
                }
                _ => {}
            }
        }
    }
    asked
}

/// Every `admin.trust.*` request one connection sent, in order: the
/// method, and whether its params named an `endpoint`.
pub(crate) fn trust_requests(connection: &[u8]) -> Vec<(String, bool)> {
    let mut requests = Vec::new();
    let mut rest = connection;
    while rest.len() >= 4 {
        let len = usize::try_from(u32::from_be_bytes(rest[..4].try_into().expect("four")))
            .expect("a length");
        let Some(frame) = rest.get(4..4 + len) else {
            break;
        };
        rest = &rest[4 + len..];
        let frame: serde_json::Value = serde_json::from_slice(frame).expect("a JSON frame");
        if frame["type"] == "request"
            && let Some(method) = frame["method"].as_str()
            && method.starts_with("admin.trust.")
        {
            requests.push((method.to_owned(), frame["params"]["endpoint"].is_string()));
        }
    }
    requests
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_client_keeps_data_and_admin_apart_on_their_own_sockets() {
    let world = two_daemons().await;
    // A send, so the data connection carries a request as well as its
    // hello.
    let outbound = envelope(62, "out through the tap");
    world::seed_pending(&world.a, &world.b_peer, &human(), &outbound);
    let data = Tap::install(&world.a.data_socket());
    let admin = Tap::install(&world.a.admin_socket());

    let mut client = app::start(&world.a);
    let pid = i32::try_from(client.child.id()).expect("a pid");
    until_lease(&world.a.binding(), true, &client).await;
    // A receipt, so the session has done more than open.
    let mut peer = Peer::new(&world.b);
    peer.until("B ready", || world.logs(), Peer::is_ready).await;
    let message = envelope(61, "through the tap");
    peer.deliver(&world.a_peer, Some(human()), &message, || world.logs())
        .await;
    until_rows(&world.a, "unread_inbound", 1, || client.log()).await;
    peer.until(
        "the client's send reaching B",
        || format!("{}\n{}", client.log(), world.logs()),
        |p| p.got(&outbound.app_message_id),
    )
    .await;
    // What a client no person touched asks: its status, and the two lists
    // the no-reach notice keys on, read once a session is ready.
    let reads =
        |names: &[&str]| -> BTreeSet<String> { names.iter().map(|n| (*n).to_owned()).collect() };
    // And the advertise assertion made before every lease (ADR-0061
    // decision 5): a short connection of its own, holding
    // `admin.endpoints` alone and asking `set_advertise` alone.
    let capabilities = reads(&["admin.status", "admin.trust", "admin.peers"]);
    let methods = reads(&[
        "admin.status",
        "admin.trust.seed",
        "admin.trust.list",
        "admin.peers.list_addresses",
    ]);
    let assertion = Asked {
        capabilities: reads(&["admin.endpoints"]),
        endpoint: None,
        methods: reads(&["admin.endpoints.set_advertise"]),
    };
    // And the endpoint list the roster reads at its moments -- the first
    // turn, a session becoming ready -- to learn the default and let an
    // identity that cannot come back leave (`Roster::cleaning`): a short
    // connection of its own, holding `admin.endpoints` alone and asking
    // `list` alone.
    let list_read = Asked {
        capabilities: reads(&["admin.endpoints"]),
        endpoint: None,
        methods: reads(&["admin.endpoints.list"]),
    };
    // Those reads go out on the client's own schedule -- the first list
    // read at the first turn, the rest once the session is ready --
    // and nothing waited on above orders them before the stop.
    let expected_capabilities: BTreeSet<String> = capabilities
        .union(&assertion.capabilities)
        .cloned()
        .collect();
    let expected_methods: BTreeSet<String> = methods
        .union(&assertion.methods)
        .chain(&list_read.methods)
        .cloned()
        .collect();
    // The roster reads the endpoint list at both its moments here, the
    // first turn and the session becoming ready, so two whole list reads
    // are waited for: the first alone puts `list` in the union while the
    // second can still be a bare `hello`.
    admin
        .until_asked(
            pid,
            &format!(
                "{expected_capabilities:?} and {expected_methods:?} between its connections, \
                 and two connections each {list_read:?}"
            ),
            |seen| {
                let all = seen.iter().fold(Asked::default(), |mut all, c| {
                    all.capabilities.extend(c.capabilities.iter().cloned());
                    all.methods.extend(c.methods.iter().cloned());
                    all
                });
                all.capabilities.is_superset(&expected_capabilities)
                    && all.methods.is_superset(&expected_methods)
                    && seen.iter().filter(|c| **c == list_read).count() >= 2
            },
            || client.log(),
        )
        .await;
    assert!(client.terminate().success(), "{}", client.log());

    let on_data = asked(&data.from(pid));
    let on_admin = asked(&admin.from(pid));
    let me = i32::try_from(std::process::id()).expect("a pid");
    assert!(
        on_data.endpoint.as_deref() == Some(human().as_str()) && !on_data.methods.is_empty(),
        "control: the tap read the client's lease and its send: {on_data:?}"
    );
    assert!(
        asked(&admin.from(me))
            .methods
            .iter()
            .any(|m| m.starts_with("admin.")),
        "control: the admin tap read this test's own lease queries"
    );
    let admin_named = |names: &BTreeSet<String>| names.iter().any(|n| n.starts_with("admin."));
    assert!(
        !admin_named(&on_data.capabilities) && !admin_named(&on_data.methods),
        "no admin authority asked for or used on the data socket: {on_data:?}"
    );
    let connections: Vec<Asked> = admin
        .from(pid)
        .iter()
        .map(|c| asked(std::slice::from_ref(c)))
        .collect();
    assert!(
        connections.contains(&assertion),
        "control: the client was seen asserting on a connection of its own: {connections:?}"
    );
    assert!(
        connections.contains(&list_read),
        "control: the client was seen reading the endpoint list on a connection of its own: \
         {connections:?}"
    );
    assert!(
        on_admin.capabilities == expected_capabilities && on_admin.methods == expected_methods,
        "control: the client was seen reading its status and the two lists: {on_admin:?}"
    );
    assert!(
        on_admin.endpoint.is_none()
            && connections.iter().all(|c| *c == assertion
                || *c == list_read
                || (c.endpoint.is_none()
                    && c.capabilities.is_subset(&capabilities)
                    && c.methods.is_subset(&methods))),
        "on the admin socket only those reads, the assertion and the list read each on its own \
         connection, \
         never another change, a lease or a send: {connections:?}"
    );
    // Every trust read and write names the identity's endpoint, none the
    // operator's list, and each trust connection asks the first
    // identity's seed before anything else (ADR-0067 decision 6).
    let trust: Vec<Vec<(String, bool)>> = admin
        .from(pid)
        .iter()
        .map(|c| trust_requests(c))
        .filter(|requests| !requests.is_empty())
        .collect();
    assert!(
        !trust.is_empty(),
        "control: the client was seen reading trust: {connections:?}"
    );
    for requests in &trust {
        assert_eq!(
            requests.first().map(|(m, _)| m.as_str()),
            Some("admin.trust.seed"),
            "the seed first on each trust connection: {trust:?}"
        );
        assert!(
            requests.iter().all(|(_, named)| *named),
            "every trust request names an endpoint: {trust:?}"
        );
    }
    assert!(
        human_lease(&world.a.binding()).await.is_none(),
        "and its lease is gone"
    );
}
