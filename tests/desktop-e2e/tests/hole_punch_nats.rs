// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A hole punch between two shipped daemons, each behind its own NAT
//! (SECURITY-MATRIX C-05; `interweave_test_support::e2e::netns`), DCUtR
//! on at both ends as the shipped desktop example has it. What the tree
//! does is the finding; no NAT here is tuned until a punch passes.
//!
//! A daemon tells its client that an attempt is in flight
//! (`hole_punch_inflight` in its connectivity summary) and, should a
//! punch hold, that the peer's path moved (`PeerPathChanged`, reason
//! `dcutr`); not how an attempt ended or that a peer is cooling down,
//! for which its connectivity summary has no field.
//! And the in-flight count is a sample: `ServerState` is coalesced, so an
//! attempt a NAT resets within milliseconds can come and go between two
//! reads. So each case reads the punch on the wire, from counters in each
//! NAT ([`netns::watch_punches`]): where the SYNs were aimed, the port
//! they left from, what answered them.
//!
//! Each case on a routable core states its claim for a run in which both
//! ends aimed a punch at the far NAT's public address, which the case
//! reads on the wire once the first attempt has ended and reports in the
//! run's output (`netns report:` lines). An end learns its own public
//! address from the relay's Identify, and the DCUtR crate fixes the
//! candidates an attempt sends when the circuit comes up; as this case
//! was first written nothing ordered the two, and an end whose circuit
//! came first sent its peer private candidates alone. DCUTR.md section 2
//! decides the order (A 2026-12-12): a circuit waits for its relay's
//! Identify on the connection it rides, at most 2 s from that
//! connection's establishment, and the runtime conforms
//! (`interweave_transport_libp2p::circuit_hold`). The wire-read
//! precondition and the fallback branch stay, on architect-cto's word,
//! until a run shows the daemons conform: where the precondition is not
//! met, the case asserts instead what it can of that run: relayed, one
//! circuit carrying both ways, no path direct.
//!
//! - On the harness's own core, a documentation range, the boundary
//!   withholds every observation of a NAT's public address (ADR-0052),
//!   so no punch reaches a NAT's public side at all
//!   ([`on_a_documentation_core_no_punch_reaches_a_nats_public_address`]).
//! - On a routable core, NATs that keep the source port and reset an
//!   unsolicited SYN: the punch is aimed at the mapping each NAT holds
//!   for its peer's listener and leaves from it, and it races. The punch
//!   crosses when the two SYNs pass each other on the core; when one
//!   arrives first, it is reset by the far NAT, the reset
//!   takes the near NAT's mapping with it on its way back, and the
//!   second is reset too. The path goes direct if and only if a SYN-ACK
//!   crossed the NATs; otherwise each NAT reset the punch and the path
//!   stays relayed; messages flow either way
//!   ([`through_two_port_keeping_nats_that_reset_the_first_syn_decides_and_messages_flow`]).
//! - The same NATs dropping that SYN silently instead (RFC 5382 REQ-4):
//!   whenever both ends aimed a punch at the far NAT's public address,
//!   the simultaneous open completes and each session is told its peer
//!   moved to direct by the punch
//!   ([`through_two_port_keeping_nats_that_drop_an_unsolicited_syn_an_aimed_punch_holds`]).
//! - NATs whose mapping depends on the destination: no punch leaves from
//!   the port the far end was told, so each NAT resets the SYN aimed at
//!   it, the attempt fails, and a new relayed
//!   connection within the cooldown starts no punch while one after it
//!   does ([`through_two_destination_dependent_nats_the_punch_fails_and_the_peer_cools_down`],
//!   its control
//!   [`through_two_destination_dependent_nats_a_short_cooldown_lets_the_next_circuit_punch`]).
//!
//! What these do NOT prove, by name: that a punch begun before an end
//! learned its public address fails and the peer cools down for
//! `retry_cooldown` (DCUTR.md section 3; the fallback asserts only
//! relayed, one circuit, no path direct, and no case shows that the
//! fallback's cause was such a punch); that the daemons now wait for the
//! relay's Identify before a circuit (DCUTR.md section 2, A 2026-12-12)
//! -- `tests/connectivity/tests/circuit_hold.rs` pins the runtime's
//! wait, and no run of these cases has yet been read for it -- or that
//! a circuit opened at the 2 s bound carries a public candidate (with
//! the relay's Identify still absent it can still carry private
//! candidates alone); that a reset alone defeats a punch
//! through port-keeping NATs (it races; the destination-dependent case
//! carries the reset claim); a punch through NATs that drop an
//! unsolicited SYN and map by destination, or through a NAT of any kind
//! but nft's on one Linux kernel; QUIC, which the daemon does not build
//! (its one transport is TCP); a second host, and with it real
//! latency, loss and a NAT's mapping timeouts; the attempt's outcome as
//! the runtime labels it (`dcutr_attempts_total`), which a daemon does
//! not report.

#![cfg(target_os = "linux")]
#![allow(clippy::expect_used, clippy::panic)]

use std::time::Duration;

use interweave_ipc_client::IpcSession;
use interweave_local_client_api::{
    DataSessionBinding as _, DataSessionPort as _, LocalSessionEvent, SessionEvent,
};
use interweave_transport_api::{
    DirectDestination, MediaType, MessageId, Payload, PeerPath, TransportIdentity,
};

mod common;

use common::netns::{
    self, Mapping, Net, NetRelay, PublicSide, PunchCounts, RelaySettings, Unsolicited,
};
use common::{Daemon, Home, PATIENCE, free_port, human, lease_request, relayed_example};

/// The shipped example's DCUtR block, which a case may give a cooldown.
const DCUTR: &str = "dcutr: { enabled: true }";

/// How long a punched direct connection must hold before it is the
/// peer's path (`direct_stability_period`'s default), and so how long a
/// case waits past an attempt's end before it reads "still relayed".
const STABILITY: Duration = Duration::from_secs(10);

/// The attempt horizon (`DCUTR.md` §3's note): the responding end is
/// told nothing of a failed punch, so its attempt can stay in flight
/// this long after the relayed connection came up.
const HORIZON: Duration = Duration::from_millis(netns::ATTEMPT_HORIZON_MS);

/// How long a circuit lives where a case needs a second one: past the
/// first attempt's horizon with room to read it ended, since an attempt
/// the relayed close ends earns no cooldown (`DCUTR.md` §7) and the case
/// would then test nothing; and, in the control, long enough for a 30 s
/// cooldown after that end to pass.
const CIRCUIT: Duration = Duration::from_secs(150);

/// How long a case that waits for a second circuit may run before its
/// inner copy is killed. Every wait run to its deadline -- PATIENCE for
/// each start step and each half of each of the four exchanges, the
/// horizon plus PATIENCE for the first attempt, the circuit plus PATIENCE
/// for its end, the watch, PATIENCE for each daemon's stop -- sums to
/// about 705 s, past the harness's default of 600 s, which is sized for a
/// hang.
const SECOND_CIRCUIT_BUDGET: Duration = Duration::from_mins(15);

/// How long a case watches a new relayed connection for a punch: the
/// attempt begins at the connection's establishment (`DCUTR.md` §3), so
/// its first SYN is due within the crate's handshake round trip over the
/// circuit, a few seconds at most on one host's veths; 15 s is a margin
/// over that, and the control case
/// ([`through_two_destination_dependent_nats_a_short_cooldown_lets_the_next_circuit_punch`])
/// fails if the watch is too short to see a punch that does start.
const PUNCH_WATCH: Duration = Duration::from_secs(15);

fn payload(text: &str) -> Payload {
    Payload::at_ceiling(
        Some(MediaType::parse("text/plain").expect("a media type")),
        text.as_bytes().to_vec(),
    )
    .expect("a payload")
}

fn pid(p: &TransportIdentity) -> libp2p::PeerId {
    p.as_str().parse().expect("a peer id")
}

/// What one session has been told, drained as it comes.
#[derive(Default)]
struct Told {
    /// Direct messages, as (source, text).
    messages: Vec<(TransportIdentity, String)>,
    /// Every path the session was told a peer is on, in order.
    paths: Vec<(PeerPath, String)>,
    /// The last `hole_punch_inflight` its daemon reported.
    inflight: u16,
    /// Whether it has reported one in flight since [`Told::mark`].
    punched_since_mark: bool,
}

impl Told {
    fn mark(&mut self) {
        self.punched_since_mark = self.inflight > 0;
    }
}

/// The two daemons behind their NATs, the relay between them, and a
/// session on each.
struct Pair {
    a_peer: TransportIdentity,
    b_peer: TransportIdentity,
    a_daemon: Daemon,
    b_daemon: Daemon,
    a_session: IpcSession,
    b_session: IpcSession,
    relay: NetRelay,
    a_told: Told,
    b_told: Told,
    sent: u8,
    // Kept for the daemons' lifetime: their profiles and sockets.
    _homes: (Home, Home),
}

impl Pair {
    /// Start the pair on `public`'s core (the NATs' mapping is the entry
    /// point's, [`netns::in_nats`]), a cooldown of `cooldown` when given (the profile's default
    /// otherwise), circuits ending after `circuit` when given. A holds
    /// the circuit to B as its one route, so A's sends open every
    /// circuit and B is the end that receives it, and so the one that
    /// starts each attempt (`DCUTR.md` §3). Both NATs' punch watches are
    /// installed before either daemon starts.
    async fn start(public: PublicSide, cooldown: Option<&str>, circuit: Option<Duration>) -> Self {
        let (a, b) = (Home::new("human-desktop"), Home::new("human-desktop"));
        let (a_peer, b_peer) = (a.write_key(), b.write_key());
        let mut settings = RelaySettings::default();
        if let Some(circuit) = circuit {
            settings.max_circuit_duration_ms =
                u64::try_from(circuit.as_millis()).expect("a short circuit");
        }
        let relay = NetRelay::start_with(&[&a_peer, &b_peer], public, settings);
        let a_port = netns::in_net(Net::A, || free_port(netns::A));
        let b_port = netns::in_net(Net::B, || free_port(netns::B));
        netns::watch_punches(Net::NatA, public, a_port);
        netns::watch_punches(Net::NatB, public, b_port);
        let a_listen = format!("/ip4/{}/tcp/{a_port}", netns::A);
        let b_listen = format!("/ip4/{}/tcp/{b_port}", netns::B);
        let with_cooldown = |yaml: String| -> String {
            let Some(cooldown) = cooldown else {
                return yaml;
            };
            assert_eq!(yaml.matches(DCUTR).count(), 1, "the example says {DCUTR}");
            yaml.replace(
                DCUTR,
                &format!("dcutr: {{ enabled: true, retry_cooldown: \"{cooldown}\" }}"),
            )
        };
        b.write_config(&with_cooldown(relayed_example(
            &[&a_peer],
            &b_listen,
            relay.relay(),
            None,
        )));
        a.write_config(&with_cooldown(relayed_example(
            &[&b_peer],
            &a_listen,
            relay.relay(),
            Some(&relay.relay().circuit_to(&b_peer)),
        )));
        let mut b_daemon = b.start_in(Net::B, &[]);
        b_daemon.serving(&b).await;
        let deadline = tokio::time::Instant::now() + PATIENCE;
        while !relay
            .relay()
            .seen()
            .await
            .reservations
            .contains(&pid(&b_peer))
        {
            assert!(
                tokio::time::Instant::now() < deadline,
                "B never reserved on the relay:\n{}",
                b_daemon.log()
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let mut a_daemon = a.start_in(Net::A, &[]);
        a_daemon.serving(&a).await;
        let a_session = a.binding().open(lease_request()).await.expect("A leases");
        let b_session = b.binding().open(lease_request()).await.expect("B leases");
        Self {
            a_peer,
            b_peer,
            a_daemon,
            b_daemon,
            a_session,
            b_session,
            relay,
            a_told: Told::default(),
            b_told: Told::default(),
            sent: 0,
            _homes: (a, b),
        }
    }

    fn logs(&self) -> String {
        format!(
            "A:\n{}\nB:\n{}\nA was told the paths {:?}\nB was told the paths {:?}\n\
             the relay: {:?}\nNAT-A: {:?}\nNAT-B: {:?}",
            self.a_daemon.log(),
            self.b_daemon.log(),
            self.a_told.paths,
            self.b_told.paths,
            self.relay.relay().seen_now(),
            netns::punches(Net::NatA),
            netns::punches(Net::NatB),
        )
    }

    /// Take what both sessions have been told.
    async fn drain(&mut self) {
        for (session, told) in [
            (&self.a_session, &mut self.a_told),
            (&self.b_session, &mut self.b_told),
        ] {
            for event in session.events(64).await.expect("events") {
                match event {
                    SessionEvent::Direct(m) => told.messages.push((
                        m.source_peer.clone(),
                        String::from_utf8_lossy(m.payload.bytes()).into_owned(),
                    )),
                    SessionEvent::Local(LocalSessionEvent::PeerPathChanged {
                        current,
                        reason_class,
                        ..
                    }) => told.paths.push((current, reason_class)),
                    SessionEvent::Local(LocalSessionEvent::ServerState {
                        connectivity: Some(c),
                        ..
                    }) => {
                        told.inflight = c.hole_punch_inflight;
                        told.punched_since_mark |= c.hole_punch_inflight > 0;
                    }
                    _ => {}
                }
            }
        }
    }

    /// Send `text` from A to B (or B to A), resending until a route
    /// exists, and wait for it to land: what proves a path carries.
    async fn exchange(&mut self, from_a: bool, text: &str) {
        self.sent += 1;
        let (session, to) = if from_a {
            (&self.a_session, self.b_peer.clone())
        } else {
            (&self.b_session, self.a_peer.clone())
        };
        let deadline = tokio::time::Instant::now() + PATIENCE;
        loop {
            let sent = session
                .send_direct(
                    DirectDestination {
                        peer: to.clone(),
                        endpoint: Some(human()),
                    },
                    MessageId::from_bytes([self.sent; 16]),
                    payload(text),
                )
                .await;
            if sent.is_ok() {
                break;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "no route for {text:?}: {sent:?}\n{}",
                self.logs()
            );
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        let source = if from_a {
            self.a_peer.clone()
        } else {
            self.b_peer.clone()
        };
        let deadline = tokio::time::Instant::now() + PATIENCE;
        loop {
            self.drain().await;
            let told = if from_a { &self.b_told } else { &self.a_told };
            if told.messages.iter().any(|(s, t)| *s == source && t == text) {
                return;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "{text:?} never arrived\n{}",
                self.logs()
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// Wait for a daemon to have reported the first attempt in flight and
    /// then for none to be in flight at both ends. Only a daemon can say
    /// the attempt ENDED, so its report is what begins the wait too: a
    /// count of zero read before any report is no end. The report is a
    /// sample (`ServerState` is coalesced, a newer one replacing one not
    /// yet read), and a first attempt lasts seconds -- its SYNs to the
    /// private listen addresses wait out their timeouts -- so it is seen;
    /// one that is not fails the case here rather than passing it. A path
    /// that moved to direct is an attempt begun and ended too: a punch
    /// that lands at once is over before either count is read.
    async fn attempt_ended(&mut self) {
        let deadline = tokio::time::Instant::now() + HORIZON + PATIENCE;
        loop {
            self.drain().await;
            let begun = self.a_told.punched_since_mark
                || self.b_told.punched_since_mark
                || self.went_direct();
            if begun && self.a_told.inflight == 0 && self.b_told.inflight == 0 {
                return;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "no attempt began and ended (begun: {begun})\n{}",
                self.logs()
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// Start a window in which [`Pair::watch`] reads whether either end
    /// reported an attempt in flight.
    fn mark(&mut self) {
        self.a_told.mark();
        self.b_told.mark();
    }

    /// Wait `period`, draining, and return whether either end reported
    /// an attempt in flight since the last [`Pair::mark`].
    async fn watch(&mut self, period: Duration) -> bool {
        let until = tokio::time::Instant::now() + period;
        while tokio::time::Instant::now() < until {
            self.drain().await;
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        self.a_told.punched_since_mark || self.b_told.punched_since_mark
    }

    /// The circuits the relay has accepted from A to B.
    fn circuits(&self) -> usize {
        let (a, b) = (pid(&self.a_peer), pid(&self.b_peer));
        self.relay
            .relay()
            .seen_now()
            .circuits
            .iter()
            .filter(|c| **c == (a, b))
            .count()
    }

    /// Every path either session was told of; none `Direct` is the
    /// "still relayed" the cases read.
    fn went_direct(&self) -> bool {
        self.a_told
            .paths
            .iter()
            .chain(&self.b_told.paths)
            .any(|(p, _)| *p == PeerPath::Direct)
    }

    /// Waits until both sessions were told a direct path: a punched
    /// connection is the path only once it has held for the stability
    /// interval (`DCUTR.md` section 4, held by
    /// `tests/connectivity/tests/dcutr.rs`'s
    /// `a_relayed_peer_is_upgraded_by_a_hole_punch_at_both_ends`), so this
    /// allows that and PATIENCE.
    async fn until_both_told_direct(&mut self) {
        let deadline = tokio::time::Instant::now() + STABILITY + PATIENCE;
        let told = |p: &Self| {
            [&p.a_told, &p.b_told]
                .iter()
                .all(|t| t.paths.iter().any(|(path, _)| *path == PeerPath::Direct))
        };
        while !told(self) {
            assert!(
                tokio::time::Instant::now() < deadline,
                "a session was never told the path went direct\n{}",
                self.logs()
            );
            self.drain().await;
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// The outcome of an attempt begun before an end knew its public
    /// address: it fails, the path stays relayed past the stability
    /// interval -- a direct path here would be a finding, so it fails the
    /// case -- and the one circuit carries both ways.
    async fn startup_fallback(&mut self) {
        self.watch(STABILITY).await;
        assert!(
            !self.went_direct(),
            "the path went direct, yet an end aimed no punch at the far NAT's public address\n{}",
            self.logs()
        );
        self.exchange(false, "b to a").await;
        self.exchange(true, "a to b again").await;
        assert_eq!(
            self.circuits(),
            1,
            "one circuit carried it all\n{}",
            self.logs()
        );
    }

    async fn stop(mut self) {
        drop((self.a_session, self.b_session));
        let a_stopped = self.a_daemon.terminate().await.success();
        let b_stopped = self.b_daemon.terminate().await.success();
        assert!(
            a_stopped && b_stopped,
            "A:\n{}\nB:\n{}",
            self.a_daemon.log(),
            self.b_daemon.log()
        );
    }
}

fn both(f: impl Fn(PunchCounts) -> bool) -> bool {
    f(netns::punches(Net::NatA)) && f(netns::punches(Net::NatB))
}

/// Whether both ends aimed a punch at the far NAT's public address --
/// each NAT saw one at its peer's listener -- read once the first
/// attempt has ended, and reported with the case's name so a run that
/// passes still says which branch it took. An end whose circuit came up
/// before the relay's Identify reached it sends its peer private
/// candidates alone, and the far NAT then sees no punch aimed at it.
/// DCUTR.md section 2 now orders the circuit after that Identify (A
/// 2026-12-12, at most 2 s) and the runtime conforms, but the branch
/// stays, on architect-cto's word, until a run shows it is not taken:
/// the case then takes [`Pair::startup_fallback`] instead.
fn both_aimed(case: &str) -> bool {
    let (a, b) = (netns::punches(Net::NatA), netns::punches(Net::NatB));
    let met = a.aimed > 0 && b.aimed > 0;
    netns::report(&format!(
        "{case}: both ends aimed a punch at the far NAT's public address: {met} \
         (NAT-A saw {}, NAT-B saw {})",
        a.aimed, b.aimed
    ));
    met
}

fn either(f: impl Fn(PunchCounts) -> bool) -> bool {
    f(netns::punches(Net::NatA)) || f(netns::punches(Net::NatB))
}

const DOCUMENTATION: &str = "on_a_documentation_core_no_punch_reaches_a_nats_public_address";

/// The harness's own numbering (`in_second_network`, which every other
/// C-05 case runs on): the core is `203.0.113.0/24`, which the punch
/// boundary refuses as special-use, so a peer's observation of a NAT's
/// public address is withheld and an attempt dials the private listen
/// addresses alone. An attempt runs and ends; no SYN reaches either
/// NAT's public address; the path stays relayed and carries both ways.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn on_a_documentation_core_no_punch_reaches_a_nats_public_address() {
    if !netns::in_nats(
        DOCUMENTATION,
        PublicSide::Documentation,
        Mapping::KeepsPort,
        Unsolicited::Reset,
    ) {
        return;
    }
    let mut pair = Pair::start(PublicSide::Documentation, None, None).await;
    pair.exchange(true, "a to b").await;
    pair.attempt_ended().await;
    pair.watch(STABILITY).await;
    let logs = pair.logs();
    assert!(
        both(|c| c.inbound == 0 && c.outbound == 0),
        "a punch reached a NAT's public address\n{logs}"
    );
    // The control beside the two zeros: each NAT's prerouting chain, where
    // `inbound` is counted, saw SYNs from the far side to its peer's
    // private address -- the attempt's, and the daemons' own redials -- so
    // that chain is installed and counting. That `inbound` and `outbound`
    // themselves count a punch is shown by the routable cases, which
    // assert both above zero on the same table.
    assert!(
        both(|c| c.to_private > 0),
        "no SYN from the far side reached a NAT's counters\n{logs}"
    );
    assert!(!pair.went_direct(), "the path went direct\n{logs}");
    pair.exchange(false, "b to a").await;
    pair.exchange(true, "a to b again").await;
    assert_eq!(
        pair.circuits(),
        1,
        "one circuit carried it all\n{}",
        pair.logs()
    );
    pair.stop().await;
}

/// Why `inbound >= aimed` is asserted though no daemon or NAT can break
/// it: `aimed` is `inbound`'s match narrowed to the listener's port, later
/// in the same chain, so it is the harness's own `inbound` rule that this
/// checks counts -- the rule whose zero the documentation case reads.
const INBOUND_COUNTS: &str = "the inbound counter missed SYNs the aimed counter saw: the rule \
     the documentation case reads as zero is not counting";

const KEEPS_PORT: &str =
    "through_two_port_keeping_nats_that_reset_the_first_syn_decides_and_messages_flow";

/// The NATs as the harness builds them (`masquerade`, the source port
/// kept, an unsolicited SYN reset), on a routable core. Each end's
/// punch leaves its NAT from its listen port where that port is free --
/// a far SYN the NAT reset earlier can still hold the tuple in its
/// conntrack, and masquerade then moves a later punch to another port,
/// as the merge queue's runner saw at eb324913b -- and each NAT receives
/// the far end's SYN at the port of its own peer's listener -- aimed
/// right.
/// What it does with it is a race between the two SYNs. When they pass
/// each other on the core, each meets the mapping its peer's own SYN
/// made and the simultaneous open completes. Otherwise the first to
/// arrive is answered with the far NAT's reset, which passes back
/// through the near NAT and leaves it no mapping, so the second is reset
/// too. Both outcomes happen on one host, so the case asserts what holds
/// in either, read from the wire:
/// - the path is told direct exactly when a SYN-ACK from the far NAT
///   crossed;
/// - when none did, both NATs reset the punch and the one circuit
///   carries both ways;
/// - when one did, each session is told Relayed then Direct by DCUtR,
///   and messages flow over it; nothing is asserted of resets, since a
///   failed round opens another (DCUTR.md §3) and an earlier round's
///   resets stay counted beside the round that crossed.
/// So this case does not show that a reset defeats a punch through these
/// NATs; the reset claim is the destination-dependent case's. What a NAT
/// that never resets does is
/// [`through_two_port_keeping_nats_that_drop_an_unsolicited_syn_an_aimed_punch_holds`].
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn through_two_port_keeping_nats_that_reset_the_first_syn_decides_and_messages_flow() {
    if !netns::in_nats(
        KEEPS_PORT,
        PublicSide::Routable,
        Mapping::KeepsPort,
        Unsolicited::Reset,
    ) {
        return;
    }
    let mut pair = Pair::start(PublicSide::Routable, None, None).await;
    pair.exchange(true, "a to b").await;
    pair.attempt_ended().await;
    if !both_aimed(KEEPS_PORT) {
        pair.startup_fallback().await;
        pair.stop().await;
        return;
    }
    pair.watch(STABILITY).await;
    let crossed = either(|c| c.answered > 0);
    let (a, b) = (netns::punches(Net::NatA), netns::punches(Net::NatB));
    netns::report(&format!(
        "{KEEPS_PORT}: a SYN-ACK crossed the NATs, so the direct branch: {crossed} \
         (NAT-A answered {}, NAT-B answered {})",
        a.answered, b.answered
    ));
    if crossed {
        pair.until_both_told_direct().await;
    }
    let logs = pair.logs();
    assert!(
        both(|c| c.outbound_keeping_port > 0),
        "no punch left a NAT from its peer's listener\n{logs}"
    );
    assert!(
        both(|c| c.aimed > 0),
        "a NAT's mapping for its peer's listener was not aimed at\n{logs}"
    );
    assert!(both(|c| c.inbound >= c.aimed), "{INBOUND_COUNTS}\n{logs}");
    if crossed {
        let expected = vec![
            (PeerPath::Relayed, "route_established".to_owned()),
            (PeerPath::Direct, "dcutr".to_owned()),
        ];
        assert_eq!(pair.a_told.paths, expected, "A's paths\n{logs}");
        assert_eq!(pair.b_told.paths, expected, "B's paths\n{logs}");
        pair.exchange(false, "b to a, direct").await;
        pair.exchange(true, "a to b, direct").await;
    } else {
        assert!(
            !pair.went_direct(),
            "the path went direct, yet no SYN-ACK crossed the NATs\n{logs}"
        );
        assert!(
            both(|c| c.resets > 0),
            "no SYN-ACK crossed, yet a NAT reset no punch\n{logs}"
        );
        pair.exchange(false, "b to a").await;
        pair.exchange(true, "a to b again").await;
        assert_eq!(
            pair.circuits(),
            1,
            "one circuit carried it all\n{}",
            pair.logs()
        );
    }
    pair.stop().await;
}

const DROPS: &str =
    "through_two_port_keeping_nats_that_drop_an_unsolicited_syn_an_aimed_punch_holds";

/// The same port-keeping NATs, except that each drops an unsolicited SYN
/// to its public address silently, as RFC 5382 REQ-4 asks of a NAT,
/// rather than resetting it. The far end's first SYN is lost, its
/// retransmission meets the mapping this end's own SYN has made by then,
/// and the TCP simultaneous open completes: a SYN-ACK crosses from one
/// NAT to the other, no NAT resets anything, and once the punched
/// connection has held for the stability interval each session is told
/// its peer moved from relayed to direct by the punch, once, after the
/// route was made relayed. Messages then flow both ways. The NAT's answer
/// to an unsolicited SYN is the one thing between this and
/// [`through_two_port_keeping_nats_that_reset_the_first_syn_decides_and_messages_flow`]:
/// there a reset races the punch; here nothing resets it, and whenever
/// both ends aimed a punch at the far NAT's public address it holds.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn through_two_port_keeping_nats_that_drop_an_unsolicited_syn_an_aimed_punch_holds() {
    if !netns::in_nats(
        DROPS,
        PublicSide::Routable,
        Mapping::KeepsPort,
        Unsolicited::Drop,
    ) {
        return;
    }
    let mut pair = Pair::start(PublicSide::Routable, None, None).await;
    pair.exchange(true, "a to b").await;
    pair.attempt_ended().await;
    if !both_aimed(DROPS) {
        pair.startup_fallback().await;
        pair.stop().await;
        return;
    }
    pair.until_both_told_direct().await;
    let logs = pair.logs();
    assert!(
        both(|c| c.outbound_keeping_port > 0 && c.resets == 0),
        "a punch left from another port, or a NAT reset one\n{logs}"
    );
    assert!(
        either(|c| c.answered > 0),
        "no SYN-ACK crossed between the NATs\n{logs}"
    );
    let expected = vec![
        (PeerPath::Relayed, "route_established".to_owned()),
        (PeerPath::Direct, "dcutr".to_owned()),
    ];
    assert_eq!(pair.a_told.paths, expected, "A's paths\n{logs}");
    assert_eq!(pair.b_told.paths, expected, "B's paths\n{logs}");
    pair.exchange(false, "b to a, direct").await;
    pair.exchange(true, "a to b, direct").await;
    pair.stop().await;
}

/// The destination-dependent case up to its second circuit: the first
/// attempt fails -- when both ends aimed a punch at the far NAT's public
/// address ([`both_aimed`]; else [`Pair::startup_fallback`]), each end
/// told the other's listen port on its NAT's public address (the
/// observed address translated to the listener) while
/// its own punch leaves from another port, so every SYN meets a NAT with
/// no mapping for it and is reset; the first circuit outlives the attempt,
/// and a new circuit is made once the first ends. Returns whether that
/// new relayed connection started a punch, read on the wire, and checks
/// that it carries both ways and that no daemon reported an attempt the
/// wire did not see.
async fn destination_dependent_second_circuit(case: &str, cooldown: Option<&str>) -> (Pair, bool) {
    let mut pair = Pair::start(PublicSide::Routable, cooldown, Some(CIRCUIT)).await;
    pair.exchange(true, "a to b").await;
    pair.attempt_ended().await;
    let logs = pair.logs();
    assert!(
        pair.relay.relay().seen_now().closed.is_empty(),
        "the first circuit closed before its attempt ended, which earns no cooldown\n{logs}"
    );
    if both_aimed(case) {
        assert!(
            both(|c| c.outbound > 0 && c.outbound_keeping_port == 0),
            "no punch left, or one left from its peer's listen port\n{logs}"
        );
        assert!(
            both(|c| c.aimed > 0 && c.resets > 0 && c.answered == 0),
            "a punch was not aimed at the port the far end was told, not reset, or answered\n{logs}"
        );
        assert!(both(|c| c.inbound >= c.aimed), "{INBOUND_COUNTS}\n{logs}");
        assert!(!pair.went_direct(), "the path went direct\n{logs}");
        pair.exchange(false, "b to a").await;
    } else {
        pair.startup_fallback().await;
    }

    // The first circuit ends at the relay's limit; A's next send opens
    // the second.
    let deadline = tokio::time::Instant::now() + CIRCUIT + PATIENCE;
    while pair.relay.relay().seen_now().closed.is_empty() {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the first circuit never ended\n{}",
            pair.logs()
        );
        pair.drain().await;
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    // Counted from here, not from before the wait: a punch SYN of the
    // first attempt's that left during it is not the second circuit's.
    let first = (netns::punches(Net::NatA), netns::punches(Net::NatB));
    pair.mark();
    pair.exchange(true, "a to b over the second circuit").await;
    assert_eq!(pair.circuits(), 2, "a second circuit\n{}", pair.logs());
    let reported = pair.watch(PUNCH_WATCH).await;
    let now = (netns::punches(Net::NatA), netns::punches(Net::NatB));
    let on_the_wire = now.0.outbound > first.0.outbound || now.1.outbound > first.1.outbound;
    // The wire is the oracle: a daemon's report is a coalesced sample
    // (`Pair::attempt_ended`), so a reset punch may come and go unseen,
    // but a reported attempt with no punch on the wire would be one the
    // boundary or the cooldown refused, which neither case expects.
    assert!(
        !reported || on_the_wire,
        "a daemon reported an attempt on the second circuit and no punch left\n{}",
        pair.logs()
    );
    pair.exchange(false, "b to a over the second circuit").await;
    assert!(!pair.went_direct(), "the path went direct\n{}", pair.logs());
    (pair, on_the_wire)
}

const DEPENDS: &str =
    "through_two_destination_dependent_nats_the_punch_fails_and_the_peer_cools_down";

/// NATs whose mapping depends on the destination (`masquerade
/// fully-random`): every punch leaves its NAT from a port other than the
/// one the far end was told, so the far end's SYN, aimed at the told
/// port, finds no mapping there and is reset, and none is answered; the
/// attempt ends and the path stays relayed. The peer then
/// cools down: the relay ends the circuit, A's next send makes a new
/// relayed connection inside the default cooldown (5 min), and it starts
/// no punch -- no punch SYN leaves either NAT -- while it carries both
/// ways.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn through_two_destination_dependent_nats_the_punch_fails_and_the_peer_cools_down() {
    if !netns::in_nats_within(
        DEPENDS,
        PublicSide::Routable,
        Mapping::DependsOnDestination,
        Unsolicited::Reset,
        SECOND_CIRCUIT_BUDGET,
    ) {
        return;
    }
    let (pair, punched_again) = destination_dependent_second_circuit(DEPENDS, None).await;
    assert!(
        !punched_again,
        "a new relayed connection inside the cooldown punched\n{}",
        pair.logs()
    );
    pair.stop().await;
}

const SHORT_COOLDOWN: &str =
    "through_two_destination_dependent_nats_a_short_cooldown_lets_the_next_circuit_punch";

/// The control for the cooldown: the same, with the shortest cooldown a
/// profile may set (30 s), over by the time the second circuit is made.
/// That relayed connection DOES punch, so what kept the other case's
/// second connection from punching was the cooldown, not the second
/// connection being one that never would.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn through_two_destination_dependent_nats_a_short_cooldown_lets_the_next_circuit_punch() {
    if !netns::in_nats_within(
        SHORT_COOLDOWN,
        PublicSide::Routable,
        Mapping::DependsOnDestination,
        Unsolicited::Reset,
        SECOND_CIRCUIT_BUDGET,
    ) {
        return;
    }
    let (pair, punched_again) =
        destination_dependent_second_circuit(SHORT_COOLDOWN, Some("30s")).await;
    assert!(
        punched_again,
        "a new relayed connection after a 30 s cooldown did not punch\n{}",
        pair.logs()
    );
    pair.stop().await;
}
