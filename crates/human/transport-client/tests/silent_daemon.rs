// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A daemon that stops answering -- stopped with its socket still open,
//! so a connection opens and a call is taken, and nothing comes back --
//! holds no tick of the facade, and each wait the facade makes on it
//! ends at its own bound: a status read at `STATUS_WAIT_MS`, a data
//! session's open at `OPEN_WAIT_MS`. Each tick here runs under a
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
    AdminBinding, AdminCapability, AdminPort, AdminStatus, DataSessionBinding, EndpointAdminView,
    Generation, LocalAdminPort, SessionRequest, TrustAdminView, TrustChange,
};
use interweave_local_client_fake::{FakeAdmin, FakeConfig, FakeEndpoint, FakeNetwork, FakeNode};
use interweave_profile_identity::ProfileIdentity;
use interweave_test_support::endpoint_keys::endpoint_id;
use interweave_transport_api::{EndpointId, TransportError, TransportIdentity};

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
    type Session = <FakeNode as DataSessionBinding>::Session;

    fn open(
        &self,
        request: SessionRequest,
    ) -> impl Future<Output = Result<Self::Session, TransportError>> + Send {
        self.silence.opens.fetch_add(1, Ordering::SeqCst);
        let silent = self.silence.open.load(Ordering::SeqCst);
        let node = self.node.clone();
        let guard = Dropped(Arc::clone(&self.silence), false);
        async move {
            // Moved whole: a field assigned in the block would be
            // captured alone, and the guard dropped at once.
            let mut guard = guard;
            if silent {
                std::future::pending::<()>().await;
            }
            let session = node.open(request).await;
            guard.1 = true;
            session
        }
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
