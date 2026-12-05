// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! `AUTONAT.md` §6 and §5 at the behaviour boundary: what the AutoNAT
//! client is allowed to probe, and who gets to say an address is
//! confirmed.
//!
//! # Why a wrapper, and not the manager
//!
//! The pinned client keeps its own candidate set, and it is fed by the
//! Swarm: every `FromSwarm::NewExternalAddrCandidate` reaches every
//! behaviour, and `libp2p-identify` emits one for every address a peer
//! CLAIMS to have observed us on. The client probes from exactly that
//! set -- the "arbitrary remote-supplied addresses" §6 forbids sending
//! to a server -- and `ReachabilityManager` never sees the set at all:
//! it refuses to COUNT a private address after the probe was sent
//! (its module note says "one step later"). Stopping the SEND has to
//! happen where the candidate enters, and that is here: a wrapper that
//! forwards every other event untouched and drops a candidate
//! [`is_probeable_address`] refuses.
//!
//! # Bounded, because the crate's map is not
//!
//! The client's `address_candidates` grows with every distinct address
//! it is told about and never shrinks. Identify reports every changed
//! observed address on a connection, so a remote party -- one lying
//! peer with many claimed observations is enough -- chooses how large
//! that map gets. This wrapper holds two sets, each bounded at
//! [`MAX_TRACKED_CANDIDATES`]: the addresses THIS PROFILE BOUND, which
//! the driver offers through [`ScopedCandidates::offer_listener`], and
//! the addresses PEERS CLAIMED TO OBSERVE, which arrive from the Swarm.
//! Two sets rather than one, because one arrival-ordered set is a
//! quota an authorized peer can spend on this profile's behalf: sixty-
//! four public-looking claims and the listener bound afterwards would
//! have been refused for the process's life. [`candidates`] yields the
//! bound set first, which is the order `ReachabilityManager::
//! set_candidates` was written to receive. A re-report of an address
//! already forwarded passes, because the crate uses it as a score and
//! it costs no entry; a distinct address past a set's bound is refused
//! and counted. The bound set starts over when the driver says the
//! listener set changed.
//!
//! # How long an observed claim lives
//!
//! A claim is LIVE while at least one connection that reported it is
//! open; when the last such connection closes, it ages by the evidence
//! TTL from then, and is forgotten once that TTL has passed with no
//! re-claim and no accepted success for it. The reason is Identify's
//! rhythm: libp2p-identify 0.48.0 emits a candidate once per connection
//! and again only when that connection's observed address CHANGES, so a
//! claim aged from its one emission left the wrapper a TTL in while its
//! connection was still open, and a candidate whose probes kept failing
//! stopped being re-tested at all (SPIKE-004's public-VM run,
//! 2026-12-05). A re-claim refreshes a claim, an accepted success
//! refreshes it ([`ScopedCandidates::touch_observed`]), and a FAILURE
//! REFRESHES NOTHING, open or closed: it is no fresh word that this
//! profile is seen there.
//!
//! Which connection reported which claim is not in the Swarm's candidate
//! event -- `FromSwarm::NewExternalAddrCandidate` carries no connection
//! -- so the driver records it from Identify's own `Received`, which
//! does, through [`identify_candidates`], the crate's emission rule
//! restated: [`ScopedCandidates::hold`] keeps each connection's latest
//! set, which that connection's next report replaces (and may empty),
//! and the Swarm's own `FromSwarm::ConnectionClosed` releases it: no
//! peer's word keeps a hold past its connection's close, or touches
//! another connection's. A holder only ever re-stamps a claim the
//! wrapper already admitted: recording one creates no entry, so it is
//! no door past the scope or the bounds above, and the holders are
//! bounded by the connections the runtime holds open, at most
//! [`MAX_HELD_PER_CONNECTION`] strings each. The re-stamp happens on the
//! tick ([`ScopedCandidates::prune_observed`]), so a claim whose last
//! holder closed ages from the last tick before the close -- at most one
//! tick early. Pinned by
//! `a_held_claim_outlives_the_ttl_and_ages_from_its_last_holders_close`
//! here, and in the driver by
//! `an_observed_claim_that_keeps_failing_is_retested_past_the_ttl_while_its_connection_is_open`
//! and the tests beside it.
//!
//! What this does not recover: a claim REFUSED at the live bound -- the
//! observed set full when it arrived -- is not re-emitted by Identify
//! when a slot frees, since Identify emits only on a change. The
//! connection that made it records a holder for an entry that does not
//! exist, and a holder admits nothing. A profile whose observed set was
//! full when a connection's one claim arrived therefore never probes
//! that address on that connection's word for the connection's life;
//! it is learned only when a connection reports it afresh -- a new
//! connection, or the observed address on an open one changing. And
//! the converse: a peer whose connections stay open keeps the claims
//! they reported live, so the quota it spent is spent until it
//! disconnects (the bound listeners keep their own set either way).
//!
//! AND A LIFETIME CEILING BESIDE THE LIVE ONE, because the crate's own
//! map cannot shrink: every distinct address ever forwarded is a
//! permanent entry there, and an authorized peer that kept claiming
//! fresh addresses would have grown it by sixty-four per TTL for the
//! life of the process -- probe amplification as much as memory, since
//! an entry that ended `Untested` stays in the crate's sweep. At most
//! [`MAX_OBSERVED_EVER`] distinct observed addresses are forwarded over
//! the process's life, four times the live set; past that, every new
//! claim is refused and counted, and the profile learns no observed
//! address it has not already seen until it restarts. That is a
//! ceiling one trusted peer can reach, chosen over unbounded growth
//! the same peer could drive forever; a listener this profile binds is
//! not subject to it, so a NAT'd profile whose public address changes
//! after the ceiling is reached is the case this loses, and it is
//! stated here rather than implied. An earlier version had the per-TTL
//! growth and called it bounded. Review finding on PR #89, round 4.
//!
//! [`candidates`]: ScopedCandidates::candidates
//!
//! # The crate's own confirmation is not §5's
//!
//! On one server's success the client pushes
//! `ToSwarm::ExternalAddrConfirmed`, and the Swarm then advertises the
//! address through Identify. `AUTONAT.md` §5 confirms nothing on one
//! observer: `verified_public` needs the configured number of DISTINCT
//! servers, and it is the manager's verdict that adds the external
//! address and withdraws it when the evidence lapses (ADR-0051 names
//! the withdrawal as the adapter's, since the crate never emits
//! `ExternalAddrExpired`). So the confirmation is swallowed here and
//! counted; the runtime adds and removes external addresses from the
//! verdict alone. Pinned by `the_crates_own_confirmation_never_reaches_the_swarm`.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::task::{Context, Poll};

use interweave_transport_runtime::reachability::{MAX_TRACKED_CANDIDATES, is_probeable_address};

/// Most distinct OBSERVED addresses ever forwarded to the client over
/// the process's life: four live sets' worth. See the module note.
pub const MAX_OBSERVED_EVER: usize = 4 * MAX_TRACKED_CANDIDATES;

/// Most claim strings held for one open connection: Identify emits one
/// per compatible listen address, and more than the live set's worth
/// could never all be live. See the module note.
pub const MAX_HELD_PER_CONNECTION: usize = MAX_TRACKED_CANDIDATES;
use libp2p::Multiaddr;
use libp2p::PeerId;
use libp2p::core::Endpoint;
use libp2p::core::transport::PortUse;
use libp2p::multiaddr::Protocol;
use libp2p::swarm::{
    ConnectionDenied, ConnectionId, FromSwarm, NetworkBehaviour, NewExternalAddrCandidate,
    THandler, THandlerInEvent, THandlerOutEvent, ToSwarm,
};

/// A behaviour whose external-address candidates are scoped by
/// `AUTONAT.md` §6 and whose confirmations are the manager's to make.
///
/// Transparent in every other respect: every method forwards, and the
/// inner behaviour decides everything else it decided before.
pub struct ScopedCandidates<B> {
    inner: B,
    /// Addresses this profile bound, offered by the driver. Bounded at
    /// [`MAX_TRACKED_CANDIDATES`]; see the module note.
    listeners: BTreeSet<String>,
    /// Addresses peers claimed to observe, from the Swarm, with the
    /// clock reading at which each was last claimed or held. Bounded
    /// separately at [`MAX_TRACKED_CANDIDATES`] and pruned by age once
    /// no open connection holds it.
    observed: BTreeMap<String, u64>,
    /// For each open connection Identify has reported on, the claims it
    /// reported last -- what keeps them live. Bounded by the connections
    /// the runtime holds open and [`MAX_HELD_PER_CONNECTION`] each; an
    /// entry leaves at the Swarm's `ConnectionClosed`.
    holders: HashMap<ConnectionId, Vec<String>>,
    /// Every distinct observed address ever forwarded -- the set of
    /// entries the crate's map holds on this profile's account. Bounded
    /// at [`MAX_OBSERVED_EVER`] by construction and never shrunk; an
    /// address in it is re-forwarded freely, since the crate already
    /// holds it and a re-claim costs it nothing.
    observed_ever: BTreeSet<String>,
    /// The runtime's clock as of the last tick; a claim arriving between
    /// ticks is stamped with it, at most a tick stale.
    clock_ms: u64,
    rejected: usize,
    truncated: usize,
    suppressed_confirmations: usize,
}

impl<B> ScopedCandidates<B> {
    /// Wrap `inner`.
    pub fn new(inner: B) -> Self {
        Self {
            inner,
            listeners: BTreeSet::new(),
            observed: BTreeMap::new(),
            holders: HashMap::new(),
            observed_ever: BTreeSet::new(),
            clock_ms: 0,
            rejected: 0,
            truncated: 0,
            suppressed_confirmations: 0,
        }
    }

    /// The listener set changed: forget the bound addresses, so what
    /// this profile now binds is offered afresh. The counters survive;
    /// they are the process's.
    pub fn reset_listeners(&mut self) {
        self.listeners.clear();
    }

    /// Refresh an observed claim's stamp -- the driver's answer to an
    /// accepted success for it, since a server that keeps confirming an
    /// address is as fresh a word as a peer re-claiming it. A bound
    /// address needs none; an unknown one is left unknown.
    pub fn touch_observed(&mut self, address: &str, now_ms: u64) {
        if let Some(seen) = self.observed.get_mut(address) {
            *seen = now_ms;
        }
    }

    /// Record the claims an open `connection` reported in its latest
    /// Identify exchange, replacing what it held before: the driver
    /// calls this from Identify's `Received`, with
    /// [`identify_candidates`]'s set. Only probeable strings are kept,
    /// at most [`MAX_HELD_PER_CONNECTION`]; nothing is admitted here --
    /// a held string keeps alive only a claim the scope already
    /// forwarded (the module note).
    pub fn hold(&mut self, connection: ConnectionId, claimed: impl IntoIterator<Item = Multiaddr>) {
        let mut held: Vec<String> = Vec::new();
        for addr in claimed {
            let text = addr.to_string();
            if !is_probeable_address(&text) || held.contains(&text) {
                continue;
            }
            if held.len() >= MAX_HELD_PER_CONNECTION {
                break;
            }
            held.push(text);
        }
        if held.is_empty() {
            self.holders.remove(&connection);
        } else {
            self.holders.insert(connection, held);
        }
    }

    /// How many connections hold a claim right now.
    #[must_use]
    pub fn holding_connections(&self) -> usize {
        self.holders.len()
    }

    /// Advance the clock, re-stamp every observed claim an open
    /// connection holds, and forget every other one last claimed more
    /// than `ttl_ms` ago; the driver calls this on its tick. Because the
    /// re-stamp is here, a claim whose last holder closed between ticks
    /// ages from the tick before the close: at most one tick early,
    /// pinned by `a_held_claim_outlives_the_ttl_and_ages_from_its_last_holders_close`.
    pub fn prune_observed(&mut self, now_ms: u64, ttl_ms: u64) {
        self.clock_ms = now_ms;
        for held in self.holders.values().flatten() {
            if let Some(seen) = self.observed.get_mut(held) {
                *seen = now_ms;
            }
        }
        self.observed
            .retain(|_, seen| seen.saturating_add(ttl_ms) > now_ms);
    }

    /// The wrapped behaviour, for the composed behaviour's own use.
    pub fn inner_mut(&mut self) -> &mut B {
        &mut self.inner
    }

    /// The probeable candidates the inner behaviour has been told
    /// about this epoch, bound addresses first, then observed ones --
    /// the set and the order the manager counts.
    pub fn candidates(&self) -> impl Iterator<Item = &str> {
        self.listeners
            .iter()
            .chain(
                self.observed
                    .keys()
                    .filter(|a| !self.listeners.contains(*a)),
            )
            .map(String::as_str)
    }

    /// Candidates dropped because [`is_probeable_address`] said no.
    #[must_use]
    pub const fn rejected(&self) -> usize {
        self.rejected
    }

    /// Probeable, distinct candidates dropped because the bound was
    /// already full.
    #[must_use]
    pub const fn truncated(&self) -> usize {
        self.truncated
    }

    /// Confirmations the crate emitted and this wrapper swallowed.
    #[must_use]
    pub const fn suppressed_confirmations(&self) -> usize {
        self.suppressed_confirmations
    }

    /// Whether `addr` may reach the inner behaviour as an observed
    /// candidate, recording it if so.
    fn admit_candidate(&mut self, addr: &Multiaddr) -> bool {
        let text = addr.to_string();
        if !is_probeable_address(&text) {
            self.rejected += 1;
            return false;
        }
        if self.listeners.contains(&text) {
            return true;
        }
        if let Some(seen) = self.observed.get_mut(&text) {
            *seen = self.clock_ms;
            return true;
        }
        if self.observed.len() >= MAX_TRACKED_CANDIDATES {
            self.truncated += 1;
            return false;
        }
        if !self.observed_ever.contains(&text) {
            if self.observed_ever.len() >= MAX_OBSERVED_EVER {
                self.truncated += 1;
                return false;
            }
            self.observed_ever.insert(text.clone());
        }
        self.observed.insert(text, self.clock_ms);
        true
    }
}

impl<B: NetworkBehaviour> ScopedCandidates<B> {
    /// Offer an address THIS PROFILE BOUND as a candidate, through the
    /// same door the Swarm's observed candidates use and under the
    /// same rule, but against the listener set's own bound -- so a
    /// peer's claims cannot crowd out what this profile knows it
    /// listens on. Returns whether the client was told.
    pub fn offer_listener(&mut self, addr: &Multiaddr) -> bool {
        let text = addr.to_string();
        if !is_probeable_address(&text) {
            self.rejected += 1;
            return false;
        }
        if !self.listeners.contains(&text) {
            if self.listeners.len() >= MAX_TRACKED_CANDIDATES {
                self.truncated += 1;
                return false;
            }
            self.listeners.insert(text);
        }
        self.inner
            .on_swarm_event(FromSwarm::NewExternalAddrCandidate(
                NewExternalAddrCandidate { addr },
            ));
        true
    }
}

impl<B: NetworkBehaviour> NetworkBehaviour for ScopedCandidates<B> {
    type ConnectionHandler = B::ConnectionHandler;
    type ToSwarm = B::ToSwarm;

    fn handle_established_inbound_connection(
        &mut self,
        id: ConnectionId,
        peer: PeerId,
        local: &Multiaddr,
        remote: &Multiaddr,
    ) -> Result<THandler<Self>, ConnectionDenied> {
        self.inner
            .handle_established_inbound_connection(id, peer, local, remote)
    }

    fn handle_established_outbound_connection(
        &mut self,
        id: ConnectionId,
        peer: PeerId,
        addr: &Multiaddr,
        role: Endpoint,
        port: PortUse,
    ) -> Result<THandler<Self>, ConnectionDenied> {
        self.inner
            .handle_established_outbound_connection(id, peer, addr, role, port)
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

    /// A candidate outside §6's scope, or past the bound, stops here; a
    /// closed connection stops holding its claims.
    fn on_swarm_event(&mut self, event: FromSwarm<'_>) {
        match &event {
            FromSwarm::NewExternalAddrCandidate(NewExternalAddrCandidate { addr }) => {
                if !self.admit_candidate(addr) {
                    return;
                }
            }
            FromSwarm::ConnectionClosed(closed) => {
                self.holders.remove(&closed.connection_id);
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
        self.inner.on_connection_handler_event(peer, id, event);
    }

    /// The crate's confirmation is swallowed; everything else passes.
    fn poll(
        &mut self,
        cx: &mut Context<'_>,
    ) -> Poll<ToSwarm<Self::ToSwarm, THandlerInEvent<Self>>> {
        loop {
            match self.inner.poll(cx) {
                Poll::Ready(ToSwarm::ExternalAddrConfirmed(_)) => {
                    self.suppressed_confirmations += 1;
                }
                other => return other,
            }
        }
    }
}

/// The candidates libp2p-identify 0.48.0 emits for an `observed`
/// address, given the listen addresses it was told: the crate's
/// `emit_new_external_addr_candidate_event`, restated so the driver can
/// attribute each claim to the connection whose `Received` carried it
/// (the Swarm's candidate event names none). If the observed port is a
/// listening port, the observed address itself; else the observed IP
/// translated onto every TCP-or-QUIC-compatible listen address, sorted
/// and deduplicated; and the observed address itself if that is empty.
///
/// One case is deliberately wider than the crate: it emits nothing for a
/// port-matching address it already holds as external, and this returns
/// it anyway -- holding it can only keep alive a claim the scope already
/// admitted, on the word of the connection that observed it. Pinned
/// against the crate's real emission over real sockets by
/// `the_holder_set_is_what_identify_emits_for_the_connection`.
pub fn identify_candidates<'a>(
    observed: &Multiaddr,
    listen: impl IntoIterator<Item = &'a Multiaddr>,
) -> Vec<Multiaddr> {
    let listen: Vec<&Multiaddr> = listen.into_iter().collect();
    let observed_port = port_of(observed);
    if observed_port.is_some() && listen.iter().any(|l| port_of(l) == observed_port) {
        return vec![observed.clone()];
    }
    let mut translated: Vec<Multiaddr> = listen
        .iter()
        .filter(|server| {
            (is_tcp_addr(server) && is_tcp_addr(observed))
                || (is_quic_addr(server, true) && is_quic_addr(observed, true))
                || (is_quic_addr(server, false) && is_quic_addr(observed, false))
        })
        .filter_map(|server| libp2p::swarm::_address_translation(server, observed))
        .collect();
    translated.sort_unstable();
    translated.dedup();
    if translated.is_empty() {
        vec![observed.clone()]
    } else {
        translated
    }
}

/// The first TCP or UDP port in `addr`, as the crate's `extract_port`.
fn port_of(addr: &Multiaddr) -> Option<Protocol<'_>> {
    addr.iter()
        .find(|p| matches!(p, Protocol::Tcp(_) | Protocol::Udp(_)))
}

/// Whether `p` is an IP or DNS host, as the crate's address tests ask.
const fn is_host(p: &Protocol<'_>) -> bool {
    matches!(
        p,
        Protocol::Ip4(_)
            | Protocol::Ip6(_)
            | Protocol::Dns(_)
            | Protocol::Dns4(_)
            | Protocol::Dns6(_)
    )
}

/// The crate's `is_tcp_addr`: a host, then TCP.
fn is_tcp_addr(addr: &Multiaddr) -> bool {
    let mut iter = addr.iter();
    iter.next().is_some_and(|p| is_host(&p)) && matches!(iter.next(), Some(Protocol::Tcp(_)))
}

/// The crate's `is_quic_addr`: a host, UDP, QUIC of the version asked,
/// then at most a `/p2p`.
fn is_quic_addr(addr: &Multiaddr, v1: bool) -> bool {
    let mut iter = addr.iter();
    let (Some(first), Some(second), Some(third)) = (iter.next(), iter.next(), iter.next()) else {
        return false;
    };
    let fourth = iter.next();
    let fifth = iter.next();
    is_host(&first)
        && matches!(second, Protocol::Udp(_))
        && if v1 {
            matches!(third, Protocol::QuicV1)
        } else {
            matches!(third, Protocol::Quic)
        }
        && matches!(fourth, Some(Protocol::P2p(_)) | None)
        && fifth.is_none()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::panic)]

    use super::*;
    use libp2p::autonat::v2::client::Behaviour as Client;
    use libp2p::swarm::dummy;
    use std::collections::VecDeque;

    fn candidate(addr: &Multiaddr) -> FromSwarm<'_> {
        FromSwarm::NewExternalAddrCandidate(NewExternalAddrCandidate { addr })
    }

    /// Whether the real client was told about `addr`: `validate_addr`
    /// moves a KNOWN candidate to `Received`, after which `retest` --
    /// the vendored patch -- answers `true`; an unknown address stays
    /// unknown and `retest` answers `false`.
    fn client_knows(client: &mut Client, addr: &Multiaddr) -> bool {
        client.validate_addr(addr);
        client.retest(addr)
    }

    #[test]
    fn a_private_relayed_or_non_literal_candidate_never_reaches_the_client() {
        let mut scoped = ScopedCandidates::new(Client::default());
        // A public literal -- not a documentation range, which the rule
        // refuses: an earlier draft used 203.0.113.9 as the control and
        // the wrapper correctly refused its own control.
        let public: Multiaddr = "/ip4/8.8.8.8/tcp/4001".parse().expect("a literal");
        let refused: [Multiaddr; 4] = [
            "/ip4/10.0.0.1/tcp/4001".parse().expect("a literal"),
            "/ip6/fe80::1/tcp/4001".parse().expect("a literal"),
            "/ip4/8.8.8.8/tcp/4001/p2p/12D3KooWDpJ7As7BWAwRMfu1VU2WCqNjvq387JEYKDBj4kx6nXTN/p2p-circuit"
                .parse()
                .expect("a literal"),
            "/dns4/example.invalid/tcp/4001".parse().expect("a literal"),
        ];
        // The CONTROL, first: a public literal is forwarded and the
        // client knows it, so the refusals below are refusals and not a
        // wrapper that forwards nothing.
        scoped.on_swarm_event(candidate(&public));
        assert!(client_knows(scoped.inner_mut(), &public));
        for addr in &refused {
            scoped.on_swarm_event(candidate(addr));
            assert!(
                !client_knows(scoped.inner_mut(), addr),
                "{addr} must not reach the client"
            );
        }
        assert_eq!(scoped.rejected(), refused.len());
        assert_eq!(scoped.truncated(), 0);
        assert_eq!(
            scoped.candidates().collect::<Vec<_>>(),
            [public.to_string()]
        );
    }

    #[test]
    fn a_full_observed_set_cannot_crowd_out_a_bound_listener_and_claims_age_out() {
        let mut scoped = ScopedCandidates::new(Client::default());
        // A peer fills the observed quota with public-looking claims.
        let claimed: Vec<Multiaddr> = (1..=MAX_TRACKED_CANDIDATES)
            .map(|i| {
                format!("/ip4/1.0.{}.{}/tcp/4001", i / 250, 1 + i % 250)
                    .parse()
                    .expect("a literal")
            })
            .collect();
        for addr in &claimed {
            scoped.on_swarm_event(candidate(addr));
        }
        assert_eq!(scoped.truncated(), 0);
        // A listener bound AFTER the fill is still forwarded: its own
        // quota, not the peers'.
        let bound: Multiaddr = "/ip4/8.8.8.8/tcp/4001".parse().expect("a literal");
        assert!(scoped.offer_listener(&bound));
        assert!(client_knows(scoped.inner_mut(), &bound));
        // And it comes FIRST in the order the manager receives.
        assert_eq!(scoped.candidates().next(), Some(bound.to_string().as_str()));
        assert_eq!(scoped.candidates().count(), MAX_TRACKED_CANDIDATES + 1);
        // One more observed claim is refused and counted.
        let extra: Multiaddr = "/ip4/9.9.9.9/tcp/4001".parse().expect("a literal");
        scoped.on_swarm_event(candidate(&extra));
        assert!(!client_knows(scoped.inner_mut(), &extra));
        assert_eq!(scoped.truncated(), 1);
        // A listener reset forgets the bound set only.
        scoped.reset_listeners();
        assert_eq!(scoped.candidates().count(), MAX_TRACKED_CANDIDATES);
        // The claims age out: a prune past the TTL frees the quota,
        // and the refused claim now passes. A re-claim first refreshes
        // one entry, which survives the prune -- the control that the
        // prune is by age and not a reset.
        scoped.prune_observed(1_000, 10_000);
        scoped.on_swarm_event(candidate(&claimed[0]));
        // The others were stamped at clock 0 and expire at 10_000; the
        // refreshed one at 1_000 expires at 11_000, so at 10_999 it is
        // the only survivor -- and at 11_000 it is gone too.
        scoped.prune_observed(10_999, 10_000);
        assert_eq!(
            scoped.candidates().collect::<Vec<_>>(),
            [claimed[0].to_string()]
        );
        scoped.prune_observed(11_000, 10_000);
        assert_eq!(scoped.candidates().count(), 0);
        scoped.on_swarm_event(candidate(&extra));
        assert!(client_knows(scoped.inner_mut(), &extra));
        assert_eq!(scoped.truncated(), 1, "the counter is the process's");
        // A private listener is refused like any other candidate.
        let private: Multiaddr = "/ip4/127.0.0.1/tcp/4001".parse().expect("a literal");
        assert!(!scoped.offer_listener(&private));
        assert!(!client_knows(scoped.inner_mut(), &private));
    }

    #[test]
    fn distinct_observed_claims_stop_being_forwarded_at_the_lifetime_ceiling() {
        let mut scoped = ScopedCandidates::new(Client::default());
        let claim = |i: usize| -> Multiaddr {
            format!(
                "/ip4/{}.{}.{}.{}/tcp/4001",
                1 + i / 65536,
                (i / 256) % 256,
                i % 256,
                7
            )
            .parse()
            .expect("a literal")
        };
        // Four TTLs of a peer claiming a fresh set each time: every
        // claim forwarded, the live set freed by the prune between.
        let mut i = 0;
        for round in 0..4 {
            for _ in 0..MAX_TRACKED_CANDIDATES {
                let addr = claim(i);
                scoped.on_swarm_event(candidate(&addr));
                assert!(
                    client_knows(scoped.inner_mut(), &addr),
                    "round {round}, claim {i}"
                );
                i += 1;
            }
            scoped.prune_observed(
                (u64::try_from(round).expect("non-negative") + 1) * 1_000,
                1_000,
            );
        }
        assert_eq!(scoped.truncated(), 0);
        assert_eq!(scoped.candidates().count(), 0, "the live set was freed");
        // The next distinct claim is refused for the process's life
        // even with the live set empty; a listener is not.
        let extra = claim(i);
        scoped.on_swarm_event(candidate(&extra));
        assert!(!client_knows(scoped.inner_mut(), &extra));
        assert_eq!(scoped.truncated(), 1);
        let bound: Multiaddr = "/ip4/8.8.8.8/tcp/4001".parse().expect("a literal");
        assert!(scoped.offer_listener(&bound));
        // And a claim the crate already holds still passes, back into
        // the live set: it costs the crate nothing.
        scoped.on_swarm_event(candidate(&claim(0)));
        assert_eq!(scoped.truncated(), 1);
        assert!(client_knows(scoped.inner_mut(), &claim(0)));
        assert_eq!(
            scoped.candidates().count(),
            2,
            "the listener and the re-claim"
        );
    }

    #[test]
    fn the_bound_set_has_its_own_ceiling_too() {
        let mut scoped = ScopedCandidates::new(Client::default());
        let bound: Vec<Multiaddr> = (1..=MAX_TRACKED_CANDIDATES + 1)
            .map(|i| {
                format!("/ip4/8.8.{}.{}/tcp/4001", i / 250, 1 + i % 250)
                    .parse()
                    .expect("a literal")
            })
            .collect();
        for addr in &bound[..MAX_TRACKED_CANDIDATES] {
            assert!(scoped.offer_listener(addr));
        }
        let extra = &bound[MAX_TRACKED_CANDIDATES];
        assert!(!scoped.offer_listener(extra));
        assert!(!client_knows(scoped.inner_mut(), extra));
        assert_eq!(scoped.truncated(), 1);
        // A re-offer of a bound address passes and costs nothing.
        assert!(scoped.offer_listener(&bound[0]));
        assert_eq!(scoped.candidates().count(), MAX_TRACKED_CANDIDATES);
    }

    #[test]
    fn the_forwarded_set_is_bounded_and_a_repeat_costs_no_entry() {
        let mut scoped = ScopedCandidates::new(Client::default());
        // 1.0.0.1 .. 1.0.0.N are public; one past the bound is refused.
        let addrs: Vec<Multiaddr> = (1..=MAX_TRACKED_CANDIDATES + 1)
            .map(|i| {
                format!("/ip4/1.0.{}.{}/tcp/4001", i / 250, 1 + i % 250)
                    .parse()
                    .expect("a literal")
            })
            .collect();
        for addr in &addrs[..MAX_TRACKED_CANDIDATES] {
            scoped.on_swarm_event(candidate(addr));
        }
        assert_eq!(scoped.candidates().count(), MAX_TRACKED_CANDIDATES);
        // A repeat of a forwarded address passes (the crate scores it)
        // and takes no entry.
        scoped.on_swarm_event(candidate(&addrs[0]));
        assert_eq!(scoped.candidates().count(), MAX_TRACKED_CANDIDATES);
        assert_eq!(scoped.truncated(), 0);
        // One more distinct address is refused and the client never
        // learns it.
        let extra = &addrs[MAX_TRACKED_CANDIDATES];
        scoped.on_swarm_event(candidate(extra));
        assert!(!client_knows(scoped.inner_mut(), extra));
        assert_eq!(scoped.truncated(), 1);
        assert_eq!(scoped.rejected(), 0);
        // And the control: the last one INSIDE the bound is known.
        assert!(client_knows(
            scoped.inner_mut(),
            &addrs[MAX_TRACKED_CANDIDATES - 1]
        ));
    }

    fn endpoint() -> libp2p::core::ConnectedPoint {
        libp2p::core::ConnectedPoint::Dialer {
            address: "/ip4/9.9.9.9/tcp/4001".parse().expect("a literal"),
            role_override: Endpoint::Dialer,
            port_use: PortUse::New,
        }
    }

    /// The Swarm's own establishment event for `connection`, as it
    /// reaches every behaviour -- the crate requires it before a close.
    fn establish(scoped: &mut ScopedCandidates<Client>, connection: ConnectionId) {
        let endpoint = endpoint();
        scoped.on_swarm_event(FromSwarm::ConnectionEstablished(
            libp2p::swarm::behaviour::ConnectionEstablished {
                peer_id: PeerId::random(),
                connection_id: connection,
                endpoint: &endpoint,
                failed_addresses: &[],
                other_established: 0,
            },
        ));
    }

    /// The Swarm's own close event for `connection`, as it reaches every
    /// behaviour.
    fn close(scoped: &mut ScopedCandidates<Client>, connection: ConnectionId) {
        let endpoint = endpoint();
        scoped.on_swarm_event(FromSwarm::ConnectionClosed(
            libp2p::swarm::ConnectionClosed {
                peer_id: PeerId::random(),
                connection_id: connection,
                endpoint: &endpoint,
                cause: None,
                remaining_established: 0,
            },
        ));
    }

    /// The life rule at the scope: a claim two open connections hold
    /// survives any number of TTLs, survives the first close, and ages
    /// from the tick before the second close -- present one millisecond
    /// short of a TTL after that tick, gone at it. An unheld claim made
    /// at the same moment is the control, gone at its first TTL.
    #[test]
    fn a_held_claim_outlives_the_ttl_and_ages_from_its_last_holders_close() {
        let ttl = 10_000;
        let mut scoped = ScopedCandidates::new(Client::default());
        let held: Multiaddr = "/ip4/1.1.1.1/tcp/4001".parse().expect("a literal");
        let unheld: Multiaddr = "/ip4/1.0.0.9/tcp/4001".parse().expect("a literal");
        scoped.on_swarm_event(candidate(&held));
        scoped.on_swarm_event(candidate(&unheld));
        let (c1, c2) = (
            ConnectionId::new_unchecked(1),
            ConnectionId::new_unchecked(2),
        );
        establish(&mut scoped, c1);
        establish(&mut scoped, c2);
        scoped.hold(c1, [held.clone()]);
        scoped.hold(c2, [held.clone()]);
        assert_eq!(scoped.holding_connections(), 2);
        scoped.prune_observed(ttl, ttl);
        assert_eq!(
            scoped.candidates().collect::<Vec<_>>(),
            [held.to_string()],
            "the control aged out at its TTL; the held claim did not"
        );
        scoped.prune_observed(3 * ttl, ttl);
        close(&mut scoped, c1);
        assert_eq!(scoped.holding_connections(), 1);
        scoped.prune_observed(5 * ttl, ttl);
        assert_eq!(scoped.candidates().count(), 1, "one holder is enough");
        // The last tick before the second close is 5 * ttl.
        close(&mut scoped, c2);
        assert_eq!(scoped.holding_connections(), 0);
        scoped.prune_observed(6 * ttl - 1, ttl);
        assert_eq!(scoped.candidates().count(), 1, "a TTL from that tick");
        scoped.prune_observed(6 * ttl, ttl);
        assert_eq!(scoped.candidates().count(), 0, "and gone at it");
    }

    /// A report shortens only its own connection's hold: when one of two
    /// holders reports another address, the other still keeps the claim
    /// alive past a TTL; when that one's next report has nothing
    /// probeable, the first still holds its new address and the claim is
    /// no longer held, ageing from the last tick that held it.
    /// `AUTONAT.md` section 6 states it: a peer's word never touches
    /// another connection's hold.
    #[test]
    fn a_report_shortens_only_its_own_connections_hold() {
        let ttl = 10_000;
        let mut scoped = ScopedCandidates::new(Client::default());
        let held: Multiaddr = "/ip4/1.1.1.1/tcp/4001".parse().expect("a literal");
        let other: Multiaddr = "/ip4/1.0.0.7/tcp/4001".parse().expect("a literal");
        let private: Multiaddr = "/ip4/10.0.0.1/tcp/4001".parse().expect("a literal");
        scoped.on_swarm_event(candidate(&held));
        let (c1, c2) = (
            ConnectionId::new_unchecked(1),
            ConnectionId::new_unchecked(2),
        );
        establish(&mut scoped, c1);
        establish(&mut scoped, c2);
        scoped.hold(c1, [held.clone()]);
        scoped.hold(c2, [held.clone()]);
        scoped.hold(c1, [other]);
        assert_eq!(
            scoped.holding_connections(),
            2,
            "c1's report replaced c1's alone"
        );
        scoped.prune_observed(3 * ttl, ttl);
        assert_eq!(
            scoped.candidates().collect::<Vec<_>>(),
            [held.to_string()],
            "c2 still holds it"
        );
        scoped.hold(c2, [private]);
        assert_eq!(
            scoped.holding_connections(),
            1,
            "c2's report emptied c2's alone"
        );
        scoped.prune_observed(4 * ttl - 1, ttl);
        assert_eq!(
            scoped.candidates().count(),
            1,
            "a TTL from the last held tick"
        );
        scoped.prune_observed(4 * ttl, ttl);
        assert_eq!(
            scoped.candidates().count(),
            0,
            "replaced, so no longer held"
        );
    }

    /// A holder admits nothing: a claim refused at the live bound stays
    /// refused while a connected reporter holds it, a held address no
    /// candidate event ever named is never a candidate, the bound
    /// listener still comes first past the full set, and one connection
    /// holds at most `MAX_HELD_PER_CONNECTION` strings.
    #[test]
    fn a_holder_admits_nothing_and_a_connected_reporter_stays_inside_the_live_bound() {
        let ttl = 10_000;
        let mut scoped = ScopedCandidates::new(Client::default());
        let claimed: Vec<Multiaddr> = (1..=MAX_TRACKED_CANDIDATES + 1)
            .map(|i| {
                format!("/ip4/1.0.{}.{}/tcp/4001", i / 250, 1 + i % 250)
                    .parse()
                    .expect("a literal")
            })
            .collect();
        for addr in &claimed {
            scoped.on_swarm_event(candidate(addr));
        }
        let extra = &claimed[MAX_TRACKED_CANDIDATES];
        assert_eq!(scoped.truncated(), 1);
        let never: Multiaddr = "/ip4/9.9.9.9/tcp/4001".parse().expect("a literal");
        let reporter = ConnectionId::new_unchecked(1);
        scoped.hold(
            reporter,
            claimed
                .iter()
                .cloned()
                .chain(std::iter::once(never.clone())),
        );
        let bound: Multiaddr = "/ip4/8.8.8.8/tcp/4001".parse().expect("a literal");
        for round in 1..=4 {
            scoped.prune_observed(round * ttl, ttl);
            assert!(scoped.offer_listener(&bound));
            assert_eq!(scoped.candidates().next(), Some(bound.to_string().as_str()));
            assert_eq!(scoped.candidates().count(), MAX_TRACKED_CANDIDATES + 1);
            let listed: Vec<&str> = scoped.candidates().collect();
            assert!(!listed.contains(&extra.to_string().as_str()));
            assert!(!listed.contains(&never.to_string().as_str()));
        }
        assert!(!client_knows(scoped.inner_mut(), extra));
        assert!(!client_knows(scoped.inner_mut(), &never));
        // The per-connection cap: a set whose one real claim sits past
        // MAX_HELD_PER_CONNECTION other strings keeps nothing alive.
        let mut scoped = ScopedCandidates::new(Client::default());
        let real: Multiaddr = "/ip4/1.1.1.1/tcp/4001".parse().expect("a literal");
        scoped.on_swarm_event(candidate(&real));
        let padding = (1..=MAX_HELD_PER_CONNECTION).map(|i| {
            format!("/ip4/2.0.{}.{}/tcp/4001", i / 250, 1 + i % 250)
                .parse::<Multiaddr>()
                .expect("a literal")
        });
        scoped.hold(reporter, padding.chain(std::iter::once(real.clone())));
        scoped.prune_observed(ttl, ttl);
        assert_eq!(scoped.candidates().count(), 0, "held past the cap");
        // The control: the same claim held within the cap lives.
        scoped.on_swarm_event(candidate(&real));
        scoped.hold(reporter, [real.clone()]);
        scoped.prune_observed(3 * ttl, ttl);
        assert_eq!(scoped.candidates().collect::<Vec<_>>(), [real.to_string()]);
        // Only probeable strings are held: a set of none holds nothing,
        // and replaces what the connection held before.
        assert_eq!(scoped.holding_connections(), 1);
        scoped.hold(
            reporter,
            ["/ip4/10.0.0.1/tcp/4001"
                .parse::<Multiaddr>()
                .expect("a literal")],
        );
        assert_eq!(scoped.holding_connections(), 0);
    }

    type IdentifySwarm = libp2p::Swarm<libp2p::identify::Behaviour>;

    fn identify_swarm() -> IdentifySwarm {
        libp2p::SwarmBuilder::with_new_identity()
            .with_tokio()
            .with_tcp(
                libp2p::tcp::Config::default(),
                libp2p::noise::Config::new,
                libp2p::yamux::Config::default,
            )
            .expect("tcp")
            .with_behaviour(|key| {
                libp2p::identify::Behaviour::new(libp2p::identify::Config::new(
                    "/interweave-test/1".to_owned(),
                    key.public(),
                ))
            })
            .expect("behaviour")
            .with_swarm_config(|c| {
                c.with_idle_connection_timeout(std::time::Duration::from_secs(60))
            })
            .build()
    }

    async fn listen(swarm: &mut IdentifySwarm, n: usize) -> Vec<Multiaddr> {
        use futures::StreamExt as _;
        for _ in 0..n {
            swarm
                .listen_on("/ip4/127.0.0.1/tcp/0".parse().expect("a literal"))
                .expect("listen");
        }
        let mut bound = Vec::new();
        while bound.len() < n {
            if let libp2p::swarm::SwarmEvent::NewListenAddr { address, .. } =
                swarm.select_next_some().await
            {
                bound.push(address);
            }
        }
        bound
    }

    /// What one swarm saw: every observed address Identify received, and
    /// every candidate the crate emitted.
    #[derive(Default)]
    struct Seen {
        observed: Vec<Multiaddr>,
        emitted: BTreeSet<String>,
    }

    fn note(seen: &mut Seen, event: libp2p::swarm::SwarmEvent<libp2p::identify::Event>) {
        match event {
            libp2p::swarm::SwarmEvent::Behaviour(libp2p::identify::Event::Received {
                info,
                ..
            }) => seen.observed.push(info.observed_addr),
            libp2p::swarm::SwarmEvent::NewExternalAddrCandidate { address } => {
                seen.emitted.insert(address.to_string());
            }
            _ => {}
        }
    }

    fn restated(seen: &Seen, listen: &[Multiaddr]) -> BTreeSet<String> {
        seen.observed
            .iter()
            .flat_map(|o| identify_candidates(o, listen))
            .map(|a| a.to_string())
            .collect()
    }

    /// The attribution's premise, against the real crate over real
    /// sockets: what `identify_candidates` computes from a `Received`'s
    /// observed address and the listen set is exactly what
    /// libp2p-identify emits as candidates. Three shapes: `a`, listening
    /// on two ports, dials out on a NEW ephemeral port, so its candidates
    /// are the observed IP translated onto both listen ports (SPIKE-004's
    /// shape); `b`, listening on two ports, is observed on one of them,
    /// so its candidate is the observation itself and not also its IP
    /// translated onto the other port -- with one listen port the two
    /// rules give the same string and the port match would go untested
    /// (review of #843, F2); `c` listens on nothing, so translation is
    /// empty and the raw observation is emitted.
    #[tokio::test]
    async fn the_holder_set_is_what_identify_emits_for_the_connection() {
        use futures::StreamExt as _;
        let (mut a, mut b, mut c) = (identify_swarm(), identify_swarm(), identify_swarm());
        let a_listen = listen(&mut a, 2).await;
        let b_listen = listen(&mut b, 2).await;
        a.dial(
            libp2p::swarm::dial_opts::DialOpts::unknown_peer_id()
                .address(b_listen[0].clone())
                .allocate_new_port()
                .build(),
        )
        .expect("dial");
        c.dial(b_listen[0].clone()).expect("dial");
        let (mut sa, mut sb, mut sc) = (Seen::default(), Seen::default(), Seen::default());
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(30);
        let mut settle: Option<tokio::time::Instant> = None;
        loop {
            if settle.is_none()
                && !sa.observed.is_empty()
                && sb.observed.len() >= 2
                && !sc.observed.is_empty()
            {
                // The candidates follow their `Received` in the crate's
                // queue; a short grace drains them.
                settle = Some(tokio::time::Instant::now() + std::time::Duration::from_millis(500));
            }
            tokio::select! {
                e = a.select_next_some() => note(&mut sa, e),
                e = b.select_next_some() => note(&mut sb, e),
                e = c.select_next_some() => note(&mut sc, e),
                () = tokio::time::sleep_until(settle.unwrap_or(deadline)) => break,
            }
        }
        assert!(settle.is_some(), "every exchange completed");
        // The shapes are the ones named, so the equalities below cover
        // the translation, the port match and the fallback.
        assert!(
            sa.observed
                .iter()
                .all(|o| !a_listen.iter().any(|l| port_of(l) == port_of(o)))
        );
        assert_eq!(sa.emitted.len(), 2, "translated onto both listen ports");
        assert_eq!(
            sb.emitted,
            sb.observed
                .iter()
                .map(ToString::to_string)
                .collect::<BTreeSet<_>>()
        );
        assert!(sb.observed.iter().all(|o| *o == b_listen[0]));
        assert_eq!(sb.emitted.len(), 1, "the observation, not a translation");
        assert_eq!(
            sc.emitted,
            sc.observed
                .iter()
                .map(ToString::to_string)
                .collect::<BTreeSet<_>>()
        );
        assert_eq!(sa.emitted, restated(&sa, &a_listen));
        assert_eq!(sb.emitted, restated(&sb, &b_listen));
        assert_eq!(sc.emitted, restated(&sc, &[]));
    }

    /// A behaviour that emits whatever it was queued, so the wrapper's
    /// poll can be watched without a probe.
    struct Emitter {
        queued: VecDeque<ToSwarm<(), std::convert::Infallible>>,
    }

    impl NetworkBehaviour for Emitter {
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

        fn poll(
            &mut self,
            _: &mut Context<'_>,
        ) -> Poll<ToSwarm<Self::ToSwarm, THandlerInEvent<Self>>> {
            match self.queued.pop_front() {
                Some(ToSwarm::ExternalAddrConfirmed(a)) => {
                    Poll::Ready(ToSwarm::ExternalAddrConfirmed(a))
                }
                Some(ToSwarm::GenerateEvent(())) => Poll::Ready(ToSwarm::GenerateEvent(())),
                Some(ToSwarm::NewExternalAddrCandidate(a)) => {
                    Poll::Ready(ToSwarm::NewExternalAddrCandidate(a))
                }
                Some(_) | None => Poll::Pending,
            }
        }
    }

    #[test]
    fn the_crates_own_confirmation_never_reaches_the_swarm() {
        let addr: Multiaddr = "/ip4/203.0.113.9/tcp/4001".parse().expect("a literal");
        let mut scoped = ScopedCandidates::new(Emitter {
            queued: VecDeque::from([
                ToSwarm::ExternalAddrConfirmed(addr.clone()),
                ToSwarm::ExternalAddrConfirmed(addr.clone()),
                // THE CONTROL: an event of another kind passes, so the
                // wrapper is filtering a variant rather than everything.
                ToSwarm::GenerateEvent(()),
                ToSwarm::NewExternalAddrCandidate(addr),
            ]),
        });
        let waker = futures::task::noop_waker();
        let mut cx = Context::from_waker(&waker);
        assert!(matches!(
            scoped.poll(&mut cx),
            Poll::Ready(ToSwarm::GenerateEvent(()))
        ));
        assert_eq!(scoped.suppressed_confirmations(), 2);
        assert!(matches!(
            scoped.poll(&mut cx),
            Poll::Ready(ToSwarm::NewExternalAddrCandidate(_))
        ));
        assert!(matches!(scoped.poll(&mut cx), Poll::Pending));
        assert_eq!(scoped.suppressed_confirmations(), 2);
    }
}
