// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! `RELAY.md` §8's served-address gate: the relay server offers the hop
//! protocol -- and so accepts a reservation or a circuit -- only while it
//! SERVES at least one direct address: a verified DIRECT external
//! address, or an address the operator declared (ADR-0035, "A relay
//! server on an operator-declared address") that is not withheld.
//!
//! # What the server is told, and from where
//!
//! As first built (2026-09-26) the gate opened on the Swarm's confirmed
//! direct addresses alone, and the server learned exactly those from the
//! Swarm's own `ExternalAddrConfirmed`/`Expired`. Since the declared
//! address the set has two sources, so this wrapper OWNS what the server
//! is told: the Swarm's confirmed direct addresses UNION the declared
//! addresses MINUS those the AutoNAT driver withholds ([`HopGated::
//! set_withheld`], rule 4: a declared address with fresh failure evidence
//! of its own that is not verified). A direct confirmation or expiry from
//! the Swarm is not forwarded as it came: the set is recomputed and the
//! difference handed to the server as synthetic `FromSwarm` events, so a
//! declared address the Swarm never confirmed is in the server's set from
//! the first entry point on, and an expiry of an address that is also
//! declared leaves it there. Relayed (circuit) events pass through
//! untouched, so `ServedAddresses` below still withholds and counts them.
//!
//! The declaration never becomes one of the Swarm's external addresses:
//! nothing here calls `add_external_address`, so Identify does not carry
//! it (rule 3), and it is never verified-public evidence (rule 2): the
//! AutoNAT verdict reads its own probes, never this set.
//! `tests/relay_hop_gate.rs`'s declared-address tests pin all of it on
//! the wire.
//!
//! # Why a relay serving no address must refuse
//!
//! The pinned server serves under a forced `Status::Enable`
//! (`relay_server_driver::build_behaviour`) and hands a client every
//! external address the Swarm holds. With none, it accepts a reservation
//! that carries none; the client refuses it (`NoAddressesInReservation`)
//! while the relay counts it against its ceiling until the connection
//! closes -- and `libp2p-relay` 0.22.0 reads a re-ask over the same
//! connection as a renewal that skips the per-peer ceiling and is
//! refused only on the TOTAL, which those phantoms hold. SPIKE-004
//! phase B measured it (node row `early`, 2026-09-26).
//!
//! # Per request, not per connection
//!
//! The gate answers every inbound stream, not the connection: the
//! Swarm asks a handler's `listen_protocol` once per inbound stream
//! (`libp2p-swarm-0.48.0` `connection.rs:440`), and [`HopGatedHandler`]
//! reads the gate there each time, substituting the denied upgrade
//! while it is shut. So a connection opened while the gate was open is
//! refused its next RESERVE -- a renewal -- or CONNECT once the served
//! set empties. [`crate::class_gate::ClassGated`] could not do this: it
//! chooses a handler once, at establishment, and never revisits an
//! admitted connection. Closing the connections instead would drop
//! every reservation at once. The client sees the hop protocol as
//! unsupported (`ReserveError::Unsupported`), not a status: the crate's
//! denial status is `pub(crate)`, so nothing above the crate can send
//! one, and the forced `Status::Enable` below is left alone.
//!
//! # And again when the request arrives
//!
//! Negotiation is not the request. The crate reads RESERVE or CONNECT
//! from a negotiated stream later, with a sixty-second timeout and up to
//! ten streams per connection (`libp2p-relay` 0.22.0
//! `behaviour/handler.rs:56-57,428-440`, `protocol/inbound_hop.rs:179-209`),
//! and grants from the addresses it holds THEN. So a stream opened while
//! the gate was open could carry a request after it shut, and be granted
//! a reservation with no address -- the phantom the gate exists to
//! prevent (#129 review F2). [`HopGated`] therefore reads the gate a
//! second time, where the request reaches the behaviour, and drops one
//! that arrives shut: the crate records nothing before it accepts, and
//! the request owns its stream, so dropping it closes the stream and the
//! client sees it end (`ReserveError::Io`), not a status.
//!
//! The request is recognised by its `Debug` form, because the handler's
//! event type is `pub(crate)` in the crate. A libp2p bump that renamed it
//! would stop the match silently, so [`HopCounters::requests`] counts
//! every one recognised, and `tests/relay_hop_gate.rs` asserts a granted
//! reservation was among them.
//!
//! # Advertisement follows the gate, and needs nothing from it
//!
//! What Identify advertises is recomputed from `listen_protocol` when a
//! connection is polled (`connection.rs:456-467`), and an idle
//! connection is not polled. No waker is needed here for a confirmation
//! or an expiry from the Swarm: Identify answers exactly those events by
//! notifying EVERY connection's handler (`libp2p-identify` 0.48.0
//! `behaviour.rs:551-568`, `AddressesChanged`), which polls the
//! connection, which recomputes the set and pushes it. A waker registry
//! was built here first and removed: a mutation that stopped it waking
//! anything left the test that pins the advertisement green
//! (`tests/relay_hop_gate.rs`, "hop advertised after the flip" -- the
//! step that fails if Identify stops doing it). The other two moves --
//! a declared address served from start, and [`HopGated::set_withheld`]
//! -- tell Identify nothing, so an idle connection's advertisement can
//! lag them until it is next polled; the request itself is gated on the
//! gate's state NOW, at negotiation and at arrival, so the lag is in
//! what is advertised and never in what is granted.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll};

use either::Either;
use libp2p::core::Endpoint;
use libp2p::core::transport::PortUse;
use libp2p::core::upgrade::DeniedUpgrade;
use libp2p::swarm::behaviour::{ExternalAddrConfirmed, ExternalAddrExpired};
use libp2p::swarm::handler::{
    ConnectionEvent, ConnectionHandler, ConnectionHandlerEvent, FullyNegotiatedInbound,
    ListenUpgradeError, SendWrapper,
};
use libp2p::swarm::{
    ConnectionDenied, ConnectionId, FromSwarm, NetworkBehaviour, SubstreamProtocol, THandler,
    THandlerInEvent, THandlerOutEvent, ToSwarm,
};
use libp2p::{Multiaddr, PeerId};

use crate::served_addresses::is_relayed;

/// Whether hop is offered, shared by the behaviour and every handler.
#[derive(Debug, Default)]
struct Gate(AtomicBool);

impl Gate {
    fn is_open(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    fn set(&self, open: bool) {
        self.0.store(open, Ordering::Release);
    }
}

/// What the gate counted.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct HopCounters {
    /// RESERVE and CONNECT requests recognised reaching the server.
    pub requests: u64,
    /// Of those, dropped because they arrived with the gate shut.
    pub refused_late: u64,
}

/// A handle on the gate's counters that outlives the move into the
/// Swarm, the shape `HolePunchCounterHandle` has: a late refusal leaves
/// no other trace (the client sees its stream end), so this count is the
/// only place it is visible -- the gate records its own refusals
/// (`SwarmRuntime::relay_hop_counters`).
#[derive(Debug, Clone, Default)]
pub struct HopCounterHandle {
    inner: Arc<std::sync::Mutex<HopCounters>>,
}

impl HopCounterHandle {
    /// The counters as they stand.
    #[must_use]
    pub fn snapshot(&self) -> HopCounters {
        *self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn update(&self, f: impl FnOnce(&mut HopCounters)) {
        f(&mut self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner));
    }
}

/// Whether a relay handler event is an inbound RESERVE or CONNECT, by the
/// `Debug` form of `libp2p-relay` 0.22.0's `handler::Event`
/// (`behaviour/handler.rs:235-266`) inside the behaviour's `Either`.
fn is_request(event: &impl std::fmt::Debug) -> bool {
    let shown = format!("{event:?}");
    shown.starts_with("Left(Event::ReservationReqReceived")
        || shown.starts_with("Left(Event::CircuitReqReceived")
}

/// Where a served address came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServedSource {
    /// The operator's declaration (ADR-0035): never verified-public
    /// evidence.
    Declared,
    /// Confirmed by the Swarm, which only the AutoNAT verdict does for a
    /// direct address.
    Verified,
}

/// One row of [`HopGated::served`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Served {
    /// The direct address.
    pub address: Multiaddr,
    /// Its source; an address both declared and verified is `Verified`.
    pub source: ServedSource,
    /// A declared address the driver withholds (rule 4): listed, and not
    /// told to the server. Never `true` for a verified one.
    pub withheld: bool,
}

/// The relay server with hop offered only while it serves a direct
/// address: a verified one, or a declared one not withheld.
pub struct HopGated<B> {
    inner: B,
    gate: Arc<Gate>,
    counters: HopCounterHandle,
    /// The direct external addresses the Swarm has confirmed and not
    /// expired, in confirmation order. A circuit address never enters:
    /// it is not an address a reservation from this relay can carry
    /// (`served_addresses`).
    verified: Vec<Multiaddr>,
    /// The operator's declared addresses, in declaration order.
    declared: Vec<Multiaddr>,
    /// Declared addresses the AutoNAT driver withholds.
    withheld: HashSet<Multiaddr>,
    /// What the server has been told, in the order it was told.
    told: Vec<Multiaddr>,
    /// Whether `told` may be behind the target: set at construction, so
    /// the first entry point the Swarm calls tells the server the
    /// declared set before any request can reach it.
    pending: bool,
}

impl<B> HopGated<B> {
    /// Wrap `inner`, shut until the first direct address is confirmed.
    #[must_use]
    pub fn new(inner: B) -> Self {
        Self::with_declared(inner, Vec::new())
    }

    /// Wrap `inner` with the operator's `declared` addresses, served
    /// from the first entry point the Swarm calls.
    ///
    /// A circuit address is dropped here, whoever built the list: the
    /// inner `ServedAddresses` never lets one reach the server, so
    /// counting it as told would open the gate over a server holding
    /// nothing to put in a reservation -- the address-less grant this
    /// gate exists to prevent. Pinned by
    /// `a_circuit_declaration_never_opens_the_gate`.
    #[must_use]
    pub fn with_declared(inner: B, mut declared: Vec<Multiaddr>) -> Self {
        declared.retain(|address| !is_relayed(address));
        Self {
            inner,
            gate: Arc::default(),
            counters: HopCounterHandle::default(),
            verified: Vec::new(),
            declared,
            withheld: HashSet::new(),
            told: Vec::new(),
            pending: true,
        }
    }

    /// Every direct address the server may serve: each verified one,
    /// then each declared one that is not also verified, the latter
    /// marked when withheld. For the status surface (`admin.status`'s
    /// `relay_server`); a declared address is never reported
    /// `Verified` unless the Swarm confirmed it.
    #[must_use]
    pub fn served(&self) -> Vec<Served> {
        let verified = self.verified.iter().map(|address| Served {
            address: address.clone(),
            source: ServedSource::Verified,
            withheld: false,
        });
        let declared = self
            .declared
            .iter()
            .filter(|a| !self.verified.contains(a))
            .map(|address| Served {
                address: address.clone(),
                source: ServedSource::Declared,
                withheld: self.withheld.contains(address),
            });
        verified.chain(declared).collect()
    }

    /// What the server should hold now: verified, then declared and
    /// neither verified nor withheld.
    fn target(&self) -> Vec<Multiaddr> {
        let mut target = self.verified.clone();
        for address in &self.declared {
            if !self.withheld.contains(address) && !target.contains(address) {
                target.push(address.clone());
            }
        }
        target
    }

    /// What was counted so far.
    #[must_use]
    pub fn counters(&self) -> HopCounters {
        self.counters.snapshot()
    }

    /// A handle on the counters, to be read after the Swarm owns this.
    #[must_use]
    pub fn counter_handle(&self) -> HopCounterHandle {
        self.counters.clone()
    }

    /// Whether hop is offered now.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.gate.is_open()
    }

    /// The wrapped behaviour.
    pub const fn inner(&self) -> &B {
        &self.inner
    }

    fn handler<H>(&self, inner: H) -> HopGatedHandler<H> {
        HopGatedHandler {
            inner,
            gate: Arc::clone(&self.gate),
        }
    }
}

impl<B: NetworkBehaviour> HopGated<B> {
    /// Replace the declared addresses the driver withholds (ADR-0035 rule
    /// 4), and tell the server at once -- so a withdrawal the driver
    /// publishes in the same step finds the gate already moved.
    pub fn set_withheld(&mut self, withheld: HashSet<Multiaddr>) {
        if withheld != self.withheld {
            self.withheld = withheld;
            self.pending = true;
        }
        self.sync();
    }

    /// Bring what the server holds to [`Self::target`].
    ///
    /// The order inside -- shut before the last address is withdrawn,
    /// fresh addresses told before stale ones, open after the first is
    /// learned -- is defensive, and no test pins it, because nothing can
    /// observe it: this runs to completion on the Swarm task, the server
    /// (under the forced `Status::Enable`) only records the addresses,
    /// and a request reaches it only through `on_connection_handler_event`,
    /// which runs this first and then reads the gate. What keeps an
    /// address-less grant out is that arrival check
    /// (`a_request_on_a_stream_negotiated_open_is_dropped_when_the_gate_shut_before_it_arrived`
    /// in `tests/relay_hop_gate.rs`); a stream a connection task lets
    /// through mid-sync is checked there, and refused and counted as late
    /// if the gate has shut by then.
    fn sync(&mut self) {
        if !self.pending {
            return;
        }
        self.pending = false;
        let target = self.target();
        if target.is_empty() {
            self.gate.set(false);
        }
        for addr in target.iter().filter(|a| !self.told.contains(a)) {
            self.inner
                .on_swarm_event(FromSwarm::ExternalAddrConfirmed(ExternalAddrConfirmed {
                    addr,
                }));
        }
        for addr in self.told.iter().filter(|a| !target.contains(a)) {
            self.inner
                .on_swarm_event(FromSwarm::ExternalAddrExpired(ExternalAddrExpired { addr }));
        }
        self.told = target;
        if !self.told.is_empty() {
            self.gate.set(true);
        }
    }
}

impl<B: NetworkBehaviour> NetworkBehaviour for HopGated<B>
where
    THandlerOutEvent<B>: std::fmt::Debug,
{
    type ConnectionHandler = HopGatedHandler<B::ConnectionHandler>;
    type ToSwarm = B::ToSwarm;

    fn handle_established_inbound_connection(
        &mut self,
        id: ConnectionId,
        peer: PeerId,
        local: &Multiaddr,
        remote: &Multiaddr,
    ) -> Result<THandler<Self>, ConnectionDenied> {
        self.sync();
        let inner = self
            .inner
            .handle_established_inbound_connection(id, peer, local, remote)?;
        Ok(self.handler(inner))
    }

    fn handle_established_outbound_connection(
        &mut self,
        id: ConnectionId,
        peer: PeerId,
        addr: &Multiaddr,
        role: Endpoint,
        port: PortUse,
    ) -> Result<THandler<Self>, ConnectionDenied> {
        self.sync();
        let inner = self
            .inner
            .handle_established_outbound_connection(id, peer, addr, role, port)?;
        Ok(self.handler(inner))
    }

    fn handle_pending_inbound_connection(
        &mut self,
        id: ConnectionId,
        local: &Multiaddr,
        remote: &Multiaddr,
    ) -> Result<(), ConnectionDenied> {
        self.inner
            .handle_pending_inbound_connection(id, local, remote)
    }

    fn handle_pending_outbound_connection(
        &mut self,
        id: ConnectionId,
        peer: Option<PeerId>,
        addresses: &[Multiaddr],
        role: Endpoint,
    ) -> Result<Vec<Multiaddr>, ConnectionDenied> {
        self.inner
            .handle_pending_outbound_connection(id, peer, addresses, role)
    }

    /// A direct address's confirmation or expiry updates the verified
    /// set and reaches the server only as the difference it makes to
    /// what is served ([`Self::sync`], which moves the gate in order);
    /// every other event, circuit addresses' included, reaches the
    /// server as it came.
    fn on_swarm_event(&mut self, event: FromSwarm<'_>) {
        match &event {
            FromSwarm::ExternalAddrConfirmed(e) if !is_relayed(e.addr) => {
                if !self.verified.contains(e.addr) {
                    self.verified.push(e.addr.clone());
                    self.pending = true;
                }
                self.sync();
                return;
            }
            FromSwarm::ExternalAddrExpired(e) if !is_relayed(e.addr) => {
                if self.verified.contains(e.addr) {
                    self.verified.retain(|a| a != e.addr);
                    self.pending = true;
                }
                self.sync();
                return;
            }
            _ => {}
        }
        self.sync();
        self.inner.on_swarm_event(event);
    }

    fn on_connection_handler_event(
        &mut self,
        peer: PeerId,
        id: ConnectionId,
        event: THandlerOutEvent<Self>,
    ) {
        self.sync();
        if is_request(&event) {
            let shut = !self.gate.is_open();
            self.counters.update(|c| {
                c.requests += 1;
                c.refused_late += u64::from(shut);
            });
            if shut {
                return;
            }
        }
        self.inner.on_connection_handler_event(peer, id, event);
    }

    fn poll(
        &mut self,
        cx: &mut Context<'_>,
    ) -> Poll<ToSwarm<Self::ToSwarm, THandlerInEvent<Self>>> {
        self.sync();
        self.inner.poll(cx)
    }
}

/// The relay server's handler, refusing its inbound streams while the
/// gate is shut. The server offers exactly one inbound protocol, hop
/// (`libp2p-relay` 0.22.0 `behaviour/handler.rs:517-524`; a relayed
/// connection gets the crate's dummy, which offers none), so shutting
/// every inbound stream of this handler is shutting hop and nothing
/// else.
pub struct HopGatedHandler<H> {
    inner: H,
    gate: Arc<Gate>,
}

impl<H: ConnectionHandler> ConnectionHandler for HopGatedHandler<H> {
    type FromBehaviour = H::FromBehaviour;
    type ToBehaviour = H::ToBehaviour;
    // Two-sided, as `ClassGatedHandler`'s is and for its reason: the shut
    // side must offer SOMETHING, and `DeniedUpgrade` is the something
    // that is empty.
    type InboundProtocol = Either<SendWrapper<H::InboundProtocol>, SendWrapper<DeniedUpgrade>>;
    type InboundOpenInfo = Either<H::InboundOpenInfo, ()>;
    type OutboundProtocol = H::OutboundProtocol;
    type OutboundOpenInfo = H::OutboundOpenInfo;

    /// Read on every inbound stream, so the gate's state NOW decides --
    /// never the state the connection was established under.
    fn listen_protocol(&self) -> SubstreamProtocol<Self::InboundProtocol, Self::InboundOpenInfo> {
        let protocol = self.inner.listen_protocol();
        if self.gate.is_open() {
            protocol
                .map_upgrade(|u| Either::Left(SendWrapper(u)))
                .map_info(Either::Left)
        } else {
            // An empty protocol set (`DeniedUpgrade::protocol_info()` is
            // `iter::empty()`), the same denial the crate offers under
            // `Status::Disable`: the stream fails negotiation and nothing
            // reaches the server. The inner timeout is kept.
            protocol
                .map_upgrade(|_| Either::Right(SendWrapper(DeniedUpgrade)))
                .map_info(|_| Either::Right(()))
        }
    }

    fn on_behaviour_event(&mut self, event: Self::FromBehaviour) {
        self.inner.on_behaviour_event(event);
    }

    fn connection_keep_alive(&self) -> bool {
        self.inner.connection_keep_alive()
    }

    fn poll(
        &mut self,
        cx: &mut Context<'_>,
    ) -> Poll<
        ConnectionHandlerEvent<Self::OutboundProtocol, Self::OutboundOpenInfo, Self::ToBehaviour>,
    > {
        self.inner.poll(cx)
    }

    fn poll_close(&mut self, cx: &mut Context<'_>) -> Poll<Option<Self::ToBehaviour>> {
        self.inner.poll_close(cx)
    }

    fn on_connection_event(
        &mut self,
        event: ConnectionEvent<
            '_,
            Self::InboundProtocol,
            Self::OutboundProtocol,
            Self::InboundOpenInfo,
            Self::OutboundOpenInfo,
        >,
    ) {
        let inner = &mut self.inner;
        match event {
            ConnectionEvent::FullyNegotiatedInbound(inbound) => {
                // The upgrade's Output is `futures::future::Either`, the
                // info this handler's `either::Either` -- as in
                // `class_gate`. The shut side negotiates nothing, so its
                // arm cannot arrive, and is dropped rather than asserted.
                let (futures::future::Either::Left(protocol), Either::Left(info)) =
                    (inbound.protocol, inbound.info)
                else {
                    return;
                };
                inner.on_connection_event(ConnectionEvent::FullyNegotiatedInbound(
                    FullyNegotiatedInbound { protocol, info },
                ));
            }
            ConnectionEvent::ListenUpgradeError(err) => {
                let (Either::Left(info), Either::Left(error)) = (err.info, err.error) else {
                    return;
                };
                inner.on_connection_event(ConnectionEvent::ListenUpgradeError(
                    ListenUpgradeError { info, error },
                ));
            }
            ConnectionEvent::FullyNegotiatedOutbound(outbound) => {
                inner.on_connection_event(ConnectionEvent::FullyNegotiatedOutbound(outbound));
            }
            ConnectionEvent::AddressChange(change) => {
                inner.on_connection_event(ConnectionEvent::AddressChange(change));
            }
            ConnectionEvent::DialUpgradeError(err) => {
                inner.on_connection_event(ConnectionEvent::DialUpgradeError(err));
            }
            ConnectionEvent::LocalProtocolsChange(change) => {
                inner.on_connection_event(ConnectionEvent::LocalProtocolsChange(change));
            }
            ConnectionEvent::RemoteProtocolsChange(change) => {
                inner.on_connection_event(ConnectionEvent::RemoteProtocolsChange(change));
            }
            // `#[non_exhaustive]`: a variant a libp2p bump adds is NOT
            // forwarded -- check this arm on every upgrade, as
            // `class_gate`'s identical arm says.
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;
    use libp2p::core::upgrade::DeniedUpgrade;
    use libp2p::swarm::behaviour::ExternalAddrConfirmed;

    /// A handler event that prints as the relay's does: the arrival
    /// check knows a request only by that (#129 re-review N2).
    enum Shown {
        Request,
        Circuit,
        Other,
    }

    impl std::fmt::Debug for Shown {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Self::Request => f.write_str(
                    "Left(Event::ReservationReqReceived { inbound_reservation_req: .., endpoint: .., renewed: false })",
                ),
                Self::Circuit => f.write_str(
                    "Left(Event::CircuitReqReceived { inbound_circuit_req: .., endpoint: .. })",
                ),
                Self::Other => f.write_str("Left(Event::ReservationTimedOut)"),
            }
        }
    }

    struct StubHandler;

    impl ConnectionHandler for StubHandler {
        type FromBehaviour = ();
        type ToBehaviour = Shown;
        type InboundProtocol = DeniedUpgrade;
        type OutboundProtocol = DeniedUpgrade;
        type InboundOpenInfo = ();
        type OutboundOpenInfo = ();

        fn listen_protocol(&self) -> SubstreamProtocol<Self::InboundProtocol> {
            SubstreamProtocol::new(DeniedUpgrade, ())
        }

        fn on_behaviour_event(&mut self, (): ()) {}

        fn poll(
            &mut self,
            _: &mut Context<'_>,
        ) -> Poll<ConnectionHandlerEvent<Self::OutboundProtocol, (), Self::ToBehaviour>> {
            Poll::Pending
        }

        fn on_connection_event(
            &mut self,
            _: ConnectionEvent<'_, Self::InboundProtocol, Self::OutboundProtocol, (), ()>,
        ) {
        }
    }

    /// Counts what reaches the wrapped server, and keeps the external
    /// addresses it was told, as the crate's `ExternalAddresses` does.
    #[derive(Default)]
    struct Server {
        requests: usize,
        others: usize,
        externals: Vec<Multiaddr>,
    }

    impl NetworkBehaviour for Server {
        type ConnectionHandler = StubHandler;
        type ToSwarm = ();

        fn handle_established_inbound_connection(
            &mut self,
            _: ConnectionId,
            _: PeerId,
            _: &Multiaddr,
            _: &Multiaddr,
        ) -> Result<THandler<Self>, ConnectionDenied> {
            Ok(StubHandler)
        }

        fn handle_established_outbound_connection(
            &mut self,
            _: ConnectionId,
            _: PeerId,
            _: &Multiaddr,
            _: Endpoint,
            _: PortUse,
        ) -> Result<THandler<Self>, ConnectionDenied> {
            Ok(StubHandler)
        }

        fn on_swarm_event(&mut self, event: FromSwarm<'_>) {
            match event {
                FromSwarm::ExternalAddrConfirmed(e) => self.externals.push(e.addr.clone()),
                FromSwarm::ExternalAddrExpired(e) => self.externals.retain(|a| a != e.addr),
                _ => {}
            }
        }

        fn on_connection_handler_event(&mut self, _: PeerId, _: ConnectionId, event: Shown) {
            match event {
                Shown::Request | Shown::Circuit => self.requests += 1,
                Shown::Other => self.others += 1,
            }
        }

        fn poll(&mut self, _: &mut Context<'_>) -> Poll<ToSwarm<(), ()>> {
            Poll::Pending
        }
    }

    fn confirm(gated: &mut HopGated<Server>, addr: &Multiaddr) {
        gated.on_swarm_event(FromSwarm::ExternalAddrConfirmed(ExternalAddrConfirmed {
            addr,
        }));
    }

    fn expire(gated: &mut HopGated<Server>, addr: &Multiaddr) {
        gated.on_swarm_event(FromSwarm::ExternalAddrExpired(
            libp2p::swarm::behaviour::ExternalAddrExpired { addr },
        ));
    }

    #[test]
    fn the_server_is_told_verified_union_declared_minus_withheld() {
        let declared: Multiaddr = "/ip4/8.8.8.8/tcp/4001".parse().expect("valid");
        let verified: Multiaddr = "/ip4/1.1.1.1/tcp/4001".parse().expect("valid");
        let circuit: Multiaddr = format!(
            "/ip4/192.0.2.9/tcp/4001/p2p/{}/p2p-circuit",
            PeerId::random()
        )
        .parse()
        .expect("valid");
        let mut gated = HopGated::with_declared(Server::default(), vec![declared.clone()]);
        // THE FIRST ENTRY POINT tells the server the declaration: a
        // request is the first thing here, and it reaches the server.
        let (peer, id) = (PeerId::random(), ConnectionId::new_unchecked(1));
        gated.on_connection_handler_event(peer, id, Shown::Request);
        assert!(gated.is_open());
        assert_eq!(gated.inner().externals, vec![declared.clone()]);
        assert_eq!(gated.inner().requests, 1);
        // A verified address joins it; a circuit one passes through
        // untouched (the inner `ServedAddresses` withholds it in
        // production) and is not served.
        confirm(&mut gated, &verified);
        confirm(&mut gated, &circuit);
        assert_eq!(
            gated.inner().externals,
            vec![declared.clone(), verified.clone(), circuit.clone()]
        );
        expire(&mut gated, &circuit);
        // The declared address verified and then expired by the Swarm
        // stays served: the expiry does not reach the server.
        confirm(&mut gated, &declared);
        expire(&mut gated, &declared);
        assert_eq!(
            gated.inner().externals,
            vec![declared.clone(), verified.clone()]
        );
        // Withheld: gone from the server, while the verified one keeps
        // the gate open.
        gated.set_withheld(HashSet::from([declared.clone()]));
        assert_eq!(gated.inner().externals, vec![verified.clone()]);
        assert!(gated.is_open());
        assert_eq!(
            gated.served(),
            vec![
                Served {
                    address: verified.clone(),
                    source: ServedSource::Verified,
                    withheld: false,
                },
                Served {
                    address: declared.clone(),
                    source: ServedSource::Declared,
                    withheld: true,
                },
            ]
        );
        // The verified one expires: nothing is served, the gate shuts.
        expire(&mut gated, &verified);
        assert!(gated.inner().externals.is_empty());
        assert!(!gated.is_open());
        // Released: served again, open.
        gated.set_withheld(HashSet::new());
        assert_eq!(gated.inner().externals, vec![declared]);
        assert!(gated.is_open());
    }

    #[test]
    fn a_request_arriving_while_shut_is_dropped_and_counted_and_nothing_else_is() {
        let mut gated = HopGated::new(Server::default());
        let (peer, id) = (PeerId::random(), ConnectionId::new_unchecked(1));
        // SHUT: the request stops here, counted; the other event passes.
        gated.on_connection_handler_event(peer, id, Shown::Request);
        gated.on_connection_handler_event(peer, id, Shown::Circuit);
        gated.on_connection_handler_event(peer, id, Shown::Other);
        assert_eq!(
            gated.inner().requests,
            0,
            "the shut gate kept the RESERVE and the CONNECT from the server"
        );
        assert_eq!(gated.inner().others, 1);
        assert_eq!(
            gated.counters(),
            HopCounters {
                requests: 2,
                refused_late: 2
            }
        );
        // OPEN: the same request reaches the server -- the control.
        let direct: Multiaddr = "/ip4/198.51.100.7/tcp/4001".parse().expect("valid");
        gated.on_swarm_event(FromSwarm::ExternalAddrConfirmed(ExternalAddrConfirmed {
            addr: &direct,
        }));
        gated.on_connection_handler_event(peer, id, Shown::Request);
        assert_eq!(gated.inner().requests, 1);
        assert_eq!(
            gated.counter_handle().snapshot(),
            HopCounters {
                requests: 3,
                refused_late: 2
            },
            "and the handle the runtime reads says the same"
        );
    }

    #[test]
    fn a_circuit_declaration_never_opens_the_gate() {
        let circuit: Multiaddr = format!(
            "/ip4/192.0.2.9/tcp/4001/p2p/{}/p2p-circuit",
            PeerId::random()
        )
        .parse()
        .expect("valid");
        let direct: Multiaddr = "/ip4/8.8.8.8/tcp/4001".parse().expect("valid");
        let (peer, id) = (PeerId::random(), ConnectionId::new_unchecked(1));
        // A circuit-only declaration built in Rust, past profile-config:
        // nothing is told, nothing is served, and the gate stays shut.
        let mut gated = HopGated::with_declared(Server::default(), vec![circuit.clone()]);
        gated.on_connection_handler_event(peer, id, Shown::Request);
        assert!(!gated.is_open());
        assert!(gated.inner().externals.is_empty());
        assert!(gated.served().is_empty());
        // The control: the same list with a direct address beside it
        // opens the gate, and serves the direct address alone.
        let mut gated = HopGated::with_declared(Server::default(), vec![circuit, direct.clone()]);
        gated.on_connection_handler_event(peer, id, Shown::Request);
        assert!(gated.is_open());
        assert_eq!(gated.inner().externals, vec![direct.clone()]);
        assert_eq!(
            gated
                .served()
                .into_iter()
                .map(|s| s.address)
                .collect::<Vec<_>>(),
            vec![direct]
        );
    }
}
