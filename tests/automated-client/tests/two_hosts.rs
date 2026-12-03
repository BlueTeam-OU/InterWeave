// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! ADR-0055 decision 5b, against real daemons: two hosts over a private
//! overlay the deployment provides. Each daemon runs in a network
//! namespace of its own -- its own interfaces, addresses, routing table,
//! port space and network-change detector -- and the two are joined by
//! one point-to-point link on `100.64.0.0/30`
//! (`interweave_test_support::e2e::netns`'s overlay), with no loopback
//! between them. Each listens on a wildcard and knows the other only as
//! a static-bootstrap entry at its overlay address, admitted under
//! ADR-0052 rule 9's operator door although the literal is carrier-grade;
//! no other discovery provider, no Kademlia and no connectivity role.
//! The third case is why 5b names the wildcard alone: a listener on the
//! overlay literal keeps its connection when the link goes.
//!
//! What this does NOT prove, by name (5b's known limits): one kernel, so
//! no real latency, loss, MTU or clock skew from a tunnel and no real
//! overlay in the path; no NAT; no second uid in the case itself
//! (decision 5's port rule is measured on the host,
//! `packaging/linux/evidence/2026-10-27-second-uid-port.md`, and its
//! refusal is held in CI by a one-host case of its own,
//! `a_port_another_account_holds_refuses_the_start` in
//! `automated_client.rs`, ADR-0055 A 2026-11-18); a real second host, which needs a runner on a
//! second machine or the hosted edge itself as a test peer.

#![cfg(target_os = "linux")]
#![allow(clippy::expect_used, clippy::panic)]

use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;

use interweave_automated_client_tests::{Client, ClientConfig};
use interweave_local_client_api::{
    AdminBinding as _, AdminCapability, AdminPort as _, PeerGateView,
};
use interweave_test_support::e2e::netns::{self, Net};
use interweave_test_support::e2e::{Daemon, Home, PATIENCE, free_port, private_tempdir};
use interweave_transport_api::{EndpointId, MessageId, TransportError, TransportIdentity};

const ENDPOINT: &str = "automation";
const CLIENT_KIND: &str = "automated-test-client";
const CHANNEL: &str = "example:automation";

/// How long the link's loss may take to close the connection at both
/// ends. The close is the network-change detector's, on the address
/// leaving (`CONNECTIVITY.md` §14); nothing else in the stack ends an
/// idle TCP connection whose path vanished in this time, so a pass here
/// is that detector's (the mutation of `network_change::closes` to
/// `false` fails it).
const CLOSE: Duration = Duration::from_secs(10);

/// How long the control watches two daemons that cannot learn each
/// other: a static entry is dialled at start, so a pair that could
/// connect does within it (measured: well under a second here).
const WATCH: Duration = Duration::from_secs(5);

/// What a host's daemon listens on.
#[derive(Clone, Copy)]
enum Listen {
    /// `0.0.0.0`, 5b's shape.
    Wildcard,
    /// The host's own overlay address alone, the shape 5b rules out.
    OverlayLiteral,
}

fn config() -> ClientConfig {
    ClientConfig::new(
        interweave_test_support::endpoint_keys::endpoint_id(ENDPOINT).as_str(),
        CLIENT_KIND,
        CHANNEL,
    )
}

/// One host of the deployment: its home, `PeerId`, namespace, overlay
/// address and port, and its daemon.
struct Host {
    home: Home,
    peer: TransportIdentity,
    net: Net,
    ip: Ipv4Addr,
    port: u16,
    daemon: Option<Daemon>,
}

impl Host {
    fn mint(base: &std::path::Path, name: &str, net: Net, ip: Ipv4Addr) -> Self {
        let home = Home::within(base, name);
        let out = home.transportctl(&["identity", "init"], "");
        assert!(
            out.status.success(),
            "identity init: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let printed = String::from_utf8(out.stdout).expect("utf-8");
        let peer = TransportIdentity::parse(printed.trim_end()).expect("a PeerId printed");
        let port = netns::in_net(net, || free_port(ip));
        Self {
            home,
            peer,
            net,
            ip,
            port,
            daemon: None,
        }
    }

    /// The other host allowed, a listener on this one's port as `listen`
    /// says, and -- when `entry` -- the other's overlay address as the one
    /// static-bootstrap entry; without it, no provider at all.
    fn render(&self, other: &Self, entry: bool, listen: Listen) {
        let ip = match listen {
            Listen::Wildcard => Ipv4Addr::UNSPECIFIED,
            Listen::OverlayLiteral => self.ip,
        };
        let providers = if entry {
            format!(
                "[ {{ type: static-bootstrap, enabled: true, priority: 5, config: {{ peers: \
                 [\"/ip4/{}/tcp/{}/p2p/{}\"] }} }} ]",
                other.ip,
                other.port,
                other.peer.as_str()
            )
        } else {
            "[]".to_owned()
        };
        let endpoint_id = interweave_test_support::endpoint_keys::endpoint_id(ENDPOINT);
        let endpoint_id = endpoint_id.as_str();
        self.home.write_config(&format!(
            "schema_version: 2
profile: {{ name: {name} }}
trust: {{ policy: static-allowlist, allowed_peers: [\"{other}\"] }}
endpoints:
  entries:
    - {{ key: {endpoint_id}.key, alias: {ENDPOINT}, enabled: true, advertise: false, allowed_client_kinds: [{CLIENT_KIND}] }}
channels: {{ desired: [] }}
discovery: {{ providers: {providers} }}
transport: {{ listen: {{ addresses: [\"/ip4/{ip}/tcp/{port}\"] }} }}
observability: {{ log_level: debug }}
",
            name = self.home.paths.profile(),
            other = other.peer.as_str(),
            port = self.port,
        ));
    }

    async fn start(&mut self) {
        let mut daemon = self.home.start_in(self.net, &[]);
        daemon.serving(&self.home).await;
        self.daemon = Some(daemon);
    }

    fn log(&self) -> String {
        self.daemon.as_ref().map(Daemon::log).unwrap_or_default()
    }

    /// The dial gate's row for `peer` (`admin.peers.list`), read through
    /// this daemon's admin port; `None` when the gate lists no such peer.
    async fn gate(&self, peer: &TransportIdentity) -> Option<PeerGateView> {
        let admin = self
            .home
            .binding()
            .admin([AdminCapability::Status].into())
            .await
            .expect("an admin port");
        admin
            .peers()
            .await
            .expect("admin.peers.list")
            .into_iter()
            .find(|v| &v.peer == peer)
    }

    /// Whether this host's own addresses (`admin.peers.own_addresses`)
    /// name `ip`. Their listen rows and the listen set Identify advertises
    /// are not the same list -- the own addresses add confirmed and
    /// circuit rows and floor special-use ones such as loopback -- but
    /// both withhold by one predicate, the network set's `offers` /
    /// `not_offered` (`runtime/mod.rs`, `withhold_not_offered`), so for a
    /// private, non-special-use address such as [`LEARNED_A`] absence
    /// from one is absence from the other.
    async fn lists_own(&self, ip: Ipv4Addr) -> bool {
        let admin = self
            .home
            .binding()
            .admin([AdminCapability::Peers].into())
            .await
            .expect("an admin port");
        let needle = format!("/ip4/{ip}/");
        admin
            .own_addresses()
            .await
            .expect("admin.peers.own_addresses")
            .addresses
            .iter()
            .any(|a| a.address.contains(&needle))
    }

    /// Whether the dial gate holds a connection to `peer` open.
    async fn connected_to(&self, peer: &TransportIdentity) -> bool {
        self.gate(peer).await.is_some_and(|v| v.connected)
    }

    /// The port changed to a fresh one in this host's namespace and the
    /// config rendered again: the same identity returning on another
    /// address.
    fn move_port(&mut self, other: &Self, entry: bool) {
        self.port = netns::in_net(self.net, || free_port(self.ip));
        self.render(other, entry, Listen::Wildcard);
    }

    async fn client(&self) -> Client {
        let mut client = Client::new(config(), self.home.binding());
        client.connect(PATIENCE).await.expect("the client leases");
        client
    }

    async fn stop(&mut self) {
        let mut daemon = self.daemon.take().expect("running");
        assert!(daemon.terminate().await.success(), "{}", daemon.log());
    }
}

/// A and B minted under one scratch tree, each rendered against the
/// other, and started.
async fn hosts(entry: bool, listen: Listen) -> (tempfile::TempDir, Host, Host) {
    hosts_with(entry, entry, listen).await
}

/// The same, with each host's static entry for the other chosen apart:
/// `a_entry` for A's, `b_entry` for B's.
async fn hosts_with(
    a_entry: bool,
    b_entry: bool,
    listen: Listen,
) -> (tempfile::TempDir, Host, Host) {
    let base = private_tempdir();
    let mut a = Host::mint(base.path(), "host-a", Net::A, netns::OVERLAY_A);
    let mut b = Host::mint(base.path(), "host-b", Net::B, netns::OVERLAY_B);
    a.render(&b, a_entry, listen);
    b.render(&a, b_entry, listen);
    // B FIRST: A dials B as it starts, and a dial into a host not yet
    // listening puts B under the 30 s peer backoff, the length of a
    // test's patience -- A's entry alone (`hosts_with(true, false, ..)`)
    // then connects nothing in time. With both entries, B's early dial
    // backs off instead and A's connects.
    b.start().await;
    a.start().await;
    (base, a, b)
}

fn id(n: u8) -> MessageId {
    MessageId::from_bytes([n; 16])
}

/// Wait until `a` and `b` agree that they are `connected` (or not),
/// within `patience`.
async fn until_both(a: &Host, b: &Host, connected: bool, patience: Duration, what: &str) {
    let deadline = tokio::time::Instant::now() + patience;
    while a.connected_to(&b.peer).await != connected || b.connected_to(&a.peer).await != connected {
        assert!(
            tokio::time::Instant::now() < deadline,
            "{what} within {patience:?}\nA:\n{}\nB:\n{}",
            a.log(),
            b.log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// A direct message from `from`'s client lands at `to`'s, from `from`'s
/// authenticated `PeerId`.
async fn lands(from: &mut Client, to: &mut Client, hosts: (&Host, &Host), n: u8, text: &str) {
    let (src, dst) = hosts;
    let sent = from.send(&dst.peer, id(n), text, PATIENCE).await;
    assert!(
        sent.outcome.is_ok(),
        "{text:?} accepted after {:?}: {:?}\nfrom:\n{}\nto:\n{}",
        sent.retried,
        sent.outcome,
        src.log(),
        dst.log()
    );
    assert!(
        to.pump_until(PATIENCE, |r| r
            .inbound
            .iter()
            .any(|m| !m.broadcast && m.message_id == id(n)))
            .await,
        "{text:?} never reached the other client"
    );
    let got = to
        .received
        .inbound
        .iter()
        .find(|m| m.message_id == id(n))
        .expect("held");
    assert_eq!(
        (&got.source, got.bytes.as_slice()),
        (&src.peer, text.as_bytes())
    );
}

const OVER_THE_OVERLAY: &str = "two_hosts_talk_over_the_overlay_and_redial_when_its_link_returns";

/// A direct message each way and a broadcast over the static entries;
/// then the link deleted, both ends closing the connection on the
/// address leaving, and the link made again, both redialled and a
/// direct message landing over the new connection.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_hosts_talk_over_the_overlay_and_redial_when_its_link_returns() {
    if !netns::in_overlay(OVER_THE_OVERLAY) {
        return;
    }
    let (_base, mut a, mut b) = hosts(true, Listen::Wildcard).await;
    let mut from_a = a.client().await;
    let mut from_b = b.client().await;

    lands(&mut from_a, &mut from_b, (&a, &b), 1, "a to b").await;
    lands(&mut from_b, &mut from_a, (&b, &a), 2, "b to a").await;

    // Published until the mesh has formed: before it, a publish is
    // accepted locally and reaches nobody.
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let mut n = 10_u8;
    loop {
        n += 1;
        from_a
            .publish(id(n), "all")
            .await
            .expect("accepted locally");
        if from_b
            .pump_until(Duration::from_millis(500), |r| {
                r.inbound.iter().any(|m| m.broadcast)
            })
            .await
        {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "no broadcast arrived\nA:\n{}\nB:\n{}",
            a.log(),
            b.log()
        );
    }
    let got: Vec<_> = from_b
        .received
        .inbound
        .iter()
        .filter(|m| m.broadcast)
        .collect();
    assert!(
        got.iter().all(|m| m.source == a.peer && m.bytes == b"all"),
        "{got:?}"
    );
    until_both(&a, &b, true, PATIENCE, "connected over the overlay").await;

    netns::overlay_down();
    until_both(&a, &b, false, CLOSE, "both closed on the link's loss").await;

    netns::overlay_up();
    until_both(
        &a,
        &b,
        true,
        PATIENCE,
        "both redialled once the link returned",
    )
    .await;
    lands(&mut from_a, &mut from_b, (&a, &b), 100, "a to b again").await;

    drop((from_a, from_b));
    a.stop().await;
    b.stop().await;
}

const WITHOUT_THE_ENTRY: &str = "without_the_static_entry_the_two_hosts_never_connect";

/// The control: the same two hosts, the same trust and the same link,
/// without the static entry, never connect -- so the connection above is
/// the entry's, and the overlay's address is learned from nowhere else.
/// Beside it, the link carries TCP to each listener, so the absence is
/// not a link or a listener that is not there.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_the_static_entry_the_two_hosts_never_connect() {
    if !netns::in_overlay(WITHOUT_THE_ENTRY) {
        return;
    }
    let (_base, mut a, mut b) = hosts(false, Listen::Wildcard).await;
    for (from, to) in [(&a, &b), (&b, &a)] {
        let at = SocketAddrV4::new(to.ip, to.port);
        let deadline = tokio::time::Instant::now() + PATIENCE;
        while !netns::tcp_reaches(from.net, at, Duration::from_secs(1)) {
            assert!(
                tokio::time::Instant::now() < deadline,
                "{at} never took a connection over the link\n{}",
                to.log()
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    let from_a = a.client().await;
    let deadline = tokio::time::Instant::now() + WATCH;
    while tokio::time::Instant::now() < deadline {
        assert!(
            !a.connected_to(&b.peer).await && !b.connected_to(&a.peer).await,
            "connected without an entry\nA:\n{}\nB:\n{}",
            a.log(),
            b.log()
        );
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    let refused = from_a.send_once(&b.peer, id(1), "nowhere").await;
    assert!(refused.is_err(), "a send with no route: {refused:?}");

    drop(from_a);
    a.stop().await;
    b.stop().await;
}

const ON_THE_LITERAL: &str =
    "a_listener_on_the_overlay_literal_keeps_its_connection_past_the_close_window";

/// Why 5b names the wildcard alone: the same two hosts, each listening on
/// its overlay literal instead, keep the connection when the link is
/// deleted, past the window the wildcard case closes within. A listener
/// bound to one address reports no change when that address leaves, and
/// a daemon has no platform view, so the detector never sees the loss.
/// The wildcard case above is the positive control. This case failing --
/// the connection closed in the window -- means the stack now sees a
/// literal listener's loss, and 5b's reason is gone.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_listener_on_the_overlay_literal_keeps_its_connection_past_the_close_window() {
    if !netns::in_overlay(ON_THE_LITERAL) {
        return;
    }
    let (_base, mut a, mut b) = hosts(true, Listen::OverlayLiteral).await;
    until_both(&a, &b, true, PATIENCE, "connected over the overlay").await;

    netns::overlay_down();
    tokio::time::sleep(CLOSE).await;
    assert!(
        a.connected_to(&b.peer).await && b.connected_to(&a.peer).await,
        "a literal listener's connection closed within {CLOSE:?} of the link's loss\nA:\n{}\nB:\n{}",
        a.log(),
        b.log()
    );

    netns::overlay_up();
    a.stop().await;
    b.stop().await;
}

const PAST_THE_IDLE_TIMEOUT: &str =
    "an_idle_connection_the_far_host_cannot_dial_back_outlives_the_idle_timeout";

/// Past the daemon's idle timeout, sixty seconds
/// (`SubstrateConfig::idle_timeout`), with margin.
const IDLE_PAST: Duration = Duration::from_secs(75);

/// The fleet's shape: only A holds a static entry, so B knows no
/// address for A and reaches it only over the connection A dialled.
/// Idle -- no client and no channel on either host -- for longer than
/// the idle timeout, the connection is the SAME one throughout: no
/// close logged at either end, and both still connected. B's direct
/// message then lands at A over it.
///
/// This pins the property, not the mechanism. Between two daemons the
/// pinned gossipsub holds every connection open by a stream of its own,
/// so this case would pass with the data-plane hold removed; the hold's
/// own proof, with the control that closes at the idle timeout, is
/// `crates/transport/libp2p/tests/held_data_plane.rs`, against a peer
/// that speaks no gossipsub. What this case adds is the guarantee the
/// fleet relies on, end to end, whichever of the two holds it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_idle_connection_the_far_host_cannot_dial_back_outlives_the_idle_timeout() {
    if !netns::in_overlay(PAST_THE_IDLE_TIMEOUT) {
        return;
    }
    idle_for(IDLE_PAST).await;
}

const PAST_THREE_MINUTES: &str =
    "an_idle_connection_the_far_host_cannot_dial_back_outlives_three_minutes_idle";

/// Past three minutes, with margin: `CONNECTIVITY.md` §14's idle period
/// "past 180 s", which the measurement that found the hold's gap held a
/// connection for (main a04400b39, one socket for 180 s).
const IDLE_PAST_THREE_MINUTES: Duration = Duration::from_secs(200);

/// The case above, idle for 200 s: twelve of the held connection's
/// 15 s pings and more than three idle timeouts. Two namespaces on one
/// kernel, not two hosts: no real link, so no NAT mapping or middlebox
/// that could expire an idle flow in that time, and that is the case's
/// limit by name. Run by hand, recorded under
/// `tests/automated-client/runs/`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "idle for over three minutes, run by hand and recorded under tests/automated-client/runs/"]
async fn an_idle_connection_the_far_host_cannot_dial_back_outlives_three_minutes_idle() {
    if !netns::in_overlay(PAST_THREE_MINUTES) {
        return;
    }
    idle_for(IDLE_PAST_THREE_MINUTES).await;
}

/// The fleet's shape, idle for `idle`, then B's message over A's
/// connection; then the control for the "no close logged" reading: the
/// link deleted, and both ends log the close the idle watch looked for.
async fn idle_for(idle: Duration) {
    let (_base, mut a, mut b) = hosts_with(true, false, Listen::Wildcard).await;
    until_both(&a, &b, true, PATIENCE, "connected by A's entry").await;

    // IDLE, watched every quarter second: a close that A redialled
    // within a round would still leave its line in a log.
    let deadline = tokio::time::Instant::now() + idle;
    while tokio::time::Instant::now() < deadline {
        assert!(
            a.connected_to(&b.peer).await && b.connected_to(&a.peer).await,
            "the idle connection dropped\nA:\n{}\nB:\n{}",
            a.log(),
            b.log()
        );
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    for (name, host) in [("A", &a), ("B", &b)] {
        assert!(
            !host.log().contains(CLOSED),
            "{name} logged a close while idle:\n{}",
            host.log()
        );
    }

    // B, which cannot dial A, sends over what A dialled.
    let mut at_a = a.client().await;
    let mut from_b = b.client().await;
    lands(
        &mut from_b,
        &mut at_a,
        (&b, &a),
        1,
        "b to a, after the idle",
    )
    .await;

    // The reading's control: a close is logged, at both ends, so the
    // absence above was not a line that is never written.
    netns::overlay_down();
    until_both(&a, &b, false, CLOSE, "both closed on the link's loss").await;
    // Waited for, not read once: the row reads closed from the runtime's
    // open set, and composition writes the line after, as it drains the
    // runtime's events.
    until_logged(&a, CLOSED).await;
    until_logged(&b, CLOSED).await;
    netns::overlay_up();

    drop((at_a, from_b));
    a.stop().await;
    b.stop().await;
}

/// The line a host's composition writes when a peer's last connection
/// closes (`composition::gate`).
const CLOSED: &str = "peer disconnected";

/// What [`after_a_close`] saw at B, the side with no entry for A.
#[derive(Debug)]
struct AfterAClose {
    /// B's `dial failed` lines in the watch after the close (no send yet)
    /// and in the watch after the link returned.
    dials: [usize; 2],
    /// What B's send to A answered while the link was down, and how long
    /// the answer took; `None` when nothing was sent.
    sent: Option<(Result<EndpointId, TransportError>, Duration)>,
    /// Whether B's gate scheduled a retry for A while the link was down.
    retry_scheduled: bool,
    /// What a send from B answered after the link was lost a second
    /// time, once both watches were read: `PeerUnknown` exactly when B's
    /// book held no address for A, which nothing can add to while the
    /// pair is apart.
    probe: Result<EndpointId, TransportError>,
    /// Whether a dial B's reconnect scheduler made failed in the watch
    /// after the link returned.
    scheduler_dialled: bool,
    /// From A's connection being made to the probe's answer: how long B's
    /// book was seen to keep what it learned on that connection, at least
    /// -- when A's address was withdrawn before the link returned; without
    /// that, the reconnect's Identify may have learned it again.
    probe_after: Duration,
    /// B's log, for a failing assertion.
    log: String,
}

/// The fleet's shape again (only A holds an entry), closed by the link's
/// loss; `send` says whether B's client sends to A while the link is
/// down. When `learnable`, each host also holds a private address on its
/// loopback (`netns::add_unrouted_address`): A's is advertised by its
/// Identify and admitted into B's address book, since B then holds a
/// private listener of the family (ADR-0052 rule 3), and B has no route
/// to it -- an address of A on a network B is not on, as a host's LAN
/// address is to a host at another site. The overlay's own address is
/// never learned: Identify withholds `100.64.0.0/10` and rule 2 refuses
/// it from a peer, so without `learnable` B's book for A stays empty.
/// `watch` is how long each of the two watches lasts. When `withdraw`,
/// A's private address leaves A before the link returns -- waited for
/// until A's own addresses no longer list it, having listed it before --
/// so the reconnect's Identify cannot advertise it again, and what the
/// probe reads is what B learned on the FIRST connection.
async fn after_a_close(
    learnable: bool,
    send: bool,
    watch: Duration,
    withdraw: bool,
) -> AfterAClose {
    if learnable {
        netns::add_unrouted_address(Net::A, "10.99.0.1/24");
        netns::add_unrouted_address(Net::B, "10.88.0.2/24");
    }
    let (_base, mut a, mut b) = hosts_with(true, false, Listen::Wildcard).await;
    until_both(&a, &b, true, PATIENCE, "connected by A's entry").await;
    let learned = tokio::time::Instant::now();
    let from_b = b.client().await;
    // Identify runs at establishment at both ends; a second is margin.
    tokio::time::sleep(Duration::from_secs(1)).await;
    let dials = |b: &Host| b.log().matches("dial failed").count();
    let connected = dials(&b);

    netns::overlay_down();
    until_both(&a, &b, false, CLOSE, "both closed on the link's loss").await;
    tokio::time::sleep(watch).await;
    let closed = dials(&b);

    let answered = if send {
        let started = tokio::time::Instant::now();
        let answer = from_b.send_once(&a.peer, id(1), "after the close").await;
        Some((answer, started.elapsed()))
    } else {
        None
    };
    // The send's failed dial is logged with its reply already sent, by
    // another path than the reply's: waited for, then counted, so the
    // send's own line is never read as one the link's return started.
    // A send answered at once dialled nothing, and nothing is awaited.
    // The wait reads `retry scheduled` as "its `dial failed` is logged":
    // the runtime pushes a failed dial's event in the turn that settles
    // it and drains the gate's retry note at the top of the next
    // (`runtime/mod.rs`, `drain_notes`), and composition logs them in
    // that order. A runtime that drained the note first would break
    // this reading, and the watch's below.
    if let Some((Err(TransportError::PeerUnreachable), _)) = answered {
        until_logged(&b, "retry scheduled").await;
    }
    let before_up = dials(&b);
    let retry_scheduled = b.log().contains("retry scheduled");

    if withdraw {
        assert!(learnable, "only a learned address is withdrawn");
        assert!(a.lists_own(LEARNED_A).await, "A never listed {LEARNED_A}");
        netns::remove_unrouted_address(Net::A, "10.99.0.1/24");
        let deadline = tokio::time::Instant::now() + PATIENCE;
        while a.lists_own(LEARNED_A).await {
            assert!(
                tokio::time::Instant::now() < deadline,
                "A still lists {LEARNED_A}\nA:\n{}",
                a.log()
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    // A redials by its entry once the link returns; B's dials in the
    // watch after that are what the link's return started at B.
    netns::overlay_up();
    until_both(&a, &b, true, PATIENCE, "A redialled once the link returned").await;
    // The watch, ended early by the line a scheduler dial's failure
    // writes (a failed dial's own `origin` is the one that dialled),
    // which by the order above follows that dial's `dial failed`.
    let deadline = tokio::time::Instant::now() + watch;
    while tokio::time::Instant::now() < deadline && !b.log().contains(SCHEDULER_DIAL) {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let returned = dials(&b) - before_up;
    let scheduler_dialled = b.log().contains(SCHEDULER_DIAL);

    netns::overlay_down();
    until_both(&a, &b, false, CLOSE, "both closed on the second loss").await;
    let probe = from_b
        .send_once(&a.peer, id(2), "after the second close")
        .await;
    let probe_after = learned.elapsed();
    netns::overlay_up();
    let log = b.log();

    drop(from_b);
    a.stop().await;
    b.stop().await;
    AfterAClose {
        dials: [closed - connected, returned],
        sent: answered,
        retry_scheduled,
        probe,
        scheduler_dialled,
        probe_after,
        log,
    }
}

/// The line B's gate writes when a dial the reconnect scheduler made
/// fails: the retry is rescheduled under the failed dial's own origin,
/// and a send's dial is `manual`.
const SCHEDULER_DIAL: &str = "origin=\"connection_manager\"";

/// Wait, within the patience, until `host`'s log holds `line`.
async fn until_logged(host: &Host, line: &str) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while !host.log().contains(line) {
        assert!(
            tokio::time::Instant::now() < deadline,
            "{line:?} never logged\n{}",
            host.log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// How soon "at once" is: a send with nothing to dial is answered by the
/// runtime's own book, with no socket opened -- milliseconds measured;
/// the bound is load margin, far under the send's dial horizon (10 s).
const AT_ONCE: Duration = Duration::from_secs(2);

const NO_ADDRESS_AFTER_A_CLOSE: &str =
    "the_side_with_no_address_never_dials_and_its_send_is_answered_peer_unknown_at_once";

/// `CONNECTIVITY.md` §14's sentence on the hold, measured where it holds:
/// B never learned an address for A, so after the close it dials nothing
/// -- neither in the watch after it nor when the link returns -- and its
/// send is answered `PeerUnknown` at once. The control for the two cases
/// below: the same hosts and close, with no address B could learn.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_side_with_no_address_never_dials_and_its_send_is_answered_peer_unknown_at_once() {
    if !netns::in_overlay(NO_ADDRESS_AFTER_A_CLOSE) {
        return;
    }
    let seen = after_a_close(false, true, WATCH, false).await;
    let (answer, took) = seen.sent.as_ref().expect("sent");
    assert!(
        matches!(answer, Err(TransportError::PeerUnknown)) && *took < AT_ONCE,
        "{seen:?}"
    );
    assert_eq!(seen.dials, [0, 0], "{}", seen.log);
    assert!(!seen.retry_scheduled, "{}", seen.log);
    assert!(
        matches!(seen.probe, Err(TransportError::PeerUnknown)),
        "{seen:?}"
    );
}

const LEARNED_NO_SEND: &str = "the_side_that_learned_an_address_dials_nothing_until_it_sends";

/// B learned A's private address from A's Identify, and sends nothing:
/// a close schedules no retry (`record_connection_closed` releases the
/// slot and nothing else), so B dials nothing after the close, nor when
/// the link returns -- the network addition lifts a held-off peer's
/// backoff, and B holds none for A. The probe -- a send after a second
/// loss, once both watches are read, answered `PeerUnreachable`, which
/// an empty book answers `PeerUnknown` (the first case) -- shows B held
/// an address for A by the SECOND close, and no more: it is read after
/// the watches, since a send would start the retries they look for.
/// That B has learned it within the first connection's second, before
/// the first close and so through both watches, is the case below's
/// evidence (its first send, before the link returns, is answered
/// `PeerUnreachable`), not this run's. The case below is also the
/// positive control that the dial count is live in this shape.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_side_that_learned_an_address_dials_nothing_until_it_sends() {
    if !netns::in_overlay(LEARNED_NO_SEND) {
        return;
    }
    let seen = after_a_close(true, false, WATCH, false).await;
    assert_eq!(seen.dials, [0, 0], "{}", seen.log);
    assert!(!seen.retry_scheduled, "{}", seen.log);
    assert!(
        matches!(seen.probe, Err(TransportError::PeerUnreachable)),
        "B never learned A's address\n{seen:?}"
    );
}

const LEARNED_SEND: &str = "the_side_that_learned_an_address_dials_it_on_a_send_and_retries";

/// B learned A's private address, and its client sends to A after the
/// close: the send is not answered `PeerUnknown` -- B's book holds an
/// address, so the runtime dials it once (`DIRECT.md`'s usable-candidate
/// case) and answers `PeerUnreachable` when the dial fails. That failure
/// schedules a retry like any dial's (30 s, ADR-0011 A 2026-11-14),
/// so from the send on B redials A from its book: here the link's return
/// lifts the backoff and the scheduler dials at once. An unrouted
/// address fails in milliseconds; one the network drops silently is
/// [`a_send_to_a_learned_address_the_network_drops_is_answered_at_the_send_horizon`]'s,
/// and one that is routed
/// [`a_send_to_a_learned_address_that_is_routed_reconnects_the_pair`]'s.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_side_that_learned_an_address_dials_it_on_a_send_and_retries() {
    if !netns::in_overlay(LEARNED_SEND) {
        return;
    }
    let seen = after_a_close(true, true, WATCH, false).await;
    let (answer, _) = seen.sent.as_ref().expect("sent");
    assert!(
        matches!(answer, Err(TransportError::PeerUnreachable)),
        "{seen:?}"
    );
    assert_eq!(seen.dials[0], 0, "no dial before the send\n{}", seen.log);
    assert!(seen.retry_scheduled, "{}", seen.log);
    // The scheduler's own dial, told apart from the send's by the origin
    // its failure is rescheduled under, and counted: the live control for
    // the zero counts of the two cases above.
    assert!(
        seen.scheduler_dialled && seen.dials[1] >= 1,
        "a retry when the link returned\n{seen:?}"
    );
}

/// A's private address, the one B learns from A's Identify.
const LEARNED_A: Ipv4Addr = Ipv4Addr::new(10, 99, 0, 1);

/// What B's network does with A's learned address once the pair is
/// apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LearnedPath {
    /// Routed to A over [`netns::second_link`], and every packet B sends
    /// there dropped by B's own filter, with no answer and no error
    /// ([`netns::drop_outbound`]).
    Dropped,
    /// Routed to A over [`netns::second_link`], and delivered.
    Routed,
}

/// What [`over_a_learned_path`] saw.
#[derive(Debug)]
struct OverALearnedPath {
    /// B's `dial failed` lines in the watch after the close, before the
    /// path existed and before the send.
    dials_before: usize,
    /// What B's send to A answered.
    answer: Result<EndpointId, TransportError>,
    /// How long the answer took, from the moment before the send.
    took: Duration,
    /// Packets B's filter dropped on their way to A's learned address,
    /// for [`LearnedPath::Dropped`]: read after the answer.
    drops: Option<u64>,
    /// Whether the message reached A's client.
    landed: bool,
    /// B's log, for a failing assertion.
    log: String,
}

/// [`after_a_close`]'s shape with a send, except that A's learned
/// address is given a PATH from B once the pair is apart: the overlay's
/// link lost, both ends closed, B's watch read (B dials nothing, as the
/// cases above show), then [`netns::second_link`] made with B's route
/// to A's `10.99.0.0/24`, and -- for [`LearnedPath::Dropped`] -- B's
/// filter dropping all it sends to [`LEARNED_A`], put in before the link
/// so no packet gets through first. B's book for A holds [`LEARNED_A`]
/// alone: the overlay's address is never learned, and the second link's
/// addresses did not exist while A's Identify ran. A cannot reach B over
/// it either: A's book holds its entry, on the lost overlay, and B's
/// own private address, which nothing routes. So whatever reconnects
/// the pair is B's send dialling the learned address.
async fn over_a_learned_path(path: LearnedPath) -> OverALearnedPath {
    netns::add_unrouted_address(Net::A, "10.99.0.1/24");
    netns::add_unrouted_address(Net::B, "10.88.0.2/24");
    let (_base, mut a, mut b) = hosts_with(true, false, Listen::Wildcard).await;
    until_both(&a, &b, true, PATIENCE, "connected by A's entry").await;
    let mut at_a = a.client().await;
    let from_b = b.client().await;
    // Identify runs at establishment at both ends; a second is margin.
    tokio::time::sleep(Duration::from_secs(1)).await;
    let dials = |b: &Host| b.log().matches("dial failed").count();
    let connected = dials(&b);

    netns::overlay_down();
    until_both(&a, &b, false, CLOSE, "both closed on the link's loss").await;
    tokio::time::sleep(WATCH).await;
    let dials_before = dials(&b) - connected;

    if path == LearnedPath::Dropped {
        netns::drop_outbound(Net::B, LEARNED_A);
    }
    netns::second_link("10.99.0.0/24");
    let started = tokio::time::Instant::now();
    let answer = from_b
        .send_once(&a.peer, id(1), "over the learned path")
        .await;
    let took = started.elapsed();
    let drops = (path == LearnedPath::Dropped).then(|| netns::outbound_drops(Net::B));
    let landed = answer.is_ok()
        && at_a
            .pump_until(PATIENCE, |r| {
                r.inbound
                    .iter()
                    .any(|m| !m.broadcast && m.message_id == id(1))
            })
            .await;
    let log = b.log();

    drop((at_a, from_b));
    a.stop().await;
    b.stop().await;
    OverALearnedPath {
        dials_before,
        answer,
        took,
        drops,
        landed,
        log,
    }
}

/// The send's dial horizon and the IPC request's default deadline, which
/// are the same 10 s (`TRANSPORT.md`'s command deadline;
/// `held_sends::SEND_DIAL_HORIZON_MS`, the IPC server's profile default)
/// -- and so is the handshake timeout the Swarm's dial runs under: no
/// answer to a send whose dial gets no reply can come sooner.
const SEND_HORIZON: Duration = Duration::from_secs(10);

const LEARNED_DROPPED: &str =
    "a_send_to_a_learned_address_the_network_drops_is_answered_at_the_send_horizon";

/// B learned A's private address, and after the close the network
/// carries B's packets toward it and drops them silently: B's send
/// dials it once, the dial gets no answer, and the send is answered at
/// the 10 s horizon -- `Timeout` when the request's deadline passes
/// first, `PeerUnreachable` when the held send's horizon or the dial's
/// handshake timeout does; all three are 10 s, so either answer is the
/// rule and neither comes sooner. The drop counter is the reading that
/// B dialled the learned address at all (an unrouted address would be
/// refused by B's own routing before the filter, and count nothing).
/// The control is the next case: the same path without the drop.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_send_to_a_learned_address_the_network_drops_is_answered_at_the_send_horizon() {
    if !netns::in_overlay(LEARNED_DROPPED) {
        return;
    }
    let seen = over_a_learned_path(LearnedPath::Dropped).await;
    record(
        "learned_dropped.txt",
        &format!(
            "answer {:?} after {:.3?}; drops {:?}; landed {}\n",
            seen.answer, seen.took, seen.drops, seen.landed
        ),
    );
    assert_eq!(seen.dials_before, 0, "{}", seen.log);
    assert!(
        matches!(
            seen.answer,
            Err(TransportError::Timeout | TransportError::PeerUnreachable)
        ),
        "{seen:?}"
    );
    assert!(
        seen.took >= SEND_HORIZON && seen.took < SEND_HORIZON + AT_ONCE,
        "answered after {:?}, not at the {SEND_HORIZON:?} horizon\n{seen:?}",
        seen.took
    );
    assert!(
        seen.drops.is_some_and(|n| n > 0),
        "B's dial never reached the drop\n{seen:?}"
    );
}

const LEARNED_ROUTED: &str = "a_send_to_a_learned_address_that_is_routed_reconnects_the_pair";

/// The same, the learned address routed and delivered: B's send dials
/// it, the dial connects, and the send is accepted by A's endpoint and
/// lands at A's client, from B -- the pair reconnected by B's send over
/// the one route B's book held, with no static entry for A and nothing
/// else able to dial (the harness above). The control for the case
/// above, whose drop is the only difference.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_send_to_a_learned_address_that_is_routed_reconnects_the_pair() {
    if !netns::in_overlay(LEARNED_ROUTED) {
        return;
    }
    let seen = over_a_learned_path(LearnedPath::Routed).await;
    record(
        "learned_routed.txt",
        &format!(
            "answer {:?} after {:.3?}; drops {:?}; landed {}\n",
            seen.answer, seen.took, seen.drops, seen.landed
        ),
    );
    assert_eq!(seen.dials_before, 0, "{}", seen.log);
    assert!(seen.answer.is_ok(), "{seen:?}");
    assert!(
        seen.took < SEND_HORIZON,
        "answered after {:?}\n{seen:?}",
        seen.took
    );
    assert!(
        seen.landed,
        "the message never reached A's client\n{seen:?}"
    );
}

const LEARNED_LONG_WATCH: &str =
    "the_side_that_learned_an_address_dials_nothing_through_a_long_watch_and_keeps_it";

/// How long each watch of the hand-run case lasts: past the retry
/// ceiling (30 s, `RETRY_CEILING_MS`), the Swarm's idle timeout (60 s)
/// and Identify's interval (5 min, the crate's default), each a timer
/// that could start a dial or end what B learned if one were tied to it.
const LONG_WATCH: Duration = Duration::from_secs(360);

/// [`the_side_that_learned_an_address_dials_nothing_until_it_sends`]
/// with each watch [`LONG_WATCH`] instead of 5 s: B dials nothing in six
/// minutes after the close nor in six after the link returns, and the
/// probe, sent after both, is still answered `PeerUnreachable`. A's
/// address left A before the link returned (`withdraw`), so the
/// reconnect's Identify could not advertise it again: the entry the probe
/// reads is the one B learned on the first connection, more than twelve
/// minutes earlier. The book has no age at which an entry leaves
/// (`connection_manager.rs`: an entry leaves by an operator's removal,
/// a permanent dial failure, eviction at the per-peer bound, its
/// peer's retirement from trust, or a restart, the book being held in
/// memory alone), so this is a figure for the record and not a bound.
/// Run by hand: twelve minutes and more. Each run is recorded under
/// `tests/automated-client/runs/`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "two watches of six minutes, run by hand and recorded under tests/automated-client/runs/"]
async fn the_side_that_learned_an_address_dials_nothing_through_a_long_watch_and_keeps_it() {
    if !netns::in_overlay_within(LEARNED_LONG_WATCH, Duration::from_mins(20)) {
        return;
    }
    let seen = after_a_close(true, false, LONG_WATCH, true).await;
    record(
        "learned_long_watch.txt",
        &format!(
            "watch {LONG_WATCH:?} each; dials {:?}; retry scheduled {}; probe {:?} \
             {:.2?} after the first connection\n",
            seen.dials, seen.retry_scheduled, seen.probe, seen.probe_after
        ),
    );
    assert_eq!(seen.dials, [0, 0], "{}", seen.log);
    assert!(!seen.retry_scheduled, "{}", seen.log);
    assert!(
        matches!(seen.probe, Err(TransportError::PeerUnreachable)),
        "B no longer held A's address\n{seen:?}"
    );
}

const LONG_OUTAGE: &str =
    "after_a_long_outage_the_side_with_the_entry_reconnects_within_30_s_of_the_return";

/// How long B's daemon is down: the 2026-11-14 run's outage, which on
/// the 30 s .. 5 min ladder then in force reached its ceiling and
/// reconnected 272 s after B's return
/// (`runs/2026-11-14-long-outage.md`).
const OUTAGE: Duration = Duration::from_secs(480);

/// The most that may pass between one failed attempt's settlement and
/// the next attempt's start, the scheduler's tick included: the owner's
/// word of 2026-11-14 (ADR-0011 A 2026-11-14; `RETRY_CEILING_MS`).
const BOUND: Duration = Duration::from_secs(30);

/// A hand-run case's figures, as `name` beside the test binary, since
/// the inner run's output is not shown on a pass: what A's log shows of
/// the outage, or what B's watches and probe saw.
fn record(name: &str, text: &str) {
    let path = std::env::current_exe()
        .expect("the test binary's path")
        .with_file_name(name);
    std::fs::write(&path, text).expect("the record is written");
}

/// A log line's time of day, in seconds: the subscriber's RFC 3339
/// timestamp, UTC. A run crossing midnight would read wrong; the case
/// lasts under a quarter of an hour.
fn seconds_of_day(line: &str) -> f64 {
    let time = line
        .split_once('T')
        .and_then(|(_, rest)| rest.split_once('Z'))
        .map(|(time, _)| time)
        .expect("a timestamped line");
    time.split(':')
        .map(|f| f.parse::<f64>().expect("a time field"))
        .fold(0.0, |acc, f| acc * 60.0 + f)
}

/// The fleet's shape (only A holds an entry), with B's DAEMON stopped
/// rather than the link: A's dials reach B's namespace and are refused
/// there, nothing changes in A's network, so no network change lifts A's
/// backoff. A redials by its entry every 30 s; after the outage B
/// starts again on the same port, never dials A (it holds no entry), and
/// the pair reconnects when A's next retry falls due -- so how long that
/// takes is what is left of the 30 s A is waiting out, at most all of
/// it. Run by hand: eight minutes down; each run is recorded under
/// `tests/automated-client/runs/`. The bound itself is pinned without a
/// person by `crates/transport/libp2p/tests/reconnect.rs`'s
/// `a_peer_down_past_several_steps_is_redialled_within_30_s_of_its_return`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "an outage of eight minutes, run by hand and recorded under tests/automated-client/runs/"]
async fn after_a_long_outage_the_side_with_the_entry_reconnects_within_30_s_of_the_return() {
    // The outage, the ceiling and the patience, and margin: past the
    // harness's default deadline on purpose.
    if !netns::in_overlay_within(LONG_OUTAGE, Duration::from_mins(20)) {
        return;
    }
    let (_base, mut a, mut b) = hosts_with(true, false, Listen::Wildcard).await;
    until_both(&a, &b, true, PATIENCE, "connected by A's entry").await;
    let before = a.log().len();

    b.stop().await;
    let down = tokio::time::Instant::now();
    let deadline = down + CLOSE;
    while a.connected_to(&b.peer).await {
        assert!(
            tokio::time::Instant::now() < deadline,
            "A saw B go\n{}",
            a.log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    tokio::time::sleep_until(down + OUTAGE).await;
    let during = a.log()[before..].to_owned();

    b.start().await;
    let back = tokio::time::Instant::now();
    until_both(
        &a,
        &b,
        true,
        BOUND + PATIENCE,
        "reconnected within 30 s of B's return",
    )
    .await;
    let took = back.elapsed();

    let after = a.log()[before + during.len()..].to_owned();
    let lines = |log: &str, what: &str| -> Vec<String> {
        log.lines()
            .filter(|l| l.contains(what))
            .map(str::to_owned)
            .collect()
    };
    let delays: Vec<u64> = lines(&during, "retry scheduled")
        .iter()
        .filter_map(|l| {
            l.split_whitespace()
                .find_map(|f| f.strip_prefix("delay_ms="))
                .and_then(|n| n.parse().ok())
        })
        .collect();
    record(
        "long_outage.txt",
        &format!(
            "outage {OUTAGE:?}, reconnected {took:?} after B's return\n\
         retry delays during the outage (ms): {delays:?}\n\
         reconnect refusals during the outage: {}\n\
         -- A's dial lines during the outage --\n{}\n\
         -- A's dial and connect lines after B's return --\n{}\n",
            lines(&during, "reconnect refused").len(),
            lines(&during, "dial failed")
                .iter()
                .chain(lines(&during, "retry scheduled").iter())
                .cloned()
                .collect::<Vec<_>>()
                .join("\n"),
            after
                .lines()
                .filter(|l| l.contains("dial failed")
                    || l.contains("retry scheduled")
                    || l.contains("peer connected"))
                .collect::<Vec<_>>()
                .join("\n"),
        ),
    );

    // A WENT ON REDIALLING through the outage every 30 s, however many
    // had failed: sixteen dials in 480 s, where the ladder this replaced
    // made five. Every step 30 s because B is stopped as soon as the pair
    // is connected: a connection that held under 30 s starts no loss
    // ladder (ADR-0011 A 2026-11-17), whose short steps would otherwise
    // come first.
    assert!(
        delays.len() >= 15 && delays.iter().all(|d| *d == 30_000),
        "{delays:?}\n{during}"
    );
    // And no wait between a failure's settlement and the next failure
    // passed the bound, read from A's own log: a failed dial's line is
    // its settlement, and the next one is its successor's start plus a
    // refusal from B's namespace, milliseconds.
    let failed: Vec<f64> = lines(&during, "dial failed")
        .iter()
        .map(|l| seconds_of_day(l))
        .collect();
    let gaps: Vec<f64> = failed.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(
        gaps.iter().all(|g| *g <= BOUND.as_secs_f64() + 0.25),
        "a wait passed 30 s: {gaps:?}\n{during}"
    );
    // B'S RETURN LIFTS NOTHING: the pair reconnects when the retry the
    // last failure scheduled falls due, not when B is back -- B holds no
    // entry, and nothing in A's network changed. Read from A's own log:
    // its connect is the retry's moment, within a second.
    let last_failure = lines(&during, "retry scheduled")
        .last()
        .map(|l| seconds_of_day(l))
        .expect("a retry scheduled");
    let connected = lines(&after, "peer connected")
        .first()
        .map(|l| seconds_of_day(l))
        .expect("A logged the reconnect");
    let due = last_failure + BOUND.as_secs_f64();
    assert!(
        (connected - due).abs() < 1.0,
        "reconnected at the retry's moment: due {due}, connected {connected}\n{after}"
    );
    // THE OWNER'S WORD: within 30 s of B's return, plus the dial itself.
    assert!(took <= BOUND + Duration::from_secs(1), "{took:?}");

    a.stop().await;
    b.stop().await;
}

/// Now, in milliseconds since the Unix epoch: the clock the gate's
/// `backoff_until` is read on (`PeerGateView`).
fn wall_ms() -> u64 {
    u64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("after the epoch")
            .as_millis(),
    )
    .expect("fits")
}

/// Two hosts with A's entry for B, and B's for A when `b_entry`;
/// connected; then B's DAEMON stopped -- the link stays up, so nothing
/// changes in A's network and no network addition lifts A's backoff
/// later (ADR-0011 A 2026-10-09) -- until A's gate holds B in a dial
/// backoff its failed redial set; then B started again, on another port
/// when `moved`. Returns the hosts and the backoff A held when B was
/// started.
async fn far_end_returns(b_entry: bool, moved: bool) -> (tempfile::TempDir, Host, Host, u64) {
    let (base, a, mut b) = hosts_with(true, b_entry, Listen::Wildcard).await;
    until_both(&a, &b, true, PATIENCE, "connected").await;
    b.stop().await;
    let deadline = tokio::time::Instant::now() + PATIENCE;
    let held = loop {
        let row = a.gate(&b.peer).await.expect("A's gate lists B");
        if let (false, Some(until)) = (row.connected, row.backoff_until) {
            break until;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "A's redial of B never failed into a backoff: {row:?}\n{}",
            a.log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    if moved {
        b.move_port(&a, b_entry);
    }
    b.start().await;
    // The watches below need the backoff still running once B is up;
    // the start takes well under a second here.
    assert!(
        held > wall_ms() + 10_000,
        "B's start outlasted A's backoff: {held}, now {}",
        wall_ms()
    );
    (base, a, b, held)
}

/// How long after a backoff's end its retry may connect: the scheduler
/// wakes at the earliest due retry (ADR-0011 A 2026-11-14), the dial
/// crosses one link in milliseconds, and the rest is the watch's 100 ms
/// polling and an admin read, with load margin.
const RETRY_MARGIN_MS: u64 = 2_000;

/// How far two readings of one backoff may differ: the row reports a
/// monotonic deadline on the wall clock, converted at each read, and two
/// reads of one backoff were measured 1 ms apart.
const JITTER_MS: u64 = 50;

/// Wait, within `patience`, until A holds a connection to B, and return
/// the wall clock then.
async fn until_a_connected(a: &Host, b: &Host, patience: Duration, what: &str) -> u64 {
    let deadline = tokio::time::Instant::now() + patience;
    while !a.connected_to(&b.peer).await {
        assert!(
            tokio::time::Instant::now() < deadline,
            "{what} within {patience:?}\nA:\n{}\nB:\n{}",
            a.log(),
            b.log()
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    wall_ms()
}

const RETURNS_AND_DIALS: &str = "a_far_end_that_returns_and_dials_this_side_lifts_its_backoff";

/// `CONNECTIVITY.md` §12 (A 2026-10-06): "a successful inbound
/// connection from a peer resets that peer's dial backoff". B holds an
/// entry for A, so when B's daemon returns it dials A; A, holding B in
/// the backoff its failed redial set, retains that inbound. The pair is
/// connected before A's backoff would have run out, and A's gate row for
/// B, read once they are connected, carries no backoff. Between two
/// namespaces, the unit test's claim
/// (`a_retained_inbound_lifts_the_peers_backoff_and_a_refused_one_does_not`,
/// `runtime/dialing.rs`). The control is the case below: the same
/// return without B's dial lifts nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_far_end_that_returns_and_dials_this_side_lifts_its_backoff() {
    if !netns::in_overlay(RETURNS_AND_DIALS) {
        return;
    }
    let (_base, mut a, mut b, held) = far_end_returns(true, false).await;
    let at = until_a_connected(&a, &b, Duration::from_secs(10), "B's dial reached A").await;
    assert!(
        at < held,
        "connected at {at}, after A's backoff ran out at {held}"
    );
    let row = a.gate(&b.peer).await.expect("A's gate lists B");
    assert_eq!(
        row.backoff_until,
        None,
        "the retained inbound left A's backoff standing: {row:?}\n{}",
        a.log()
    );
    // And it is the pair's connection: A's client reaches B over it.
    let mut from_a = a.client().await;
    let mut at_b = b.client().await;
    lands(&mut from_a, &mut at_b, (&a, &b), 1, "a to b, over B's dial").await;

    drop((from_a, at_b));
    a.stop().await;
    b.stop().await;
}

const RETURNS_SILENT: &str =
    "a_far_end_that_returns_without_dialling_lifts_nothing_and_waits_for_the_retry";

/// The control for the case above: B holds no entry for A and dials
/// nothing when it returns, so A's backoff stands -- A's row keeps it and
/// the pair stays apart, watched until a second before it runs out -- and
/// the pair reconnects at A's retry, due at the backoff's end, 30 s after
/// the failure that set it (ADR-0011 A 2026-11-14), within
/// `RETRY_MARGIN_MS` of it. The case above passing beside this one is B's
/// dial lifting the backoff, not B's return.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_far_end_that_returns_without_dialling_lifts_nothing_and_waits_for_the_retry() {
    if !netns::in_overlay(RETURNS_SILENT) {
        return;
    }
    let (_base, mut a, mut b, held) = far_end_returns(false, false).await;
    while wall_ms() + 1_000 < held {
        let row = a.gate(&b.peer).await.expect("A's gate lists B");
        assert!(
            !row.connected
                && row
                    .backoff_until
                    .is_some_and(|until| until.abs_diff(held) <= JITTER_MS),
            "B's return alone moved A's gate from a backoff until {held}: {row:?}\n{}",
            a.log()
        );
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    // The lower bound is the watch above, which held the pair apart
    // until a second before the backoff's end; this is the upper one: the
    // reconnect is the retry due at that end, not a later round.
    let at = until_a_connected(&a, &b, PATIENCE, "A's retry reached B").await;
    assert!(
        at <= held + RETRY_MARGIN_MS,
        "connected at {at}, past A's retry due at {held}\n{}",
        a.log()
    );

    a.stop().await;
    b.stop().await;
}

const MOVED_AND_DIALS: &str =
    "a_far_end_that_returns_on_another_address_and_dials_this_side_is_reached";

/// B returns on another address -- another port in its namespace; A's
/// entry still names the old one, and the overlay's address is never
/// learned from Identify (it withholds `100.64.0.0/10`), so A holds no
/// route to B's new address -- and B, holding an entry for A, dials A.
/// A retains the inbound whatever its stale route earned: the pair
/// connects before A's backoff ran out, the backoff is lifted, and a
/// message goes each way over B's connection. The control is the case
/// below: the same move without B's dial is never reached.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_far_end_that_returns_on_another_address_and_dials_this_side_is_reached() {
    if !netns::in_overlay(MOVED_AND_DIALS) {
        return;
    }
    let (_base, mut a, mut b, held) = far_end_returns(true, true).await;
    let at = until_a_connected(&a, &b, Duration::from_secs(10), "B's dial reached A").await;
    assert!(
        at < held,
        "connected at {at}, after A's backoff ran out at {held}"
    );
    let row = a.gate(&b.peer).await.expect("A's gate lists B");
    assert_eq!(row.backoff_until, None, "{row:?}\n{}", a.log());
    let mut from_a = a.client().await;
    let mut from_b = b.client().await;
    lands(&mut from_a, &mut from_b, (&a, &b), 1, "a to b, moved").await;
    lands(&mut from_b, &mut from_a, (&b, &a), 2, "b to a, moved").await;

    drop((from_a, from_b));
    a.stop().await;
    b.stop().await;
}

const MOVED_SILENT: &str =
    "a_far_end_that_returns_on_another_address_without_dialling_is_never_reached";

/// The control for the case above: B returns on another port with no
/// entry for A. A's retry falls due and dials the address its entry
/// names, which B no longer listens on, and fails -- the dial count is
/// the live reading that A was trying -- and the pair stays apart
/// through it: A holds no other route to B, and nothing in this
/// deployment would give it one. This is the deployment's limit, not a
/// defect: a far end that moves and dials nothing is reached only once
/// this side's entry names its new address.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_far_end_that_returns_on_another_address_without_dialling_is_never_reached() {
    if !netns::in_overlay(MOVED_SILENT) {
        return;
    }
    let (_base, mut a, mut b, held) = far_end_returns(false, true).await;
    let failed = |a: &Host| a.log().matches("dial failed").count();
    let before = failed(&a);
    // Past A's retry, with margin for the dial and its refusal.
    while wall_ms() < held + 5_000 {
        assert!(
            !a.connected_to(&b.peer).await && !b.connected_to(&a.peer).await,
            "the moved far end was reached\nA:\n{}\nB:\n{}",
            a.log(),
            b.log()
        );
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    assert!(
        failed(&a) > before,
        "A never redialled its stale entry\n{}",
        a.log()
    );

    a.stop().await;
    b.stop().await;
}

const RESTART: &str = "a_restart_of_the_far_daemon_measured_from_its_return";

/// A measurement's message id, numbered past what a `u8` holds.
fn numbered(n: u32) -> MessageId {
    let mut bytes = [0x5a; 16];
    bytes[..4].copy_from_slice(&n.to_be_bytes());
    MessageId::from_bytes(bytes)
}

fn answer(outcome: &Result<EndpointId, TransportError>) -> String {
    match outcome {
        Ok(_) => "Accepted".to_owned(),
        Err(e) => format!("{e:?}"),
    }
}

/// Consecutive equal answers folded into one line each: the first and
/// last time, in milliseconds from the phase's mark, and the count.
fn folded<T: std::fmt::Display>(samples: &[(T, String)]) -> String {
    let mut out = Vec::new();
    let mut i = 0;
    while i < samples.len() {
        let mut j = i;
        while j + 1 < samples.len() && samples[j + 1].1 == samples[i].1 {
            j += 1;
        }
        out.push(format!(
            "  {}..{} ms: {} x{}",
            samples[i].0,
            samples[j].0,
            samples[i].1,
            j - i + 1
        ));
        i = j + 1;
    }
    out.join("\n")
}

/// `later - earlier` in milliseconds, negative when `later` came first.
fn signed_ms(later: tokio::time::Instant, earlier: tokio::time::Instant) -> i128 {
    let ms = |d: Duration| i128::try_from(d.as_millis()).expect("ms");
    if later >= earlier {
        ms(later - earlier)
    } else {
        -ms(earlier - later)
    }
}

/// A measurement, not a pass/fail case: B's daemon restarts while A
/// holds a connection to it, and A's client sends to B's endpoint
/// throughout -- pausing 50 ms (`J174_DRAIN_MS`) after each answer,
/// from `J174_DRAIN_LEAD_MS`
/// (default 0) before B's `SIGTERM` until it exits (B's drain), while
/// B's client reads; every 10 s through the outage; and every 250 ms from B's
/// return until a send is accepted and two seconds past it. B's client
/// re-opens its session at once: it retries from B's exit. Read from the
/// environment: `J174_HOLD_S`, how long the connection holds before B's
/// `SIGTERM` (default 0; past 30 s its loss starts ADR-0011's loss
/// ladder); `J174_OUTAGE_S`, how long B stays down past its exit
/// (default 0, a restart), and `J174_B`: `silent` (B holds no entry for A
/// and sends nothing), `sends` (no entry, and B's client sends to A as
/// soon as it leases) or `entry` (B holds an entry for A, so its daemon
/// dials A as it starts, and its client sends to A as soon as it
/// leases). Run by hand, with `INTERWEAVE_PACKAGE_BIN` for a released
/// archive's programs; the record is written beside the test binary and
/// kept under `tests/automated-client/runs/`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "a measurement of minutes, run by hand and recorded under tests/automated-client/runs/"]
#[allow(clippy::too_many_lines)]
async fn a_restart_of_the_far_daemon_measured_from_its_return() {
    if !netns::in_overlay_within(RESTART, Duration::from_mins(20)) {
        return;
    }
    let outage = Duration::from_secs(
        std::env::var("J174_OUTAGE_S")
            .ok()
            .map_or(0, |s| s.parse().expect("seconds")),
    );
    let lead = Duration::from_millis(
        std::env::var("J174_DRAIN_LEAD_MS")
            .ok()
            .map_or(0, |s| s.parse().expect("milliseconds")),
    );
    let hold = Duration::from_secs(
        std::env::var("J174_HOLD_S")
            .ok()
            .map_or(0, |s| s.parse().expect("seconds")),
    );
    let drain_every = Duration::from_millis(
        std::env::var("J174_DRAIN_MS")
            .ok()
            .map_or(50, |s| s.parse().expect("milliseconds")),
    );
    let variant = std::env::var("J174_B").unwrap_or_else(|_| "silent".to_owned());
    let (b_entry, b_sends) = match variant.as_str() {
        "silent" => (false, false),
        "sends" => (false, true),
        "entry" => (true, true),
        other => panic!("J174_B is silent, sends or entry, not {other}"),
    };
    let (_base, mut a, mut b) = hosts_with(true, b_entry, Listen::Wildcard).await;
    until_both(&a, &b, true, PATIENCE, "connected").await;
    let mut from_a = a.client().await;
    let mut at_b = b.client().await;
    lands(&mut from_a, &mut at_b, (&a, &b), 1, "before the restart").await;
    // How long the connection holds before B's stop: past 30 s, its loss
    // starts the loss ladder (ADR-0011 A 2026-11-17).
    tokio::time::sleep(hold).await;
    let before = a.log().len();

    // B's drain: A's client sends, pausing `drain_every` after each
    // answer, from `lead` before B's SIGTERM until B's process has exited,
    // from a task of its own, while B's client reads; each answer is
    // stamped from the SIGTERM.
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let sender = {
        let stop = stop.clone();
        let b_peer = b.peer.clone();
        tokio::spawn(async move {
            let mut sent = Vec::new();
            let mut n = 0_u32;
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                n += 1;
                let at = tokio::time::Instant::now();
                let outcome = from_a
                    .send_once(&b_peer, numbered(n), "across the drain")
                    .await;
                sent.push((at, numbered(n), outcome));
                tokio::time::sleep(drain_every).await;
            }
            (from_a, sent, n)
        })
    };
    let lead_until = tokio::time::Instant::now() + lead;
    while tokio::time::Instant::now() < lead_until {
        let _ = at_b.pump(Duration::from_millis(1)).await;
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    let pid = b.daemon.as_ref().expect("running").child.id();
    let status = std::process::Command::new("kill")
        .args(["-TERM", &pid.to_string()])
        .status()
        .expect("kill runs");
    assert!(status.success(), "SIGTERM sent");
    let term = tokio::time::Instant::now();
    loop {
        let exited = b
            .daemon
            .as_mut()
            .expect("running")
            .child
            .try_wait()
            .expect("a status");
        if let Some(status) = exited {
            assert!(status.success(), "B's clean stop: {status}\n{}", b.log());
            break;
        }
        assert!(term.elapsed() < PATIENCE, "B never exited\n{}", b.log());
        let _ = at_b.pump(Duration::from_millis(1)).await;
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    let exit = tokio::time::Instant::now();
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let (from_a, sent, mut n) = sender.await.expect("the sender task");
    let b_log_before = b.log();
    b.daemon = None;
    let read = |id: &MessageId| at_b.received.inbound.iter().any(|m| m.message_id == *id);
    let drain: Vec<(i128, String)> = sent
        .iter()
        .map(|(at, _, outcome)| (signed_ms(*at, term), answer(outcome)))
        .collect();
    let accepted_before = sent
        .iter()
        .filter(|(at, _, o)| *at < term && o.is_ok())
        .map(|(_, id, _)| *id)
        .collect::<Vec<_>>();
    let drain_accepted = sent
        .iter()
        .filter(|(at, _, o)| *at >= term && o.is_ok())
        .map(|(_, id, _)| *id)
        .collect::<Vec<_>>();
    let lost_before = accepted_before.iter().filter(|id| !read(id)).count();
    let drain_read = drain_accepted.iter().filter(|id| read(id)).count();
    // What B's client library already held at B's exit and the loop above
    // had not yet asked for: read until its session reports the end.
    // Counted apart, so `lost_before` stays the figure the record of
    // 2026-11-17 measured.
    let after_exit = tokio::time::Instant::now() + Duration::from_secs(1);
    while tokio::time::Instant::now() < after_exit && at_b.connected() {
        let _ = at_b.pump(Duration::from_millis(1)).await;
    }
    let read = |id: &MessageId| at_b.received.inbound.iter().any(|m| m.message_id == *id);
    let lost_at_exit = accepted_before
        .iter()
        .chain(&drain_accepted)
        .filter(|id| !read(id))
        .count();
    drop(at_b);

    // B's client re-opens at once: it retries from B's exit, as a client
    // whose daemon went does, and, when told to, sends to A once leased.
    let reopen = {
        let binding = b.home.binding();
        let a_peer = a.peer.clone();
        tokio::spawn(async move {
            let mut client = Client::new(config(), binding);
            client
                .connect(outage + PATIENCE + PATIENCE)
                .await
                .expect("B's client leases again");
            let leased = tokio::time::Instant::now();
            let sent = if b_sends {
                Some(answer(
                    &client
                        .send_once(&a_peer, numbered(0xb000_0000), "B first")
                        .await,
                ))
            } else {
                None
            };
            (client, leased, sent)
        })
    };

    // The outage: A sends every 10 s, and reads its gate's row for B.
    let mut during = Vec::new();
    let mut next = exit;
    while tokio::time::Instant::now() < exit + outage {
        if tokio::time::Instant::now() >= next {
            n += 1;
            let at = exit.elapsed().as_millis();
            let outcome = from_a
                .send_once(&b.peer, numbered(n), "during the outage")
                .await;
            let row = a.gate(&b.peer).await;
            let hold = row
                .as_ref()
                .and_then(|r| r.backoff_until)
                .map(|until| i128::from(until) - i128::from(wall_ms()));
            during.push((
                at,
                format!("{} (A's hold left {hold:?} ms)", answer(&outcome)),
            ));
            next += Duration::from_secs(10);
        }
        tokio::time::sleep_until(next.min(exit + outage)).await;
    }

    // B's return: from the moment its daemon's IPC server answers, so
    // its runtime has started and its listener is bound
    // (`Daemon::serving`). The records under `runs/` dated before
    // 2026-12-03 measured from an earlier mark, the moment both sockets
    // accepted a connect, which can precede the runtime's start.
    b.start().await;
    let back = tokio::time::Instant::now();
    let mut after = Vec::new();
    let mut accepted = Vec::new();
    let mut first_accepted = None;
    let mut first_connected = None;
    let deadline = back + Duration::from_secs(330);
    loop {
        n += 1;
        let at = back.elapsed().as_millis();
        let outcome = from_a
            .send_once(&b.peer, numbered(n), "after the return")
            .await;
        if outcome.is_ok() {
            accepted.push(numbered(n));
            first_accepted.get_or_insert(at);
        }
        after.push((at, answer(&outcome)));
        if first_connected.is_none() && a.connected_to(&b.peer).await {
            first_connected = Some(back.elapsed().as_millis());
        }
        if first_accepted.is_some_and(|f| at > f + 2_000) {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "no send accepted within 330 s of B's return\n{}",
            folded(&after)
        );
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    let (mut at_b, leased, b_sent) = reopen.await.expect("the reopen task");
    let all_read = at_b
        .pump_until(PATIENCE, |r| {
            accepted
                .iter()
                .all(|id| r.inbound.iter().any(|m| m.message_id == *id))
        })
        .await;
    let lost = accepted
        .iter()
        .filter(|id| !at_b.received.inbound.iter().any(|m| m.message_id == **id))
        .count();

    let a_lines = a.log()[before..]
        .lines()
        .filter(|l| {
            [
                "dial failed",
                "retry scheduled",
                "peer connected",
                "peer disconnected",
                "reconnect refused",
            ]
            .iter()
            .any(|w| l.contains(w))
        })
        .map(|l| l.replace(b.peer.as_str(), "<B>"))
        .collect::<Vec<_>>()
        .join("\n");
    let b_lines = b_log_before
        .lines()
        .chain(b.log().lines())
        .filter(|l| {
            [
                "SIGTERM",
                "dial failed",
                "retry scheduled",
                "peer connected",
                "peer disconnected",
                "serving",
                "starting",
            ]
            .iter()
            .any(|w| l.contains(w))
        })
        .map(|l| l.replace(a.peer.as_str(), "<A>"))
        .collect::<Vec<_>>()
        .join("\n");
    let daemons = std::env::var(interweave_test_support::e2e::PACKAGE_BIN)
        .unwrap_or_else(|_| "the workspace's build".to_owned());
    let text = format!(
        "daemons: {daemons}\nvariant {variant}, outage {outage:?} past B's exit, the connection held {hold:?} before the stop\n\
         B's drain: SIGTERM to exit {} ms; A's sends, pausing {drain_every:?} after each answer, from {lead:?} before it, ms from SIGTERM:\n{}\n\
         accepted before the SIGTERM: {}, of them not read by B's client: {lost_before}\n\
         accepted from the SIGTERM on: {}, read by B's client before the exit: {drain_read}\n\
         accepted and never read, counting what B's client held at the exit: {lost_at_exit}\n\
         A's sends through the outage, ms from B's exit:\n{}\n\
         B serving {} ms after its exit; B's client leased {} ms after B served{}\n\
         A's sends after B's return, ms from B serving:\n{}\n\
         first accepted at {first_accepted:?} ms, A's gate connected at {first_connected:?} ms\n\
         accepted after the return: {}, read by B's client: {all_read} (lost {lost})\n\
         -- A's connectivity lines from the SIGTERM --\n{a_lines}\n\
         -- B's lines --\n{b_lines}\n",
        (exit - term).as_millis(),
        folded(&drain),
        accepted_before.len(),
        drain_accepted.len(),
        folded(&during),
        (back - exit).as_millis(),
        signed_ms(leased, back),
        b_sent.map_or_else(String::new, |s| format!("; B's send to A: {s}")),
        folded(&after),
        accepted.len(),
    );
    let path = std::env::current_exe()
        .expect("the test binary's path")
        .with_file_name(format!("restart-{variant}-{}s.txt", outage.as_secs()));
    std::fs::write(&path, &text).expect("the record is written");

    drop((from_a, at_b));
    a.stop().await;
    b.stop().await;
}
