// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A binding for this crate's unit tests: it records every port call and
//! answers from a script, so each server rule is tested against the port
//! surface alone. The real binding is exercised over sockets by
//! `tests/ipc-v2`.

// Most answers need no await; the traits are async because the real
// binding's are.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::unused_async_trait_impl
)]

use std::collections::{BTreeSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use interweave_local_client_api::{
    AdminBinding, AdminCapability, AdminPort, AdminStatus, DataSessionBinding, DataSessionPort,
    EndpointAdminView, EndpointLease, Generation, LocalAdminPort, LocalDataSession, SessionEvent,
    SessionRequest, TrustAdminView,
};
use interweave_transport_api::{
    BroadcastMessageV1, ChannelId, ConnectivitySummary, DirectDestination, DirectInboundState,
    EndpointDirectoryV1, EndpointId, Health, MessageId, PathReadiness, Payload,
    PreferredPathPolicy, TransportError, TransportIdentity,
};

pub(crate) const PEER: &str = "12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN";

/// What the fake has been asked, and what it will answer.
#[derive(Debug, Default)]
pub(crate) struct Script {
    /// Every port call, in order, as `method arg`.
    pub(crate) calls: Vec<String>,
    /// Events the next `events(max)` hands out, oldest first.
    pub(crate) events: VecDeque<SessionEvent>,
    /// Endpoints currently leased.
    pub(crate) leased: BTreeSet<String>,
    /// Sessions closed.
    pub(crate) closed: usize,
    /// Session closes begun: one counted here and not yet in `closed` is
    /// a close still running.
    pub(crate) closing: usize,
    /// When set, `send_direct` waits for this before answering.
    pub(crate) hold_send: Option<Arc<tokio::sync::Notify>>,
    /// The status `admin.status` reports.
    pub(crate) health: Option<Health>,
    /// The session-queue drop count the port reports; `None` keeps none.
    pub(crate) events_dropped: Option<u64>,
    /// The Kademlia block the port reports; `None` is Kademlia off.
    pub(crate) kademlia: Option<interweave_kademlia_control_api::KademliaStatus>,
    /// Lease epochs minted.
    pub(crate) epochs: u32,
    /// When set, `join` panics: a binding bug the server must survive.
    pub(crate) panic_join: bool,
    /// How long `close` takes before it releases the lease: a slow
    /// binding, so a test can tell whether the server waited for it.
    pub(crate) close_delay: std::time::Duration,
    /// The allowlist `trust` answers, in any order.
    pub(crate) trusted: Vec<TransportIdentity>,
    /// Whether the port's trust rows say they persist: false is a
    /// store-less runtime, which is never served over IPC.
    pub(crate) unpersisted: bool,
    /// When set, `add_address` refuses with it rather than adding.
    pub(crate) add_refused: Option<interweave_local_client_api::AddressRefusal>,
    /// When set, `set_trust` refuses with it rather than setting.
    pub(crate) trust_refused: Option<interweave_local_client_api::TrustRefusal>,
    /// When set, a session's `close` fails with it, carrying what it
    /// would have answered: a runtime gone under the close.
    pub(crate) close_failed: Option<TransportError>,
    /// When set, `shutdown` stops the server with it before answering,
    /// as the daemon's port does through its owner.
    pub(crate) stop_on_shutdown: Option<tokio::sync::oneshot::Sender<()>>,
    /// When set, `shutdown` panics after stopping the server: a binding
    /// bug whose task has finished when the stop arrives.
    pub(crate) panic_shutdown: bool,
    /// The rows `peers()` answers with.
    pub(crate) peers: Vec<interweave_local_client_api::PeerGateView>,
    /// The rows `leases()` answers with.
    pub(crate) endpoints: Vec<EndpointAdminView>,
    /// What `endpoint_trust` answers, for either direction.
    pub(crate) endpoint_view: Option<interweave_local_client_api::EndpointTrustView>,
    /// What `seed_endpoint_trust` answers.
    pub(crate) seed: Option<interweave_local_client_api::TrustSeed>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Fake(pub(crate) Arc<Mutex<Script>>);

impl Fake {
    pub(crate) fn script(&self) -> std::sync::MutexGuard<'_, Script> {
        self.0.lock().unwrap()
    }

    fn call(&self, what: String) {
        self.script().calls.push(what);
    }
}

pub(crate) fn peer() -> TransportIdentity {
    TransportIdentity::parse(PEER).expect("peer")
}

/// The endpoints this fake knows, by the names its script and its call
/// log use. Each id is the TEST-ONLY derived id of its name
/// (`interweave_test_support::endpoint_keys`): major 3 carries no label.
const NAMES: [&str; 5] = ["human", "agent", "off", "remote", "bot"];

/// The derived id the fake knows `name` by.
pub(crate) fn ep(name: &str) -> EndpointId {
    interweave_test_support::endpoint_keys::endpoint_id(name)
}

/// The name of an id this fake knows, so the script and the call log read
/// as names; an id of no known name is written as itself.
pub(crate) fn name(id: &EndpointId) -> String {
    NAMES
        .into_iter()
        .find(|n| ep(n) == *id)
        .map_or_else(|| id.as_str().to_owned(), str::to_owned)
}

pub(crate) fn connectivity() -> ConnectivitySummary {
    ConnectivitySummary {
        direct_inbound: DirectInboundState::Unknown,
        relay_inbound: PathReadiness::Unavailable,
        active_relay_reservations: 0,
        target_relay_reservations: 0,
        active_relayed_peer_paths: 0,
        hole_punch_inflight: 0,
        preferred_path_policy: PreferredPathPolicy::DirectFirst,
        updated_at: 0,
    }
}

impl DataSessionBinding for Fake {
    type Session = FakeSession;

    async fn open(&self, request: SessionRequest) -> Result<FakeSession, TransportError> {
        let lease = match request.endpoint() {
            None => None,
            Some(endpoint) => {
                let mut script = self.script();
                match name(endpoint).as_str() {
                    "human" | "agent" => {}
                    "off" => return Err(TransportError::EndpointDisabled),
                    _ => return Err(TransportError::EndpointUnknown),
                }
                if !script.leased.insert(name(endpoint)) {
                    return Err(TransportError::EndpointInUse);
                }
                script.epochs += 1;
                Some(EndpointLease {
                    endpoint: endpoint.clone(),
                    epoch: Generation::parse(format!("epoch{:0>11}", script.epochs))
                        .expect("epoch"),
                })
            }
        };
        let session = LocalDataSession::new(
            Generation::parse("session_000000001").expect("id"),
            peer(),
            request.client_kind(),
            lease,
            request.capabilities().iter().copied(),
            4,
        )
        .map_err(|_| TransportError::InvalidArgument)?;
        self.call(format!("open {}", request.client_kind()));
        Ok(FakeSession {
            fake: self.clone(),
            session,
        })
    }
}

#[derive(Debug)]
pub(crate) struct FakeSession {
    fake: Fake,
    session: LocalDataSession,
}

impl DataSessionPort for FakeSession {
    fn session(&self) -> &LocalDataSession {
        &self.session
    }

    async fn join(&self, channel: ChannelId) -> Result<(), TransportError> {
        assert!(!self.fake.script().panic_join, "a binding bug");
        self.fake.call(format!("join {}", channel.as_str()));
        Ok(())
    }

    async fn leave(&self, channel: ChannelId) -> Result<(), TransportError> {
        self.fake.call(format!("leave {}", channel.as_str()));
        Ok(())
    }

    async fn broadcast(
        &self,
        channel: ChannelId,
        _: BroadcastMessageV1,
    ) -> Result<(), TransportError> {
        self.fake.call(format!("broadcast {}", channel.as_str()));
        Ok(())
    }

    async fn send_direct(
        &self,
        destination: DirectDestination,
        _: MessageId,
        _: Payload,
    ) -> Result<EndpointId, TransportError> {
        self.session.authorize_direct_send()?;
        self.fake.call(format!("send {destination:?}"));
        let hold = self.fake.script().hold_send.clone();
        if let Some(hold) = hold {
            hold.notified().await;
        }
        Ok(ep("remote"))
    }

    async fn losses(&self) -> Result<interweave_local_client_api::SessionLosses, TransportError> {
        self.fake.call("losses".to_owned());
        Ok(interweave_local_client_api::SessionLosses {
            queue_overflow: 3,
            ingress_refused: 5,
        })
    }

    async fn events(&self, max: usize) -> Result<Vec<SessionEvent>, TransportError> {
        let mut script = self.fake.script();
        let take = max.min(script.events.len());
        Ok(script.events.drain(..take).collect())
    }

    /// The server never waits here -- its pump drains `events` on a
    /// timer -- so the script is simply looked at until it holds one.
    async fn ready(&self) -> Result<(), TransportError> {
        while self.fake.script().events.is_empty() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        Ok(())
    }

    async fn query_endpoints(
        &self,
        peer: TransportIdentity,
    ) -> Result<EndpointDirectoryV1, TransportError> {
        self.fake.call(format!("query {}", peer.as_str()));
        Ok(EndpointDirectoryV1 {
            generated_at_ms: 0,
            ttl_ms: 1000,
            endpoints: vec![ep("agent")],
        })
    }

    /// The lease is released and what the script still holds is taken in
    /// one step, under the script's lock, as the runtime's one command
    /// does (`LOCAL-CLIENT.md`, A 2026-11-28).
    async fn close(self) -> Result<Vec<SessionEvent>, interweave_local_client_api::CloseError> {
        let delay = {
            let mut script = self.fake.script();
            script.closing += 1;
            script.close_delay
        };
        tokio::time::sleep(delay).await;
        let mut script = self.fake.script();
        script.closed += 1;
        if let Some(lease) = self.session.endpoint_lease() {
            script.leased.remove(&name(&lease.endpoint));
        }
        let taken = if self
            .session
            .holds(interweave_local_client_api::DataCapability::Events)
        {
            script.events.drain(..).collect()
        } else {
            Vec::new()
        };
        match script.close_failed {
            Some(code) => Err(interweave_local_client_api::CloseError {
                code,
                remainder: taken,
            }),
            None => Ok(taken),
        }
    }
}

impl AdminBinding for Fake {
    type Admin = FakeAdmin;

    async fn admin(
        &self,
        capabilities: BTreeSet<AdminCapability>,
    ) -> Result<FakeAdmin, TransportError> {
        Ok(FakeAdmin {
            fake: self.clone(),
            port: LocalAdminPort::new(
                Generation::parse("port_00000000001").expect("id"),
                capabilities,
            ),
        })
    }
}

#[derive(Debug)]
pub(crate) struct FakeAdmin {
    fake: Fake,
    port: LocalAdminPort,
}

impl AdminPort for FakeAdmin {
    fn port(&self) -> &LocalAdminPort {
        &self.port
    }

    async fn status(&self) -> Result<AdminStatus, TransportError> {
        // One lock: a second guard in the struct literal below deadlocks.
        let (health, leased, events_dropped, kademlia) = {
            let script = self.fake.script();
            (
                script.health.unwrap_or(Health::Healthy),
                script.leased.len(),
                script.events_dropped,
                script.kademlia.clone(),
            )
        };
        Ok(AdminStatus {
            health,
            peer: peer(),
            connectivity: connectivity(),
            active_leases: leased,
            pre_auth: None,
            ingress: None,
            events_dropped,
            events_refused: Some(9),
            relay_server: None,
            kademlia,
        })
    }

    async fn leases(&self) -> Result<Vec<EndpointAdminView>, TransportError> {
        self.fake.call("leases".to_owned());
        Ok(self.fake.script().endpoints.clone())
    }

    async fn revoke_endpoint(&self, endpoint: EndpointId) -> Result<(), TransportError> {
        self.fake.call(format!("revoke {}", name(&endpoint)));
        Ok(())
    }

    async fn set_endpoint_enabled(
        &self,
        endpoint: EndpointId,
        enabled: bool,
    ) -> Result<Option<Generation>, TransportError> {
        self.fake
            .call(format!("set_enabled {} {enabled}", name(&endpoint)));
        Ok(None)
    }

    async fn set_default_endpoint(
        &self,
        endpoint: Option<EndpointId>,
    ) -> Result<(), TransportError> {
        self.fake
            .call(format!("set_default {:?}", endpoint.as_ref().map(name)));
        Ok(())
    }

    async fn add_endpoint(
        &self,
        key: String,
        alias: String,
        allowed_client_kinds: Vec<String>,
    ) -> Result<interweave_local_client_api::EndpointAddChange, TransportError> {
        self.fake.call(format!(
            "add_endpoint {key} {alias} {}",
            allowed_client_kinds.join(",")
        ));
        Ok(interweave_local_client_api::EndpointAddChange::Refused {
            reason: interweave_local_client_api::EndpointAddRefusal::KeyMismatch,
            detail: "scripted".to_owned(),
        })
    }

    async fn remove_endpoint(
        &self,
        endpoint: EndpointId,
    ) -> Result<interweave_local_client_api::EndpointRemoveChange, TransportError> {
        self.fake
            .call(format!("remove_endpoint {}", name(&endpoint)));
        Ok(interweave_local_client_api::EndpointRemoveChange::Removed {
            revoked_epoch: None,
        })
    }

    async fn set_endpoint_advertise(
        &self,
        endpoint: EndpointId,
        advertise: bool,
    ) -> Result<(), TransportError> {
        self.fake
            .call(format!("set_advertise {} {advertise}", name(&endpoint)));
        Ok(())
    }

    async fn set_endpoint_alias(
        &self,
        endpoint: EndpointId,
        alias: String,
    ) -> Result<interweave_local_client_api::AliasChange, TransportError> {
        self.fake
            .call(format!("set_alias {} {alias}", name(&endpoint)));
        Ok(interweave_local_client_api::AliasChange::Refused {
            reason: interweave_local_client_api::AliasRefusal::AliasTaken,
            detail: String::new(),
        })
    }

    async fn shutdown(&self, grace: Duration) -> Result<(), TransportError> {
        self.fake.call(format!("shutdown {}", grace.as_millis()));
        let (stop, panic) = {
            let mut script = self.fake.script();
            (script.stop_on_shutdown.take(), script.panic_shutdown)
        };
        if let Some(stop) = stop {
            let _ = stop.send(());
        }
        assert!(!panic, "the scripted shutdown panic");
        Ok(())
    }

    async fn trust(&self) -> Result<TrustAdminView, TransportError> {
        self.fake.call("trust".to_owned());
        // One guard for the read: taking it again inside the map deadlocks.
        let script = self.fake.script();
        let persisted = !script.unpersisted;
        Ok(TrustAdminView {
            local_peer: Some(peer()),
            allowed: script
                .trusted
                .iter()
                .map(|peer| interweave_local_client_api::TrustedPeer {
                    peer: peer.clone(),
                    persisted,
                    source: interweave_local_client_api::TrustSource::Configured,
                })
                .collect(),
        })
    }

    async fn peers(
        &self,
    ) -> Result<Vec<interweave_local_client_api::PeerGateView>, TransportError> {
        self.fake.call("peers".to_owned());
        Ok(self.fake.script().peers.clone())
    }

    async fn set_trust(
        &self,
        peer: TransportIdentity,
        allowed: bool,
    ) -> Result<interweave_local_client_api::TrustChange, TransportError> {
        self.fake
            .call(format!("set_trust {} {allowed}", peer.as_str()));
        let refused = self.fake.script().trust_refused;
        Ok(refused.map_or(
            interweave_local_client_api::TrustChange::Set,
            interweave_local_client_api::TrustChange::Refused,
        ))
    }

    async fn endpoint_trust(
        &self,
        endpoint: EndpointId,
        direction: interweave_local_client_api::TrustDirection,
    ) -> Result<interweave_local_client_api::EndpointTrustView, TransportError> {
        self.fake.call(format!(
            "endpoint_trust {} {}",
            name(&endpoint),
            direction.as_str()
        ));
        self.fake
            .script()
            .endpoint_view
            .clone()
            .ok_or(TransportError::EndpointUnknown)
    }

    async fn set_endpoint_trust(
        &self,
        endpoint: EndpointId,
        peer: TransportIdentity,
        allowed: bool,
    ) -> Result<interweave_local_client_api::TrustChange, TransportError> {
        self.fake.call(format!(
            "set_endpoint_trust {} {} {allowed}",
            name(&endpoint),
            peer.as_str()
        ));
        Ok(interweave_local_client_api::TrustChange::Set)
    }

    async fn seed_endpoint_trust(
        &self,
        endpoint: EndpointId,
    ) -> Result<interweave_local_client_api::TrustSeed, TransportError> {
        self.fake
            .call(format!("seed_endpoint_trust {}", name(&endpoint)));
        self.fake
            .script()
            .seed
            .ok_or(TransportError::EndpointUnknown)
    }

    async fn add_bootstrap_address(
        &self,
        address: String,
    ) -> Result<interweave_local_client_api::AddressChange, TransportError> {
        self.fake.call(format!("add_address {address}"));
        let refused = self.fake.script().add_refused;
        Ok(match refused {
            Some(reason) => interweave_local_client_api::AddressChange::Refused {
                reason,
                detail: "scripted".to_owned(),
            },
            None => interweave_local_client_api::AddressChange::Added,
        })
    }

    async fn remove_bootstrap_address(
        &self,
        address: String,
    ) -> Result<interweave_local_client_api::AddressChange, TransportError> {
        self.fake.call(format!("remove_address {address}"));
        Ok(interweave_local_client_api::AddressChange::Refused {
            reason: interweave_local_client_api::AddressRefusal::Authored,
            detail: "config.yaml's".to_owned(),
        })
    }

    async fn bootstrap_addresses(
        &self,
    ) -> Result<Vec<interweave_local_client_api::BootstrapAddress>, TransportError> {
        self.fake.call("list_addresses".to_owned());
        Ok(Vec::new())
    }

    async fn add_bootstrap_addresses(
        &self,
        addresses: Vec<String>,
    ) -> Result<interweave_local_client_api::AddressesChange, TransportError> {
        self.fake
            .call(format!("add_addresses {}", addresses.join(" ")));
        Ok(interweave_local_client_api::AddressesChange::Added(vec![
            interweave_local_client_api::LineChange::Added;
            addresses.len()
        ]))
    }

    async fn own_addresses(
        &self,
    ) -> Result<interweave_local_client_api::OwnAddresses, TransportError> {
        self.fake.call("own_addresses".to_owned());
        Ok(interweave_local_client_api::OwnAddresses {
            peer: peer(),
            addresses: vec![interweave_local_client_api::OwnAddress {
                address: format!("/ip4/192.168.1.20/tcp/4001/p2p/{}", peer().as_str()),
                kind: interweave_local_client_api::OwnAddressKind::Listen,
            }],
            truncated: false,
        })
    }
}
