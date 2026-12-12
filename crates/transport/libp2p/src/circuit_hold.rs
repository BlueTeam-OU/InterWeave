// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! `DCUTR.md` §2, A 2026-12-12: a circuit is opened with the relay's
//! Identify in hand.
//!
//! # Why the relay client is held
//!
//! The pinned `libp2p-dcutr` (0.15.0) copies the address candidates it
//! holds into a relayed connection's handler when that connection is
//! established, at both ends, and reads them again for no later round
//! on it (`Behaviour::handle_established_{inbound,outbound}_connection`).
//! This profile learns its public address from the relay's Identify --
//! `libp2p-identify` 0.48.0 queues `Event::Received` and then the
//! observed address as `NewExternalAddrCandidate` from the same handler
//! event -- and nothing ordered that exchange before the circuit. A
//! circuit that beat it carried this profile's bound listeners alone,
//! the far end punched private addresses, and the peer cooled down for
//! `retry_cooldown`.
//!
//! So this profile dials a circuit through a relay, and listens on a
//! circuit through one, only once that relay's Identify has been
//! RECEIVED on the connection the circuit rides, or [`IDENTIFY_WAIT`]
//! after that connection was established, whichever is first. The wait
//! is for Identify's arrival and not for a candidate: the release is
//! given the connection alone, nothing of what Identify said, so an
//! observation the boundary withholds (`DCUTR.md` §6) releases the
//! circuit as any other does. A circuit opened at the bound is eligible like any
//! other; nothing in [`crate::hole_punch::HolePunchScope`] asks how it
//! was opened.
//!
//! # Why at the handler
//!
//! Every circuit, dial or listen, is asked for by the relay CLIENT's
//! handler on the connection to the relay: the client behaviour hands a
//! `Reserve` or `EstablishCircuit` to the handler of a connection it
//! already holds (`libp2p-relay` 0.22.0, `priv_client.rs`, the
//! `ListenReq` and `DialReq` arms) or -- holding none -- dials the relay
//! and feeds the command into the new handler at creation
//! (`handle_established_outbound_connection`), and the handler then asks
//! for an outbound substream for the hop protocol
//! (`priv_client/handler.rs`). A hold of the behaviour's `NotifyHandler`
//! would miss the second path, which never emits one. The handler's
//! request is the one step both paths share, so
//! [`CircuitHoldHandler`] holds exactly that: the inner handler's
//! `OutboundSubstreamRequest`s, buffered in order and released in order;
//! everything else passes. Its own timer starts when the handler is
//! built, which is at the connection's establishment, so the bound does
//! not depend on the runtime's retry tick. Once released it stays
//! released: a renewal later on the same connection is not held. The
//! crate's own bound on a hop request (sixty seconds) starts from the
//! request, inside the handler, before the hold sees it, and is far
//! longer than the hold.
//!
//! A relayed connection's handler is the crate's dummy, which asks for
//! nothing, so it is built released and not tracked.
//!
//! # The behaviour side
//!
//! [`CircuitHold::identify_received`] is called by the runtime for every
//! `identify::Event::Received`; for a connection whose handler is still
//! holding it sends that handler the release ([`HoldIn::IdentifyReceived`],
//! `NotifyHandler::One`) once, and for any other connection it does
//! nothing. A handler whose bound fired first says so
//! ([`HoldOut::BoundReached`]), so the behaviour stops holding it and an
//! Identify after the bound sends nothing. What it tracks is keyed by
//! connection and removed on the release, on the bound, on
//! `ConnectionClosed`, and on the `DialFailure` or `ListenFailure` the
//! Swarm reports when a later behaviour denied a connection this one had
//! already built a handler for. Pinned by
//! `tracked_state_leaves_at_every_exit` and
//! `the_bound_leaves_the_behaviour_and_a_late_identify_sends_nothing`.

use std::collections::{HashMap, VecDeque};
use std::future::Future as _;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

use libp2p::core::Endpoint;
use libp2p::core::transport::PortUse;
use libp2p::multiaddr::Protocol;
use libp2p::swarm::behaviour::{ConnectionClosed, DialFailure, ListenFailure};
use libp2p::swarm::handler::ConnectionEvent;
use libp2p::swarm::{
    ConnectionDenied, ConnectionHandler, ConnectionHandlerEvent, ConnectionId, FromSwarm,
    NetworkBehaviour, NotifyHandler, SubstreamProtocol, THandler, THandlerInEvent,
    THandlerOutEvent, ToSwarm,
};
use libp2p::{Multiaddr, PeerId};

/// How long a circuit waits for the relay's Identify after the
/// connection it rides was established (`DCUTR.md` §2, A 2026-12-12:
/// a constant, no setting).
pub const IDENTIFY_WAIT: Duration = Duration::from_secs(2);

/// What the behaviour sends its handler: the inner behaviour's own
/// event, or the release.
#[derive(Debug)]
pub enum HoldIn<T> {
    /// The wrapped behaviour's event, passed to the inner handler.
    Inner(T),
    /// The relay's Identify was received on this connection.
    IdentifyReceived,
}

/// What the handler sends its behaviour: the inner handler's own event,
/// or that the bound released it before Identify did.
#[derive(Debug)]
pub enum HoldOut<T> {
    /// The wrapped handler's event, passed to the inner behaviour.
    Inner(T),
    /// [`IDENTIFY_WAIT`] passed with no Identify: the handler released
    /// itself.
    BoundReached,
}

/// The relay client under `DCUTR.md` §2's ordering.
pub struct CircuitHold<B> {
    inner: B,
    /// Connections whose handler is holding: not told of Identify, and
    /// not reported its bound. With the peer each one is to.
    holding: HashMap<ConnectionId, PeerId>,
    /// Releases to deliver, in order.
    releases: VecDeque<(PeerId, ConnectionId)>,
    /// The task that last polled, woken when a release is queued from
    /// outside `poll`.
    waker: Option<Waker>,
}

impl<B> CircuitHold<B> {
    /// Wrap `inner`.
    pub fn new(inner: B) -> Self {
        Self {
            inner,
            holding: HashMap::new(),
            releases: VecDeque::new(),
            waker: None,
        }
    }

    /// The wrapped behaviour.
    pub const fn inner(&self) -> &B {
        &self.inner
    }

    /// The wrapped behaviour, mutably.
    pub fn inner_mut(&mut self) -> &mut B {
        &mut self.inner
    }

    /// The relay's Identify arrived on `connection`: release its
    /// handler, if it is one this wrapper built holding and has not
    /// released yet. Any other connection is ignored.
    pub fn identify_received(&mut self, connection: ConnectionId) {
        if let Some(peer) = self.holding.remove(&connection) {
            self.releases.push_back((peer, connection));
            if let Some(waker) = self.waker.take() {
                waker.wake();
            }
        }
    }

    /// Connections this wrapper is tracking: holding, or with a release
    /// queued.
    #[must_use]
    pub fn tracked(&self) -> usize {
        self.holding.len() + self.releases.len()
    }

    fn forget(&mut self, connection: ConnectionId) {
        self.holding.remove(&connection);
        self.releases.retain(|(_, c)| *c != connection);
    }

    fn build<H: ConnectionHandler>(
        &mut self,
        id: ConnectionId,
        peer: PeerId,
        relayed: bool,
        inner: H,
    ) -> CircuitHoldHandler<H> {
        if relayed {
            CircuitHoldHandler::released(inner)
        } else {
            self.holding.insert(id, peer);
            CircuitHoldHandler::holding(inner)
        }
    }
}

fn is_relayed(addr: &Multiaddr) -> bool {
    addr.iter().any(|p| p == Protocol::P2pCircuit)
}

impl<B: NetworkBehaviour> NetworkBehaviour for CircuitHold<B> {
    type ConnectionHandler = CircuitHoldHandler<B::ConnectionHandler>;
    type ToSwarm = B::ToSwarm;

    fn handle_established_inbound_connection(
        &mut self,
        id: ConnectionId,
        peer: PeerId,
        local: &Multiaddr,
        remote: &Multiaddr,
    ) -> Result<THandler<Self>, ConnectionDenied> {
        let handler = self
            .inner
            .handle_established_inbound_connection(id, peer, local, remote)?;
        Ok(self.build(id, peer, is_relayed(local), handler))
    }

    fn handle_established_outbound_connection(
        &mut self,
        id: ConnectionId,
        peer: PeerId,
        addr: &Multiaddr,
        role: Endpoint,
        port: PortUse,
    ) -> Result<THandler<Self>, ConnectionDenied> {
        let handler = self
            .inner
            .handle_established_outbound_connection(id, peer, addr, role, port)?;
        Ok(self.build(id, peer, is_relayed(addr), handler))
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

    fn on_swarm_event(&mut self, event: FromSwarm<'_>) {
        match &event {
            FromSwarm::ConnectionClosed(ConnectionClosed { connection_id, .. })
            | FromSwarm::DialFailure(DialFailure { connection_id, .. })
            | FromSwarm::ListenFailure(ListenFailure { connection_id, .. }) => {
                self.forget(*connection_id);
            }
            _ => {}
        }
        self.inner.on_swarm_event(event);
    }

    fn on_connection_handler_event(
        &mut self,
        peer: PeerId,
        id: ConnectionId,
        event: THandlerOutEvent<Self>,
    ) {
        match event {
            HoldOut::Inner(event) => self.inner.on_connection_handler_event(peer, id, event),
            HoldOut::BoundReached => self.forget(id),
        }
    }

    fn poll(
        &mut self,
        cx: &mut Context<'_>,
    ) -> Poll<ToSwarm<Self::ToSwarm, THandlerInEvent<Self>>> {
        if let Some((peer_id, connection)) = self.releases.pop_front() {
            return Poll::Ready(ToSwarm::NotifyHandler {
                peer_id,
                handler: NotifyHandler::One(connection),
                event: HoldIn::IdentifyReceived,
            });
        }
        self.waker = Some(cx.waker().clone());
        self.inner.poll(cx).map(|e| e.map_in(HoldIn::Inner))
    }
}

type HandlerEvent<H> = ConnectionHandlerEvent<
    <H as ConnectionHandler>::OutboundProtocol,
    <H as ConnectionHandler>::OutboundOpenInfo,
    HoldOut<<H as ConnectionHandler>::ToBehaviour>,
>;

/// The relay client's handler, its hop requests held until Identify or
/// the bound.
pub struct CircuitHoldHandler<H: ConnectionHandler> {
    inner: H,
    /// The bound, while holding; `None` once released, for good.
    until: Option<Pin<Box<tokio::time::Sleep>>>,
    /// The inner handler's substream requests, in the order it made
    /// them.
    held: VecDeque<HandlerEvent<H>>,
}

impl<H: ConnectionHandler> CircuitHoldHandler<H> {
    /// A handler holding from now until Identify or [`IDENTIFY_WAIT`].
    /// Needs a tokio runtime, as every handler here is built inside one.
    fn holding(inner: H) -> Self {
        Self {
            inner,
            until: Some(Box::pin(tokio::time::sleep(IDENTIFY_WAIT))),
            held: VecDeque::new(),
        }
    }

    /// A handler that holds nothing.
    const fn released(inner: H) -> Self {
        Self {
            inner,
            until: None,
            held: VecDeque::new(),
        }
    }

    /// Whether this handler is still holding.
    #[must_use]
    pub const fn is_holding(&self) -> bool {
        self.until.is_some()
    }
}

impl<H: ConnectionHandler> ConnectionHandler for CircuitHoldHandler<H> {
    type FromBehaviour = HoldIn<H::FromBehaviour>;
    type ToBehaviour = HoldOut<H::ToBehaviour>;
    type InboundProtocol = H::InboundProtocol;
    type OutboundProtocol = H::OutboundProtocol;
    type InboundOpenInfo = H::InboundOpenInfo;
    type OutboundOpenInfo = H::OutboundOpenInfo;

    fn listen_protocol(&self) -> SubstreamProtocol<Self::InboundProtocol, Self::InboundOpenInfo> {
        self.inner.listen_protocol()
    }

    fn on_behaviour_event(&mut self, event: Self::FromBehaviour) {
        match event {
            HoldIn::Inner(event) => self.inner.on_behaviour_event(event),
            // Released for good; what is held drains from `poll`, in
            // order, before anything the inner handler asks for next.
            HoldIn::IdentifyReceived => self.until = None,
        }
    }

    /// A held request is work the connection still owes, so it votes to
    /// keep the connection while one waits.
    fn connection_keep_alive(&self) -> bool {
        self.inner.connection_keep_alive() || !self.held.is_empty()
    }

    fn poll(&mut self, cx: &mut Context<'_>) -> Poll<HandlerEvent<H>> {
        if let Some(until) = self.until.as_mut()
            && until.as_mut().poll(cx).is_ready()
        {
            self.until = None;
            // Only the bound reports itself: a release by Identify came
            // from the behaviour, which already stopped holding.
            return Poll::Ready(ConnectionHandlerEvent::NotifyBehaviour(
                HoldOut::BoundReached,
            ));
        }
        if self.until.is_none()
            && let Some(event) = self.held.pop_front()
        {
            return Poll::Ready(event);
        }
        loop {
            match self.inner.poll(cx) {
                Poll::Ready(event @ ConnectionHandlerEvent::OutboundSubstreamRequest { .. })
                    if self.until.is_some() =>
                {
                    self.held.push_back(event.map_custom(HoldOut::Inner));
                }
                other => return other.map(|e| e.map_custom(HoldOut::Inner)),
            }
        }
    }

    fn poll_close(&mut self, cx: &mut Context<'_>) -> Poll<Option<Self::ToBehaviour>> {
        self.inner
            .poll_close(cx)
            .map(|event| event.map(HoldOut::Inner))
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
        self.inner.on_connection_event(event);
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::panic)]

    use super::*;
    use libp2p::core::ConnectedPoint;
    use libp2p::core::upgrade::DeniedUpgrade;
    use libp2p::swarm::{ConnectionError, DialError, ListenError, dummy};

    /// What the scripted handler is told to do next.
    #[derive(Debug)]
    enum Ask {
        /// Ask for a substream, tagged so the order can be read back.
        Substream(u8),
        /// Tell the behaviour something.
        Notify(u8),
    }

    /// A handler that emits what it is told, in order.
    #[derive(Default)]
    struct Scripted {
        queued: VecDeque<ConnectionHandlerEvent<DeniedUpgrade, u8, u8>>,
    }

    impl ConnectionHandler for Scripted {
        type FromBehaviour = Ask;
        type ToBehaviour = u8;
        type InboundProtocol = DeniedUpgrade;
        type OutboundProtocol = DeniedUpgrade;
        type InboundOpenInfo = ();
        type OutboundOpenInfo = u8;

        fn listen_protocol(&self) -> SubstreamProtocol<DeniedUpgrade, ()> {
            SubstreamProtocol::new(DeniedUpgrade, ())
        }

        fn on_behaviour_event(&mut self, event: Ask) {
            self.queued.push_back(match event {
                Ask::Substream(tag) => ConnectionHandlerEvent::OutboundSubstreamRequest {
                    protocol: SubstreamProtocol::new(DeniedUpgrade, tag),
                },
                Ask::Notify(tag) => ConnectionHandlerEvent::NotifyBehaviour(tag),
            });
        }

        fn poll(
            &mut self,
            _: &mut Context<'_>,
        ) -> Poll<ConnectionHandlerEvent<DeniedUpgrade, u8, u8>> {
            self.queued.pop_front().map_or(Poll::Pending, Poll::Ready)
        }

        fn on_connection_event(
            &mut self,
            _: ConnectionEvent<'_, DeniedUpgrade, DeniedUpgrade, (), u8>,
        ) {
        }
    }

    fn cx() -> Context<'static> {
        Context::from_waker(Waker::noop())
    }

    /// What the next poll yields: `Some(("substream", tag))`,
    /// `Some(("notify", tag))`, `Some(("bound", 0))` or `None` for
    /// pending.
    fn next(h: &mut CircuitHoldHandler<Scripted>) -> Option<(&'static str, u8)> {
        match h.poll(&mut cx()) {
            Poll::Pending => None,
            Poll::Ready(ConnectionHandlerEvent::OutboundSubstreamRequest { protocol }) => {
                Some(("substream", *protocol.info()))
            }
            Poll::Ready(ConnectionHandlerEvent::NotifyBehaviour(HoldOut::Inner(tag))) => {
                Some(("notify", tag))
            }
            Poll::Ready(ConnectionHandlerEvent::NotifyBehaviour(HoldOut::BoundReached)) => {
                Some(("bound", 0))
            }
            Poll::Ready(_) => panic!("the script emits nothing else"),
        }
    }

    fn ask(h: &mut CircuitHoldHandler<Scripted>, a: Ask) {
        h.on_behaviour_event(HoldIn::Inner(a));
    }

    #[tokio::test(start_paused = true)]
    async fn a_substream_request_is_held_until_identify_and_released_in_order() {
        let mut h = CircuitHoldHandler::holding(Scripted::default());
        ask(&mut h, Ask::Substream(1));
        ask(&mut h, Ask::Notify(9));
        ask(&mut h, Ask::Substream(2));
        // Everything but a substream request passes while holding.
        assert_eq!(next(&mut h), Some(("notify", 9)));
        assert_eq!(next(&mut h), None, "both requests are held");
        assert!(h.is_holding());
        assert!(h.connection_keep_alive(), "held work keeps the connection");

        tokio::time::advance(IDENTIFY_WAIT / 2).await;
        assert_eq!(next(&mut h), None, "still held inside the bound");

        h.on_behaviour_event(HoldIn::IdentifyReceived);
        assert!(!h.is_holding());
        // A request made after the release but before the held ones
        // drained still comes after them.
        ask(&mut h, Ask::Substream(3));
        assert_eq!(next(&mut h), Some(("substream", 1)));
        assert_eq!(next(&mut h), Some(("substream", 2)));
        assert_eq!(next(&mut h), Some(("substream", 3)));
        assert_eq!(next(&mut h), None);
        assert!(!h.connection_keep_alive(), "nothing held, nothing owed");
    }

    #[tokio::test(start_paused = true)]
    async fn the_bound_releases_with_no_identify() {
        let mut h = CircuitHoldHandler::holding(Scripted::default());
        ask(&mut h, Ask::Substream(1));
        assert_eq!(next(&mut h), None);

        tokio::time::advance(
            IDENTIFY_WAIT
                .checked_sub(Duration::from_millis(1))
                .expect("the bound is longer than a millisecond"),
        )
        .await;
        assert_eq!(next(&mut h), None, "held until the bound itself");
        assert!(h.is_holding());

        tokio::time::advance(Duration::from_millis(1)).await;
        assert_eq!(
            next(&mut h),
            Some(("bound", 0)),
            "the bound is reported to the behaviour, once"
        );
        assert!(!h.is_holding());
        assert_eq!(
            next(&mut h),
            Some(("substream", 1)),
            "released at the bound"
        );
        assert_eq!(next(&mut h), None);
    }

    #[tokio::test(start_paused = true)]
    async fn a_release_by_identify_reports_no_bound() {
        let mut h = CircuitHoldHandler::holding(Scripted::default());
        h.on_behaviour_event(HoldIn::IdentifyReceived);
        tokio::time::advance(IDENTIFY_WAIT * 2).await;
        assert_eq!(next(&mut h), None, "the behaviour released it, and knows");
    }

    #[tokio::test(start_paused = true)]
    async fn once_released_nothing_is_held_and_a_second_release_changes_nothing() {
        let mut h = CircuitHoldHandler::holding(Scripted::default());
        h.on_behaviour_event(HoldIn::IdentifyReceived);
        h.on_behaviour_event(HoldIn::IdentifyReceived);
        assert!(!h.is_holding());
        // A renewal long after, and one past the bound: neither waits.
        ask(&mut h, Ask::Substream(1));
        assert_eq!(next(&mut h), Some(("substream", 1)));
        tokio::time::advance(IDENTIFY_WAIT * 3).await;
        ask(&mut h, Ask::Substream(2));
        assert_eq!(next(&mut h), Some(("substream", 2)));
        h.on_behaviour_event(HoldIn::IdentifyReceived);
        assert_eq!(next(&mut h), None);

        // The bound reached first, then Identify: the same.
        let mut h = CircuitHoldHandler::holding(Scripted::default());
        tokio::time::advance(IDENTIFY_WAIT).await;
        assert_eq!(next(&mut h), Some(("bound", 0)));
        assert_eq!(next(&mut h), None, "the bound is reported once");
        assert!(!h.is_holding());
        h.on_behaviour_event(HoldIn::IdentifyReceived);
        ask(&mut h, Ask::Substream(3));
        assert_eq!(next(&mut h), Some(("substream", 3)));
    }

    // ---- the behaviour side ----

    /// A behaviour whose handler is the scripted one, so the wrapper's
    /// handler choice can be read back.
    struct Inner;

    impl NetworkBehaviour for Inner {
        type ConnectionHandler = dummy::ConnectionHandler;
        type ToSwarm = ();

        fn handle_established_inbound_connection(
            &mut self,
            _: ConnectionId,
            _: PeerId,
            _: &Multiaddr,
            _: &Multiaddr,
        ) -> Result<THandler<Self>, ConnectionDenied> {
            Ok(dummy::ConnectionHandler)
        }

        fn handle_established_outbound_connection(
            &mut self,
            _: ConnectionId,
            _: PeerId,
            _: &Multiaddr,
            _: Endpoint,
            _: PortUse,
        ) -> Result<THandler<Self>, ConnectionDenied> {
            Ok(dummy::ConnectionHandler)
        }

        fn on_swarm_event(&mut self, _: FromSwarm<'_>) {}

        fn on_connection_handler_event(
            &mut self,
            _: PeerId,
            _: ConnectionId,
            _: THandlerOutEvent<Self>,
        ) {
        }

        fn poll(&mut self, _: &mut Context<'_>) -> Poll<ToSwarm<(), THandlerInEvent<Self>>> {
            Poll::Pending
        }
    }

    fn id(n: usize) -> ConnectionId {
        ConnectionId::new_unchecked(n)
    }

    fn direct() -> Multiaddr {
        "/ip4/192.0.2.1/tcp/4001".parse().expect("addr")
    }

    fn circuit() -> Multiaddr {
        format!(
            "/ip4/192.0.2.1/tcp/4001/p2p/{}/p2p-circuit",
            PeerId::random()
        )
        .parse()
        .expect("addr")
    }

    fn outbound(
        b: &mut CircuitHold<Inner>,
        n: usize,
        peer: PeerId,
        addr: &Multiaddr,
    ) -> CircuitHoldHandler<dummy::ConnectionHandler> {
        b.handle_established_outbound_connection(
            id(n),
            peer,
            addr,
            Endpoint::Dialer,
            PortUse::Reuse,
        )
        .expect("the inner behaviour admits")
    }

    /// Every release the behaviour emits now, as (peer, connection).
    fn releases(b: &mut CircuitHold<Inner>) -> Vec<(PeerId, ConnectionId)> {
        let mut out = Vec::new();
        while let Poll::Ready(event) = b.poll(&mut cx()) {
            match event {
                ToSwarm::NotifyHandler {
                    peer_id,
                    handler: NotifyHandler::One(c),
                    event: HoldIn::IdentifyReceived,
                } => out.push((peer_id, c)),
                _ => panic!("the wrapper emits releases and nothing else here"),
            }
        }
        out
    }

    #[tokio::test]
    async fn identify_releases_its_connection_once_and_ignores_the_rest() {
        let mut b = CircuitHold::new(Inner);
        let relay = PeerId::random();
        let held = outbound(&mut b, 1, relay, &direct());
        assert!(held.is_holding(), "a direct connection's handler holds");
        let relayed = b
            .handle_established_inbound_connection(id(2), relay, &circuit(), &direct())
            .expect("admitted");
        assert!(!relayed.is_holding(), "a relayed connection's does not");
        assert_eq!(b.tracked(), 1, "only the holding one is tracked");

        // A connection never built here, and the relayed one: nothing.
        b.identify_received(id(7));
        b.identify_received(id(2));
        assert!(releases(&mut b).is_empty());

        b.identify_received(id(1));
        assert_eq!(releases(&mut b), vec![(relay, id(1))]);
        // A second Identify (a push) on the same connection: nothing.
        b.identify_received(id(1));
        assert!(releases(&mut b).is_empty());
        assert_eq!(b.tracked(), 0);
    }

    #[tokio::test]
    async fn tracked_state_leaves_at_every_exit() {
        let mut b = CircuitHold::new(Inner);
        let peer = PeerId::random();
        for n in 1..=4 {
            let _ = outbound(&mut b, n, peer, &direct());
        }
        assert_eq!(b.tracked(), 4);
        let point = ConnectedPoint::Dialer {
            address: direct(),
            role_override: Endpoint::Dialer,
            port_use: PortUse::Reuse,
        };

        // A close.
        b.on_swarm_event(FromSwarm::ConnectionClosed(ConnectionClosed {
            peer_id: peer,
            connection_id: id(1),
            endpoint: &point,
            cause: None::<&ConnectionError>,
            remaining_established: 3,
        }));
        assert_eq!(b.tracked(), 3);
        // A later behaviour's denial after this one built a handler:
        // reported as a dial or listen failure, never as a close.
        b.on_swarm_event(FromSwarm::DialFailure(DialFailure {
            peer_id: Some(peer),
            error: &DialError::Aborted,
            connection_id: id(2),
        }));
        b.on_swarm_event(FromSwarm::ListenFailure(ListenFailure {
            local_addr: &direct(),
            send_back_addr: &direct(),
            error: &ListenError::Aborted,
            connection_id: id(3),
            peer_id: Some(peer),
        }));
        assert_eq!(b.tracked(), 1);
        // A release queued, then its connection closed before delivery:
        // the release goes with it.
        b.identify_received(id(4));
        assert_eq!(b.tracked(), 1, "the queued release is tracked");
        b.on_swarm_event(FromSwarm::ConnectionClosed(ConnectionClosed {
            peer_id: peer,
            connection_id: id(4),
            endpoint: &point,
            cause: None,
            remaining_established: 0,
        }));
        assert_eq!(b.tracked(), 0);
        assert!(releases(&mut b).is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn the_bound_leaves_the_behaviour_and_a_late_identify_sends_nothing() {
        let mut b = CircuitHold::new(Inner);
        let relay = PeerId::random();
        let mut h = outbound(&mut b, 1, relay, &direct());
        let _other = outbound(&mut b, 2, relay, &direct());
        assert_eq!(b.tracked(), 2);

        // The handler's own report at the bound, carried to the
        // behaviour as the Swarm carries it.
        tokio::time::advance(IDENTIFY_WAIT).await;
        let Poll::Ready(ConnectionHandlerEvent::NotifyBehaviour(event)) = h.poll(&mut cx()) else {
            panic!("the bound is reported");
        };
        b.on_connection_handler_event(relay, id(1), event);
        assert_eq!(b.tracked(), 1, "the released connection leaves");

        // Identify after the bound: no release for a released handler.
        b.identify_received(id(1));
        assert!(releases(&mut b).is_empty());
        // The control: one still holding is released as before.
        b.identify_received(id(2));
        assert_eq!(releases(&mut b), vec![(relay, id(2))]);
        assert_eq!(b.tracked(), 0);
    }
}
