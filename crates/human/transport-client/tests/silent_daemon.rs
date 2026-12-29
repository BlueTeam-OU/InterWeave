// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A daemon that stops answering -- stopped with its socket still open,
//! so a connection opens and a call is taken, and nothing comes back --
//! holds no tick of the facade, and each wait the facade makes on it
//! ends at its own bound: a status read at `STATUS_WAIT_MS`, a data
//! session's open at `OPEN_WAIT_MS`, and the final close's wait for an
//! open on its way at what is left of that bound since the open was
//! asked. Each tick here runs under a
//! test-side time-out, so a mutant that awaits the daemon inside the
//! tick fails on it rather than hanging the suite.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use interweave_human_store::{HumanStore, StoreOptions};
use interweave_human_transport_client::{
    ClientConfig, ClientEvent, Connectivity, OPEN_WAIT_MS, STATUS_WAIT_MS, SessionState,
    TransportClient,
};
use interweave_local_client_api::{
    AdminBinding, AdminCapability, AdminPort, AdminStatus, CloseError, DataSessionBinding,
    DataSessionPort, EndpointAdminView, Generation, LocalAdminPort, LocalDataSession, SessionEvent,
    SessionLosses, SessionRequest, TrustAdminView, TrustChange,
};
use interweave_local_client_fake::{FakeAdmin, FakeConfig, FakeEndpoint, FakeNetwork, FakeNode};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{
    BroadcastMessageV1, ChannelId, DirectDestination, EndpointDirectoryV1, EndpointId, MessageId,
    Payload, TransportError, TransportIdentity,
};

fn human() -> EndpointId {
    endpoint_id("human")
}

/// What the stopped daemon does not answer, and what the facade did.
#[derive(Default)]
struct Silence {
    /// `admin.status` is taken and never answered.
    status: AtomicBool,
    /// A data session's open is taken and never answered.
    open: AtomicBool,
    /// Admin ports opened holding `admin.status`.
    status_ports: AtomicUsize,
    /// Admin ports dropped that held `admin.status`.
    status_ports_closed: AtomicUsize,
    /// Data opens asked.
    opens: AtomicUsize,
    /// Data opens dropped before they answered.
    opens_dropped: AtomicUsize,
    /// A data session's open answers, but not on its first poll: the
    /// lease is the daemon's before the facade has read the answer.
    open_late: AtomicBool,
    /// A data session's close -- its lease's release -- is taken and
    /// never answered.
    close: AtomicBool,
    /// Data sessions' closes asked.
    closes: AtomicUsize,
}

#[derive(Clone)]
struct Daemon {
    node: FakeNode,
    silence: Arc<Silence>,
}

/// The fake node's admin port, but for `status`, which the stopped
/// daemon takes and never answers.
struct Port {
    inner: FakeAdmin,
    silence: Arc<Silence>,
    status: bool,
}

impl Drop for Port {
    fn drop(&mut self) {
        if self.status {
            self.silence
                .status_ports_closed
                .fetch_add(1, Ordering::SeqCst);
        }
    }
}

impl AdminBinding for Daemon {
    type Admin = Port;

    fn admin(
        &self,
        capabilities: BTreeSet<AdminCapability>,
    ) -> impl Future<Output = Result<Port, TransportError>> + Send {
        let status = capabilities.contains(&AdminCapability::Status);
        if status {
            self.silence.status_ports.fetch_add(1, Ordering::SeqCst);
        }
        let node = self.node.clone();
        let silence = Arc::clone(&self.silence);
        async move {
            let inner = AdminBinding::admin(&node, capabilities).await?;
            Ok(Port {
                inner,
                silence,
                status,
            })
        }
    }
}

impl AdminPort for Port {
    fn port(&self) -> &LocalAdminPort {
        self.inner.port()
    }
    fn status(&self) -> impl Future<Output = Result<AdminStatus, TransportError>> + Send {
        let silent = self.silence.status.load(Ordering::SeqCst);
        let answer = self.inner.status();
        async move {
            if silent {
                std::future::pending::<()>().await;
            }
            answer.await
        }
    }
    fn leases(
        &self,
    ) -> impl Future<Output = Result<Vec<EndpointAdminView>, TransportError>> + Send {
        self.inner.leases()
    }
    fn revoke_endpoint(
        &self,
        endpoint: EndpointId,
    ) -> impl Future<Output = Result<(), TransportError>> + Send {
        self.inner.revoke_endpoint(endpoint)
    }
    fn set_endpoint_enabled(
        &self,
        endpoint: EndpointId,
        enabled: bool,
    ) -> impl Future<Output = Result<Option<Generation>, TransportError>> + Send {
        self.inner.set_endpoint_enabled(endpoint, enabled)
    }
    fn set_default_endpoint(
        &self,
        endpoint: Option<EndpointId>,
    ) -> impl Future<Output = Result<(), TransportError>> + Send {
        self.inner.set_default_endpoint(endpoint)
    }
    fn set_endpoint_advertise(
        &self,
        endpoint: EndpointId,
        advertise: bool,
    ) -> impl Future<Output = Result<(), TransportError>> + Send {
        self.inner.set_endpoint_advertise(endpoint, advertise)
    }
    fn trust(&self) -> impl Future<Output = Result<TrustAdminView, TransportError>> + Send {
        self.inner.trust()
    }
    fn set_trust(
        &self,
        peer: TransportIdentity,
        allowed: bool,
    ) -> impl Future<Output = Result<TrustChange, TransportError>> + Send {
        self.inner.set_trust(peer, allowed)
    }
    fn shutdown(&self, grace: Duration) -> impl Future<Output = Result<(), TransportError>> + Send {
        self.inner.shutdown(grace)
    }
}

/// Counts an open dropped before it answered.
struct Dropped(Arc<Silence>, bool);

impl Drop for Dropped {
    fn drop(&mut self) {
        if !self.1 {
            self.0.opens_dropped.fetch_add(1, Ordering::SeqCst);
        }
    }
}

impl DataSessionBinding for Daemon {
    type Session = Session;

    fn open(
        &self,
        request: SessionRequest,
    ) -> impl Future<Output = Result<Session, TransportError>> + Send {
        self.silence.opens.fetch_add(1, Ordering::SeqCst);
        let silent = self.silence.open.load(Ordering::SeqCst);
        let late = self.silence.open_late.load(Ordering::SeqCst);
        let node = self.node.clone();
        let silence = Arc::clone(&self.silence);
        let guard = Dropped(Arc::clone(&self.silence), false);
        async move {
            // Moved whole: a field assigned in the block would be
            // captured alone, and the guard dropped at once.
            let mut guard = guard;
            if silent {
                std::future::pending::<()>().await;
            }
            // Leased here, answered at the next poll.
            let session = node.open(request).await;
            if late {
                Later(false).await;
            }
            guard.1 = true;
            Ok(Session {
                inner: session?,
                silence,
            })
        }
    }
}

/// Pending once, then ready: an answer that has arrived and is not yet
/// read.
struct Later(bool);

impl Future for Later {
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

/// The fake node's session, but for `close`, which the stopped daemon
/// takes and never answers.
struct Session {
    inner: <FakeNode as DataSessionBinding>::Session,
    silence: Arc<Silence>,
}

impl DataSessionPort for Session {
    fn session(&self) -> &LocalDataSession {
        self.inner.session()
    }
    async fn join(&self, channel: ChannelId) -> Result<(), TransportError> {
        self.inner.join(channel).await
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
    ) -> Result<EndpointDirectoryV1, TransportError> {
        self.inner.query_endpoints(peer).await
    }
    async fn losses(&self) -> Result<SessionLosses, TransportError> {
        self.inner.losses().await
    }
    async fn close(self) -> Result<Vec<SessionEvent>, CloseError> {
        self.silence.closes.fetch_add(1, Ordering::SeqCst);
        if self.silence.close.load(Ordering::SeqCst) {
            std::future::pending::<()>().await;
        }
        self.inner.close().await
    }
}

type Client = TransportClient<Daemon, Daemon>;

fn daemon() -> Daemon {
    let config = || FakeConfig {
        peer: ProfileIdentity::generate()
            .transport_identity()
            .expect("peer id"),
        endpoints: vec![FakeEndpoint::open(human(), false)],
        default_endpoint: Some(human()),
        queue_bound: 16,
    };
    Daemon {
        node: FakeNetwork::pair(config(), config()).0,
        silence: Arc::new(Silence::default()),
    }
}

fn client(daemon: &Daemon) -> Client {
    TransportClient::new(
        daemon.clone(),
        daemon.clone(),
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
    .expect("an empty store")
}

/// One tick, which must return: a tick that awaits the stopped daemon
/// never does, and the time-out says so.
async fn tick(client: &mut Client, now: u64) {
    tokio::time::timeout(Duration::from_secs(5), client.tick(now))
        .await
        .expect("a tick never waits for the daemon's answer");
}

fn connectivity(client: &mut Client) -> Vec<Connectivity> {
    let mut seen = Vec::new();
    while let Some(event) = client.next_event() {
        if let ClientEvent::Connectivity(c) = event {
            seen.push(c);
        }
    }
    seen
}

/// A status read the daemon takes and never answers holds no tick. At
/// its bound connectivity is Unknown, as for a read that failed, and the
/// connection it was asked on is dropped, so the next read opens a fresh
/// one. Mutations: the read awaited inside the tick, as it was before
/// the bound (the tick times out); the bound removed (no Unknown).
#[tokio::test]
async fn a_status_read_never_answered_holds_no_tick_and_reads_unknown_at_its_bound() {
    let daemon = daemon();
    let mut client = client(&daemon);
    tick(&mut client, 0).await;
    let read = connectivity(&mut client);
    assert!(
        read.last().is_some_and(|c| *c != Connectivity::Unknown),
        "the first read answered: {read:?}"
    );
    assert_eq!(daemon.silence.status_ports.load(Ordering::SeqCst), 1);
    // The daemon stops; the next read is due in five seconds.
    daemon.silence.status.store(true, Ordering::SeqCst);
    let asked = 5_000;
    let mut now = asked;
    while now < asked + STATUS_WAIT_MS {
        tick(&mut client, now).await;
        assert_eq!(connectivity(&mut client), [], "still waited for at {now}");
        now += 1_000;
    }
    assert_eq!(
        daemon.silence.status_ports_closed.load(Ordering::SeqCst),
        0,
        "the connection is held while the read is waited for"
    );
    tick(&mut client, asked + STATUS_WAIT_MS).await;
    assert_eq!(connectivity(&mut client), [Connectivity::Unknown]);
    assert_eq!(client.connectivity(), Connectivity::Unknown);
    assert_eq!(
        daemon.silence.status_ports_closed.load(Ordering::SeqCst),
        1,
        "the connection the read was asked on is dropped"
    );
    // The daemon answers again: the next read, on its timer, opens a
    // fresh connection and reads.
    daemon.silence.status.store(false, Ordering::SeqCst);
    let mut now = asked + STATUS_WAIT_MS;
    while client.connectivity() == Connectivity::Unknown {
        now += 1_000;
        assert!(now < asked + STATUS_WAIT_MS + 120_000, "read again");
        tick(&mut client, now).await;
    }
    assert_eq!(daemon.silence.status_ports.load(Ordering::SeqCst), 2);
}

/// A data session's open the daemon takes and never answers holds no
/// tick and leaves the session `Reconnecting`; at its bound the open is
/// dropped and the session re-opens on its timer, as for an open that
/// failed `Timeout`. Mutations: the open awaited inside the tick, as it
/// was before the bound (the tick times out); the bound removed (still
/// `Reconnecting` at attempt 0).
#[tokio::test]
async fn an_open_never_answered_holds_no_tick_and_reopens_at_its_bound() {
    let daemon = daemon();
    daemon.silence.open.store(true, Ordering::SeqCst);
    let mut client = client(&daemon).without_status();
    let mut now = 0;
    while now < OPEN_WAIT_MS {
        tick(&mut client, now).await;
        assert!(
            matches!(
                client.session_state(),
                SessionState::Reconnecting { attempt: 0, .. }
            ),
            "{now}: {:?}",
            client.session_state()
        );
        now += 1_000;
    }
    assert_eq!(daemon.silence.opens.load(Ordering::SeqCst), 1, "one open");
    assert_eq!(daemon.silence.opens_dropped.load(Ordering::SeqCst), 0);
    tick(&mut client, OPEN_WAIT_MS).await;
    let SessionState::Reconnecting { attempt, next_at } = client.session_state().clone() else {
        panic!("re-opening: {:?}", client.session_state());
    };
    assert_eq!(attempt, 1, "on the re-open timer");
    assert_eq!(
        daemon.silence.opens_dropped.load(Ordering::SeqCst),
        1,
        "the unanswered open is dropped"
    );
    // The daemon answers again: the timer's open leases.
    daemon.silence.open.store(false, Ordering::SeqCst);
    tick(&mut client, next_at).await;
    assert!(
        matches!(client.session_state(), SessionState::Ready { .. }),
        "{:?}",
        client.session_state()
    );
    assert_eq!(daemon.silence.opens.load(Ordering::SeqCst), 2);
}

/// An open the daemon has answered -- the lease is its own, and seen by
/// anyone who asks -- but that no tick has read yet is waited for by the
/// close, and the session it yields is closed: its release asked of the
/// daemon and waited for, never dropped unasked. Here the release is
/// never answered, so the close is still waiting at the test's time-out.
/// Mutation: the close drops the open in flight, as before this rule
/// (the close ends at once, no release asked).
#[tokio::test]
async fn an_open_answered_unread_at_the_close_is_read_and_its_session_closed() {
    let daemon = daemon();
    daemon.silence.open_late.store(true, Ordering::SeqCst);
    daemon.silence.close.store(true, Ordering::SeqCst);
    let mut client = client(&daemon).without_status();
    tick(&mut client, 0).await;
    assert!(
        matches!(
            client.session_state(),
            SessionState::Reconnecting { attempt: 0, .. }
        ),
        "control: the open is still in flight: {:?}",
        client.session_state()
    );
    assert_eq!(daemon.silence.opens.load(Ordering::SeqCst), 1);
    let closed = tokio::time::timeout(Duration::from_secs(1), client.close()).await;
    assert!(
        closed.is_err(),
        "the close waits for the daemon's answer to the release"
    );
    assert_eq!(
        daemon.silence.closes.load(Ordering::SeqCst),
        1,
        "the session the open made is closed"
    );
    assert_eq!(daemon.silence.opens_dropped.load(Ordering::SeqCst), 0);
}

/// An open the daemon never answers is waited for by the close no
/// longer than its bound, and then dropped. Mutation: no bound (the
/// close never ends).
#[tokio::test]
async fn an_open_never_answered_at_the_close_is_dropped_at_its_bound() {
    let daemon = daemon();
    daemon.silence.open.store(true, Ordering::SeqCst);
    let wait = Duration::from_millis(200);
    let mut client = client(&daemon).without_status().waiting_at_close(wait);
    // Taken before the tick: the client stamps the open inside it, and
    // the close's bound counts from that stamp, so a reference taken
    // after it could read the bound as up to that gap short.
    let started = std::time::Instant::now();
    tick(&mut client, 0).await;
    tokio::time::timeout(Duration::from_secs(5), client.close())
        .await
        .expect("the close ends at its bound");
    assert!(started.elapsed() >= wait, "waited for the open first");
    assert_eq!(daemon.silence.opens_dropped.load(Ordering::SeqCst), 1);
    assert_eq!(daemon.silence.closes.load(Ordering::SeqCst), 0);
    assert_eq!(client.session_state(), &SessionState::Closed);
}

/// The close's wait for an open on its way counts from when that open
/// was asked, not from the close: an open asked most of its bound ago is
/// waited for only what is left of it, so several identities closed in
/// turn never wait a fresh bound each. Mutation: the close waits its
/// whole bound from the close.
#[tokio::test]
async fn an_open_asked_long_ago_is_waited_for_only_what_is_left_of_its_bound() {
    let daemon = daemon();
    daemon.silence.open.store(true, Ordering::SeqCst);
    let wait = Duration::from_millis(1_500);
    let mut client = client(&daemon).without_status().waiting_at_close(wait);
    // Before the tick, which stamps the open the close's bound counts
    // from: a reference taken after it read the bound 0.43 ms short once
    // under CI load.
    let asked = std::time::Instant::now();
    tick(&mut client, 0).await;
    tokio::time::sleep(Duration::from_millis(1_000)).await;
    let started = std::time::Instant::now();
    tokio::time::timeout(Duration::from_secs(5), client.close())
        .await
        .expect("the close ends at its bound");
    let closing = started.elapsed();
    assert!(
        asked.elapsed() >= wait,
        "waited for the open until its bound: {:?}",
        asked.elapsed()
    );
    assert!(
        closing < Duration::from_millis(1_200),
        "only what was left of the bound, not a fresh one: {closing:?}"
    );
    assert_eq!(daemon.silence.opens_dropped.load(Ordering::SeqCst), 1);
    assert_eq!(client.session_state(), &SessionState::Closed);
}

async fn set_enabled(daemon: &Daemon, enabled: bool) {
    daemon
        .node
        .admin(BTreeSet::from([AdminCapability::Endpoints]))
        .await
        .expect("admin")
        .set_endpoint_enabled(human(), enabled)
        .await
        .expect("set");
}

/// A re-open asked while an open is on its way -- an identity turned on
/// while the re-open sent when it was turned off has not answered -- is
/// not lost: the open's refusal, asked before the identity was on,
/// re-opens once instead of standing, and the next open leases. The
/// control: the same late refusal with no re-open asked stands.
/// Mutation: `reopen` doing nothing outside `Refused`, as before (the
/// session stays `Refused` until a person's Try again).
#[tokio::test]
async fn a_reopen_asked_during_an_open_outlives_its_refusal() {
    let daemon = daemon();
    daemon.silence.open_late.store(true, Ordering::SeqCst);
    set_enabled(&daemon, false).await;
    let mut client = client(&daemon).without_status();

    // Control: the open answers a poll late, and its refusal stands.
    tick(&mut client, 0).await;
    assert!(
        matches!(
            client.session_state(),
            SessionState::Reconnecting { attempt: 0, .. }
        ),
        "control: the open is in flight: {:?}",
        client.session_state()
    );
    tick(&mut client, 1).await;
    assert!(
        matches!(client.session_state(), SessionState::Refused { .. }),
        "control: a late refusal with nothing asked stands: {:?}",
        client.session_state()
    );

    // Try again while still off: the re-open is on its way when the
    // identity is turned on and the re-open is asked again.
    client.reopen(2);
    tick(&mut client, 2).await;
    assert_eq!(daemon.silence.opens.load(Ordering::SeqCst), 2);
    assert!(
        matches!(
            client.session_state(),
            SessionState::Reconnecting { attempt: 0, .. }
        ),
        "the second open is in flight: {:?}",
        client.session_state()
    );
    set_enabled(&daemon, true).await;
    client.reopen(3);
    let mut now = 3;
    while !matches!(client.session_state(), SessionState::Ready { .. }) {
        tick(&mut client, now).await;
        assert!(
            !matches!(client.session_state(), SessionState::Refused { .. }),
            "{now}: the refusal asked before the turn on stands"
        );
        now += 1;
        assert!(now < 20, "leased: {:?}", client.session_state());
    }
    assert_eq!(
        daemon.silence.opens.load(Ordering::SeqCst),
        3,
        "one more open"
    );
}

/// The re-open owed to an open in flight is owed once: with the identity
/// still off, the open it brings back is refused and that refusal
/// stands. Mutation: the owed re-open not cleared by the state its
/// attempt ends in (the session re-opens on every refusal, never
/// `Refused`).
#[tokio::test]
async fn a_reopen_owed_to_an_open_re_opens_once() {
    let daemon = daemon();
    daemon.silence.open_late.store(true, Ordering::SeqCst);
    set_enabled(&daemon, false).await;
    let mut client = client(&daemon).without_status();
    tick(&mut client, 0).await;
    client.reopen(0);
    let mut now = 1;
    while !matches!(client.session_state(), SessionState::Refused { .. }) {
        tick(&mut client, now).await;
        now += 1;
        assert!(now < 20, "refused: {:?}", client.session_state());
    }
    assert_eq!(
        daemon.silence.opens.load(Ordering::SeqCst),
        2,
        "the first open and the one owed"
    );
    for later in now..now + 5 {
        tick(&mut client, later).await;
    }
    assert!(
        matches!(client.session_state(), SessionState::Refused { .. }),
        "the second refusal stands: {:?}",
        client.session_state()
    );
    assert_eq!(daemon.silence.opens.load(Ordering::SeqCst), 2, "no third");
}
