// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! A second network on one host: plan section 21's decided (7). Two
//! network namespaces, A and B, each behind its own NAT, the relay in a
//! third, all inside one unprivileged user namespace, so a test needs no
//! capability in the host's namespaces ([`in_second_network`]).
//!
//! ```text
//!   A 10.1.0.2 -- NAT-A -- 203.0.113.2 \
//!                                       core -- 203.0.113.10 R (the relay)
//!   B 10.2.0.2 -- NAT-B -- 203.0.113.6 /
//! ```
//!
//! Each NAT masquerades what leaves its private side and forwards
//! nothing new into it, so neither daemon can dial the other's listen
//! address, while both reach the relay -- symmetric, which one NAT
//! between a namespace and the host would not be. The core routes each
//! private range to its NAT, so a dial into one is carried as far as
//! that NAT and refused THERE, by its forward chain's last rule, which
//! counts what it drops ([`inward_drops`]): the refusal a test asserts
//! is the NAT's, not an unroutable address's.
//!
//! # The core's numbering and the NATs' mapping
//!
//! [`in_nats`] builds the same topology on another core, with another
//! mapping, or with NATs that drop an unsolicited SYN rather than reset
//! it ([`PublicSide`], [`Mapping`], [`Unsolicited`]); [`in_second_network`]
//! is its documentation core with the port kept and the SYN reset. The numbering matters to a
//! hole punch: ADR-0052's punch boundary refuses a documentation range,
//! so on the default core no observation of a NAT's public address ever
//! reaches DCUtR, and a punch is aimed at private listen addresses the
//! far NAT drops. [`watch_punches`] counts what a punch puts on the wire
//! at each NAT.
//!
//! # The overlay: two hosts on one private link
//!
//! The other topology ([`in_overlay`], ADR-0055 decision 5b): A and B
//! alone, joined by one point-to-point link on a carrier-grade prefix,
//! as an overlay a deployment provides would join two hosts -- no NAT,
//! no router, nothing between them.
//!
//! ```text
//!   A 100.64.0.1/30 (w0) ---- (w1) 100.64.0.2/30 B
//! ```
//!
//! [`overlay_down`] deletes the link, both ends with it, as an overlay
//! interface taken down goes; [`overlay_up`] makes it again, the same
//! addresses on the same names.
//!
//! # A medium that fills
//!
//! The third ([`in_capped_medium`]): no network but the namespace's own
//! loopback, and a tmpfs capped at [`CAPPED_MEDIUM_SIZE`] mounted at
//! [`CAPPED_MEDIUM`], so a daemon whose state directory is placed there
//! meets `ENOSPC` from the kernel once a test has filled the rest -- a
//! full disk as it reaches a write, not a fault a mode or a quota
//! stands in for.
//!
//! # Why the namespace has a root of its own
//!
//! An unprivileged user namespace cannot map the host's root, so `/` and
//! `/tmp` read there as owned by the overflow uid, and the daemon's
//! ancestor rule (ADR-0028 A 2026-10-08, its trust boundary `/` on a
//! Linux host) refuses every profile directory beneath them -- rightly.
//! So the test runs under a `pivot_root` into a tmpfs the namespace owns,
//! the system directories and this repository bind-mounted into it:
//! every ancestor a daemon judges is then the namespace's own, as on a
//! host it is root's or the user's. Bind mounts keep their owners; the
//! daemon never walks above its own directories into them.
//!
//! # How a test uses it
//!
//! [`in_second_network`] (or [`in_overlay`], or [`in_capped_medium`]) at
//! the top of the test: the
//! outer copy re-runs the test's own binary inside the namespaces, asserts
//! it passed, and returns `false`; the inner copy gets `true` and runs the
//! body. Where user namespaces, `iproute2`, util-linux's `unshare` (with
//! `--kill-child`) and `setpriv` (with `--pdeathsig`), or -- for the NATs'
//! topology and [`drop_outbound`] -- `nft` are unavailable the test FAILS,
//! never skips (decided (7), ADR-0053 rule 9): a skip is a green check
//! that asserted nothing.

use std::net::{Ipv4Addr, SocketAddrV4};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use interweave_transport_api::TransportIdentity;

use super::relay::Relay;
/// How long a hole-punch attempt may stay in flight at the end the
/// crate tells nothing of a failure: what a case waits for an attempt to
/// end, read from the crate rather than copied.
pub use interweave_transport_libp2p::hole_punch::ATTEMPT_HORIZON_MS;
pub use interweave_transport_libp2p::runtime::relay_server_driver::RelayServerSettings as RelaySettings;

/// How long the inner copy may run before it is killed, every process it
/// started with it: its own waits are bounded by `PATIENCE` each, so
/// this is reached only by a hang -- unless the case waits on purpose,
/// which names its own through [`in_overlay_within`] or
/// [`in_nats_within`].
const INNER_DEADLINE: Duration = Duration::from_secs(600);

/// Where the outer copy makes the new root's mount point, when set: the
/// system's temporary directory otherwise.
pub const ROOT_PARENT: &str = "INTERWEAVE_E2E_SECOND_NETWORK_ROOT_PARENT";

/// Set in the inner copy; its value is unused.
pub const NETNS_ENV: &str = "INTERWEAVE_E2E_SECOND_NETWORK";

/// A's address in the overlay, on its end of the link.
pub const OVERLAY_A: Ipv4Addr = Ipv4Addr::new(100, 64, 0, 1);
/// B's address in the overlay, on its end of the link.
pub const OVERLAY_B: Ipv4Addr = Ipv4Addr::new(100, 64, 0, 2);
/// A's address, behind NAT-A.
pub const A: Ipv4Addr = Ipv4Addr::new(10, 1, 0, 2);
/// B's address, behind NAT-B.
pub const B: Ipv4Addr = Ipv4Addr::new(10, 2, 0, 2);
/// NAT-A's public address: what the relay sees of A.
pub const NAT_A: Ipv4Addr = Ipv4Addr::new(203, 0, 113, 2);
/// NAT-B's public address: what the relay sees of B.
pub const NAT_B: Ipv4Addr = Ipv4Addr::new(203, 0, 113, 6);
/// The relay's address, on the core.
pub const RELAY: Ipv4Addr = Ipv4Addr::new(203, 0, 113, 10);

/// What the core between the NATs is numbered from: the three addresses
/// the far side sees, and so what a peer's Identify reports it observed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PublicSide {
    /// `203.0.113.0/24`, a documentation range ([`NAT_A`], [`NAT_B`],
    /// [`RELAY`]): what [`in_second_network`] builds. ADR-0052's punch
    /// boundary refuses it as special-use, so no punch is aimed at a
    /// NAT's public address here, only at the private listen addresses
    /// (`hole_punch_nats.rs`'
    /// `on_a_documentation_core_no_punch_reaches_a_nats_public_address`
    /// fails if one is).
    Documentation,
    /// `11.0.0.0/24`, a global unicast range the boundary admits, as
    /// SPIKE-004 phase B numbered its public side: an observation of a
    /// NAT's public address is a candidate, so a punch is aimed at the
    /// NATs and what they do with it is the NATs' answer. It routes
    /// nowhere: the namespaces hold no link to the host's network.
    Routable,
}

impl PublicSide {
    /// The first three octets every core address shares.
    const fn prefix(self) -> [u8; 3] {
        match self {
            Self::Documentation => [203, 0, 113],
            Self::Routable => [11, 0, 0],
        }
    }

    const fn at(self, host: u8) -> Ipv4Addr {
        let [a, b, c] = self.prefix();
        Ipv4Addr::new(a, b, c, host)
    }

    /// NAT-A's public address on this core: what the relay sees of A.
    #[must_use]
    pub const fn nat_a(self) -> Ipv4Addr {
        self.at(2)
    }

    /// NAT-B's public address on this core: what the relay sees of B.
    #[must_use]
    pub const fn nat_b(self) -> Ipv4Addr {
        self.at(6)
    }

    /// The relay's address on this core.
    #[must_use]
    pub const fn relay(self) -> Ipv4Addr {
        self.at(10)
    }
}

/// How each NAT chooses the public port of a connection leaving its
/// private side. Both forward nothing new inward; what the NAT does with
/// an unsolicited SYN to its own address is [`Unsolicited`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mapping {
    /// nft's `masquerade`, as [`in_second_network`] builds it: the
    /// source port is kept where it is free, so one private port maps
    /// to one public port whatever the destination.
    KeepsPort,
    /// `masquerade fully-random`: every new connection is given a
    /// random public port, so the port a peer observed on the
    /// connection to the relay is not the one a punch toward another
    /// destination leaves from -- a mapping that depends on the
    /// destination.
    DependsOnDestination,
}

impl Mapping {
    const fn statement(self) -> &'static str {
        match self {
            Self::KeepsPort => "masquerade",
            Self::DependsOnDestination => "masquerade fully-random",
        }
    }
}

/// What each NAT does with a TCP SYN to its own public address that no
/// mapping takes -- a hole punch's SYN arriving before this side's own
/// SYN has made the mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsolicited {
    /// The kernel's answer, as [`in_second_network`] builds it: a reset,
    /// which ends the far end's half of a TCP simultaneous open.
    Reset,
    /// Dropped silently, as RFC 5382 REQ-4 asks of a NAT: the far end's
    /// SYN is lost, its retransmission meets the mapping this side's own
    /// SYN has made by then, and a simultaneous open can complete.
    Drop,
}

impl Unsolicited {
    const fn chain(self) -> &'static str {
        match self {
            Self::Reset => "",
            Self::Drop => {
                "chain unsolicited {
    type filter hook input priority 0; policy accept
    iifname \"$2\" tcp flags & (syn | ack) == syn drop
  }"
            }
        }
    }
}

/// Where [`in_capped_medium`] mounts the capped tmpfs, `0700` and the
/// namespace's own.
pub const CAPPED_MEDIUM: &str = "/capped";

/// The capped tmpfs's size: room for a profile's state and the files a
/// start writes there, so a test fills the rest on purpose.
pub const CAPPED_MEDIUM_SIZE: &str = "1m";

/// One of the namespaces a test places something in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Net {
    /// Behind NAT-A; in the overlay, A's end of the link.
    A,
    /// Behind NAT-B; in the overlay, B's end of the link.
    B,
    /// The relay's, on the core.
    Relay,
    /// NAT-A itself, between A and the core.
    NatA,
    /// NAT-B itself, between B and the core.
    NatB,
}

impl Net {
    /// The namespace's file, as `ip netns` keeps it.
    #[must_use]
    pub fn path(self) -> PathBuf {
        let name = match self {
            Self::A => "A",
            Self::B => "B",
            Self::Relay => "R",
            Self::NatA => "natA",
            Self::NatB => "natB",
        };
        Path::new("/run/netns").join(name)
    }
}

/// What every entry point's shell begins with: `$1` is the new root.
/// Every step is `set -e`: a namespace that half-built fails the run.
const PRELUDE: &str = r#"
set -e
NR="$1"; shift
# The network first: `ip -n` remounts /sys as it switches, which the
# pivoted root refuses. /run, holding the namespaces, is carried over.
mount -t tmpfs -o mode=0755 none /run; mkdir /run/netns
"#;

/// The NATs' topology, built inside the inner copy before it execs the
/// test: [`nat_network`] fills in the core's prefix and the mapping.
const NAT_NETWORK: &str = r#"
for n in core natA natB A B R; do ip netns add $n; ip -n $n link set lo up; done
link() { ip link add "$1" type veth peer name "$3"; ip link set "$1" netns "$2"; ip link set "$3" netns "$4"; ip -n "$2" link set "$1" up; ip -n "$4" link set "$3" up; }
link a0 A a1 natA; ip -n A addr add 10.1.0.2/24 dev a0; ip -n natA addr add 10.1.0.1/24 dev a1; ip -n A route add default via 10.1.0.1
link b0 B b1 natB; ip -n B addr add 10.2.0.2/24 dev b0; ip -n natB addr add 10.2.0.1/24 dev b1; ip -n B route add default via 10.2.0.1
link na natA ca core; ip -n natA addr add 203.0.113.2/30 dev na; ip -n core addr add 203.0.113.1/30 dev ca; ip -n natA route add default via 203.0.113.1
link nb natB cb core; ip -n natB addr add 203.0.113.6/30 dev nb; ip -n core addr add 203.0.113.5/30 dev cb; ip -n natB route add default via 203.0.113.5
link r0 R cr core; ip -n R addr add 203.0.113.10/30 dev r0; ip -n core addr add 203.0.113.9/30 dev cr; ip -n R route add default via 203.0.113.9
for n in core natA natB; do nsenter --net=/run/netns/$n sh -c 'echo 1 > /proc/sys/net/ipv4/ip_forward'; done
nat() { nsenter --net=/run/netns/$1 nft -f - <<NFT
table ip nat {
  chain post {
    type nat hook postrouting priority 100
    oifname "$2" MAPPING
  }
}
table ip filter {
  chain forwarding {
    type filter hook forward priority 0; policy drop
    ct state established,related accept
    iifname "$3" accept
    counter drop
  }
  UNSOLICITED
}
NFT
}
nat natA na a1
nat natB nb b1
# The core routes each private range to its NAT, so a dial into one gets
# as far as that NAT's forward chain: the NAT, and nothing upstream of
# it, is what refuses it (counted, `inward_drops`).
ip -n core route add 10.1.0.0/24 via 203.0.113.2
ip -n core route add 10.2.0.0/24 via 203.0.113.6
"#;

/// [`NAT_NETWORK`] on `public`'s core, each NAT mapping as `mapping` and
/// answering an unsolicited SYN as `unsolicited`.
fn nat_network(public: PublicSide, mapping: Mapping, unsolicited: Unsolicited) -> String {
    let [a, b, c] = public.prefix();
    NAT_NETWORK
        .replace("203.0.113.", &format!("{a}.{b}.{c}."))
        .replace("MAPPING", mapping.statement())
        .replace("UNSOLICITED", unsolicited.chain())
}

/// The capped medium's network: the namespace's loopback, up, and
/// nothing else.
const LOOPBACK_ONLY: &str = "ip link set lo up\n";

/// The overlay's two namespaces; [`OVERLAY_UP`] then makes the link.
const OVERLAY_NETWORK: &str = r"
for n in A B; do ip netns add $n; ip -n $n link set lo up; done
";

/// The overlay's link, made: by the setup, and by [`overlay_up`] from the
/// pivoted root, where `ip -n` is refused -- so every step in a namespace
/// is `nsenter`'s.
///
/// IN THE ORDER A LINK THAT RETURNS WHOLE WOULD BE SEEN: both ends up,
/// then B's address, then A's. A daemon reads an address arriving as the
/// network returning and redials at once (`network_added` lifts its
/// backoff). An address added before its own link is up is a redial
/// with no route: it fails at once and holds the peer off 30 s
/// (ADR-0011). That was a load-only failure of the cases that wait for
/// A's redial, while A's address went in a process before
/// `ip link set w0 up`; the run record
/// `tests/automated-client/runs/2026-11-19-link-order.md` has it, and
/// the `sleep 1` mutation to rerun against a change here, since no test
/// pins this order. A redial racing a far end that is not up yet is the
/// backoff's design, not what these cases ask, so A -- the side holding
/// the entry -- gets its address last. B's address before it is a redial
/// too where B holds an entry: over a link that is up, so it waits on
/// ARP, which A's address answers or which gives up seconds later, and
/// no case waits on it.
const OVERLAY_UP: &str = r"
ip link add w0 type veth peer name w1
ip link set w0 netns A; ip link set w1 netns B
nsenter --net=/run/netns/A ip link set w0 up
nsenter --net=/run/netns/B sh -c 'ip link set w1 up && ip addr add 100.64.0.2/30 dev w1'
nsenter --net=/run/netns/A ip addr add 100.64.0.1/30 dev w0
";

/// The overlay's link, deleted: a veth goes with both its ends.
const OVERLAY_DOWN: &str = "nsenter --net=/run/netns/A ip link del w0";

/// The namespace's own root, made and pivoted into, after each entry
/// point's network.
const NEW_ROOT: &str = r#"
# Then the root of the namespace's own.
mount -t tmpfs -o mode=0755 none "$NR"
for d in usr etc proc sys dev run tmp scratch; do mkdir -p "$NR/$d"; done
for l in bin sbin lib lib64; do
  if [ -L "/$l" ]; then ln -s "$(readlink "/$l")" "$NR/$l"
  elif [ -d "/$l" ]; then mkdir -p "$NR/$l"; mount --rbind "/$l" "$NR/$l"; fi
done
for d in usr etc dev proc sys run; do mount --rbind "/$d" "$NR/$d"; done
mkdir -p "$NR/var"; ln -s /run "$NR/var/run"
chmod 1777 "$NR/tmp"; chmod 0700 "$NR/scratch"
for w in "$@"; do mkdir -p "$NR$w"; mount --rbind "$w" "$NR$w"; done
# Private before the old root goes: `ip netns` made /run/netns shared,
# and the old root's unmount would otherwise reach the copy here.
mount --make-rprivate "$NR"
mkdir "$NR/old"; cd "$NR"; pivot_root . old; cd /; umount -l /old; rmdir /old
"#;

/// Run the calling test inside the second network. `true` in the inner
/// copy, which runs the body; `false` in the outer one, which has
/// asserted that the inner one passed.
///
/// # Panics
/// In the outer copy, when the namespaces cannot be made or the inner
/// copy did not pass -- never a skip.
#[must_use]
pub fn in_second_network(test: &str) -> bool {
    let (public, mapping, unsolicited) = SECOND_NETWORK;
    in_nats(test, public, mapping, unsolicited)
}

/// What [`in_second_network`] builds, which every C-05 case before the
/// variants ran on: pinned by
/// `the_default_topology_is_the_documentation_core_with_the_port_kept`.
const SECOND_NETWORK: (PublicSide, Mapping, Unsolicited) = (
    PublicSide::Documentation,
    Mapping::KeepsPort,
    Unsolicited::Reset,
);

/// [`in_second_network`] on `public`'s core, each NAT mapping as
/// `mapping` and answering an unsolicited SYN as `unsolicited`; a test
/// places the relay with [`NetRelay::start_on`].
///
/// # Panics
/// As [`in_second_network`].
#[must_use]
pub fn in_nats(test: &str, public: PublicSide, mapping: Mapping, unsolicited: Unsolicited) -> bool {
    in_nats_within(test, public, mapping, unsolicited, INNER_DEADLINE)
}

/// [`in_nats`] for a case that waits longer than the default deadline on
/// purpose (a circuit that must end, a cooldown that must pass): the
/// inner copy is killed after `deadline` instead.
///
/// # Panics
/// As [`in_second_network`].
#[must_use]
pub fn in_nats_within(
    test: &str,
    public: PublicSide,
    mapping: Mapping,
    unsolicited: Unsolicited,
    deadline: Duration,
) -> bool {
    inside(
        &nat_network(public, mapping, unsolicited),
        "",
        test,
        deadline,
    )
}

/// Run the calling test with a capped medium at [`CAPPED_MEDIUM`] and
/// only loopback for a network: `true` in the inner copy, `false` in the
/// outer one, as [`in_second_network`]. The inner copy is the
/// namespace's root, whom tmpfs's `size=` binds as it binds anyone, but
/// a file mode does not.
///
/// # Panics
/// As [`in_second_network`].
#[must_use]
pub fn in_capped_medium(test: &str) -> bool {
    let mount = format!(
        "mkdir -m 0700 {CAPPED_MEDIUM}\n\
         mount -t tmpfs -o size={CAPPED_MEDIUM_SIZE},mode=0700 none {CAPPED_MEDIUM}\n"
    );
    inside(LOOPBACK_ONLY, &mount, test, INNER_DEADLINE)
}

/// [`in_second_network`], in the overlay's topology instead: A and B on
/// one private link and nothing else.
///
/// # Panics
/// As [`in_second_network`].
#[must_use]
pub fn in_overlay(test: &str) -> bool {
    in_overlay_within(test, INNER_DEADLINE)
}

/// [`in_overlay`] for a case that waits longer than the default
/// deadline on purpose (an outage measured in minutes): the inner copy
/// is killed after `deadline` instead.
///
/// # Panics
/// As [`in_second_network`].
#[must_use]
pub fn in_overlay_within(test: &str, deadline: Duration) -> bool {
    inside(
        &format!("{OVERLAY_NETWORK}{OVERLAY_UP}"),
        "",
        test,
        deadline,
    )
}

/// Delete the overlay's link, as an overlay interface taken down goes:
/// both ends' addresses leave their namespaces.
///
/// # Panics
/// Outside the overlay, or when the link is already down.
pub fn overlay_down() {
    shell("deleting the overlay's link", OVERLAY_DOWN);
}

/// Make the overlay's link again, the same addresses on the same names.
///
/// # Panics
/// Outside the overlay, or when the link is already up.
pub fn overlay_up() {
    shell(
        "making the overlay's link",
        &format!("set -e\n{OVERLAY_UP}"),
    );
}

/// Add `cidr` to `net`'s loopback interface: an address the namespace
/// holds and a wildcard listener binds, reached over no link -- so no
/// other namespace has a route to it. In the overlay it stands for a
/// host's address on a network the far host is not on, such as its own
/// LAN: a private address its Identify advertises and the far host
/// cannot dial.
///
/// # Panics
/// Outside the overlay or the second network, or when `ip` refuses.
pub fn add_unrouted_address(net: Net, cidr: &str) {
    shell(
        "adding an unrouted address",
        &format!(
            "nsenter --net={} ip addr add {cidr} dev lo",
            net.path().display()
        ),
    );
}

/// Remove an address [`add_unrouted_address`] added: the namespace no
/// longer holds it, so its wildcard listener stops reporting it.
///
/// # Panics
/// When `net` does not hold `cidr` on its loopback, or `ip` refuses.
pub fn remove_unrouted_address(net: Net, cidr: &str) {
    shell(
        "removing an unrouted address",
        &format!(
            "nsenter --net={} ip addr del {cidr} dev lo",
            net.path().display()
        ),
    );
}

/// A's end of [`second_link`].
pub const SECOND_LINK_A: Ipv4Addr = Ipv4Addr::new(10, 77, 0, 1);
/// B's end of [`second_link`].
pub const SECOND_LINK_B: Ipv4Addr = Ipv4Addr::new(10, 77, 0, 2);

/// A second link between the overlay's two namespaces, on
/// `10.77.0.0/30` ([`SECOND_LINK_A`], [`SECOND_LINK_B`]), with B routing
/// `cidr` over it to A: a path from B to an address A holds on its
/// loopback ([`add_unrouted_address`]), as a host at another site reaches
/// a host's LAN through a router. Its own addresses are new to both
/// ends, so a peer that learned the other's addresses before it was made
/// learned neither of these. It outlives [`overlay_down`], which deletes
/// the overlay's link alone. Made in [`OVERLAY_UP`]'s order for the same
/// reason, with B -- the side that redials here -- last: its route goes
/// in `onlink` before its address, so the address arriving finds the
/// whole path to A already there.
///
/// # Panics
/// Outside the overlay, when the link is already made, or when `ip`
/// refuses.
pub fn second_link(cidr: &str) {
    shell(
        "making the second link",
        &format!(
            "set -e
ip link add l0 type veth peer name l1
ip link set l0 netns A; ip link set l1 netns B
nsenter --net=/run/netns/A ip link set l0 up
nsenter --net=/run/netns/B ip link set l1 up
nsenter --net=/run/netns/A ip addr add {SECOND_LINK_A}/30 dev l0
nsenter --net=/run/netns/B sh -c 'ip route add {cidr} via {SECOND_LINK_A} dev l1 onlink && \
             ip addr add {SECOND_LINK_B}/30 dev l1'
"
        ),
    );
}

/// Drop, silently and counted, every packet `net` sends to `to`: an
/// `nft` output rule in `net`'s own table, so a connect there gets no
/// answer and no error -- its SYNs leave the socket and vanish, as on a
/// path a middlebox or a dead route swallows. Read the count with
/// [`outbound_drops`].
///
/// # Panics
/// Outside the namespaces, or when `nft` refuses.
pub fn drop_outbound(net: Net, to: Ipv4Addr) {
    shell(
        "dropping outbound packets",
        &format!(
            "nsenter --net={} nft -f - <<NFT
table ip silent {{
  chain out {{
    type filter hook output priority 0; policy accept
    ip daddr {to} counter drop
  }}
}}
NFT",
            net.path().display()
        ),
    );
}

/// How many packets [`drop_outbound`]'s rule has matched in `net`: what
/// it dropped. Read from the rule's counter whatever its verdict, so a
/// case whose drop is mutated into an accept still reads a count and
/// fails at its own assertion, not here.
///
/// # Panics
/// When `net` holds no such rule, or `nft` cannot be read.
#[must_use]
pub fn outbound_drops(net: Net) -> u64 {
    let out = Command::new("nsenter")
        .arg(format!("--net={}", net.path().display()))
        .args(["--", "nft", "list", "chain", "ip", "silent", "out"])
        .output()
        .expect("nft runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .find(|l| l.contains("ip daddr") && l.contains("counter"))
        .and_then(|l| l.split_whitespace().skip_while(|w| *w != "packets").nth(1))
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("no counter on the rule in:\n{text}"))
}

/// What [`watch_punches`] counts at one NAT, each read from its own
/// rule: the wire's account of a hole punch through that NAT, which a
/// daemon does not give (its connectivity summary counts the attempts in
/// flight and has no field for how one ended).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PunchCounts {
    /// TCP SYNs (no ACK) from the core to the NAT's public address.
    pub inbound: u64,
    /// Of those, the ones to the port the NAT's peer listens on: a punch
    /// aimed at the mapping a port-keeping NAT holds for that listener.
    pub aimed: u64,
    /// SYN-ACKs from the FAR NAT's public address to this one's: a far
    /// end answering a punch this side sent. The relay's own answers to
    /// the daemons' control dials are not counted.
    pub answered: u64,
    /// TCP resets the NAT's own stack sent to the core: its answer to a
    /// segment to its public address that no mapping took.
    pub resets: u64,
    /// SYNs leaving for the FAR NAT's public address, after translation:
    /// this side's punch.
    pub outbound: u64,
    /// Of those, the ones that left from the port the peer listens on.
    pub outbound_keeping_port: u64,
    /// SYNs from the core to the private range behind the NAT, which the
    /// forward chain drops: a punch aimed at the peer's private listen
    /// address, and any other dial to it (a daemon's own direct redial
    /// counts here too, so this is not a count of punches).
    pub to_private: u64,
}

/// Count, at `nat`, what a hole punch through it puts on the wire (see
/// [`PunchCounts`]): `listen_port` is the port its peer listens on, and
/// `public` the core the NATs are on. A table of its own, `ip punch`,
/// that accepts everything: it counts, and changes no verdict.
///
/// # Panics
/// When `nat` is not a NAT, outside the second network, or when `nft`
/// refuses.
pub fn watch_punches(nat: Net, public: PublicSide, listen_port: u16) {
    let (wan, own, far) = match nat {
        Net::NatA => ("na", public.nat_a(), public.nat_b()),
        Net::NatB => ("nb", public.nat_b(), public.nat_a()),
        other => panic!("{other:?} is not a NAT"),
    };
    let syn = "tcp flags & (syn | ack) == syn";
    shell(
        "watching punches",
        &format!(
            "nsenter --net={} nft -f - <<NFT
table ip punch {{
  chain pre {{
    type filter hook prerouting priority -300; policy accept
    iifname \"{wan}\" ip daddr {own} {syn} counter comment \"inbound\"
    iifname \"{wan}\" ip daddr {own} tcp dport {listen_port} {syn} counter comment \"aimed\"
    iifname \"{wan}\" ip saddr {far} ip daddr {own} tcp flags & (syn | ack) == syn | ack counter comment \"answered\"
    iifname \"{wan}\" ip daddr 10.0.0.0/8 {syn} counter comment \"to_private\"
  }}
  chain out {{
    type filter hook output priority 0; policy accept
    oifname \"{wan}\" tcp flags & rst == rst counter comment \"resets\"
  }}
  chain post {{
    type filter hook postrouting priority 300; policy accept
    oifname \"{wan}\" ip daddr {far} {syn} counter comment \"outbound\"
    oifname \"{wan}\" ip daddr {far} tcp sport {listen_port} {syn} counter comment \"outbound_keeping_port\"
  }}
}}
NFT",
            nat.path().display()
        ),
    );
}

/// What [`watch_punches`] has counted at `nat` so far.
///
/// # Panics
/// When `nat` holds no punch watch, or `nft` cannot be read.
#[must_use]
pub fn punches(nat: Net) -> PunchCounts {
    let out = Command::new("nsenter")
        .arg(format!("--net={}", nat.path().display()))
        .args(["--", "nft", "list", "table", "ip", "punch"])
        .output()
        .expect("nft runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    let read = |name: &str| -> u64 {
        let tag = format!("comment \"{name}\"");
        text.lines()
            .find(|l| l.trim_end().ends_with(&tag))
            .and_then(|l| l.split_whitespace().skip_while(|w| *w != "packets").nth(1))
            .and_then(|n| n.parse().ok())
            .unwrap_or_else(|| panic!("no {name} counter in:\n{text}"))
    };
    PunchCounts {
        inbound: read("inbound"),
        aimed: read("aimed"),
        answered: read("answered"),
        resets: read("resets"),
        outbound: read("outbound"),
        outbound_keeping_port: read("outbound_keeping_port"),
        to_private: read("to_private"),
    }
}

fn shell(what: &str, script: &str) {
    let out = Command::new("sh")
        .args(["-c", script])
        .output()
        .unwrap_or_else(|e| panic!("{what}: {e}"));
    assert!(
        out.status.success(),
        "{what}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The outer copy's run of the inner one in the namespaces `network`
/// builds, `pivoted` run in the new root before the test.
fn inside(network: &str, pivoted: &str, test: &str, deadline: Duration) -> bool {
    if std::env::var_os(NETNS_ENV).is_some() {
        return true;
    }
    let exe = std::env::current_exe().expect("the test binary's path");
    // What the inner copy needs of this host's tree, mounted at the same
    // paths: the repository (its examples), the target directory the
    // binaries are in, wherever CARGO_TARGET_DIR put it, and the package
    // `super::PACKAGE_BIN` names, whose programs the inner copy then runs.
    let target = exe
        .ancestors()
        .nth(3)
        .expect("<target>/<profile>/deps/<test>")
        .to_path_buf();
    let repo = crate::repo_root();
    // Under ROOT_PARENT when set: a caller that kills this copy -- whose
    // TempDir then never drops -- removes what it left.
    let parent = std::env::var_os(ROOT_PARENT).map_or_else(std::env::temp_dir, PathBuf::from);
    let root = tempfile::Builder::new()
        .prefix("iw-second-network-")
        .tempdir_in(parent)
        .expect("the new root's mount point");
    let script = format!(
        "{PRELUDE}{network}{NEW_ROOT}{pivoted}\nexport {NETNS_ENV}=1 TMPDIR=/scratch\n\
         exec \"$IW_TEST_EXE\" --exact \"$IW_TEST_NAME\" --include-ignored --nocapture --test-threads 1"
    );
    // Every process the inner copy starts dies with this test, whichever
    // way it ends. `setpriv --pdeathsig KILL` has the kernel kill `unshare`
    // when the thread that spawned it -- this one, which waits below --
    // goes, the test process killed included; a pid namespace with
    // `--kill-child` then takes the inner copy and its daemons with
    // `unshare`, and the deadline below kills `unshare` on a hang.
    // The signal follows the spawning THREAD: spawn from a thread that
    // outlives the child, as this one does, or the tie is void. The
    // mount point above is still left when the test is SIGKILLed, since no
    // drop runs: a caller that kills it gives it a parent (ROOT_PARENT). `second_network.rs`'s run with the outer copy SIGKILLed is
    // the check (`the_inner_copy_dies_with_the_test`).
    let child = Command::new("setpriv")
        .args([
            "--pdeathsig",
            "KILL",
            "unshare",
            "-rnm",
            "--pid",
            "--fork",
            "--kill-child",
            "--propagation",
            "private",
            "sh",
            "-c",
            &script,
            "sh",
        ])
        .arg(root.path())
        .arg(&repo)
        .arg(&target)
        .args(package_mount(std::env::var_os(super::PACKAGE_BIN)))
        .env("IW_TEST_EXE", &exe)
        .env("IW_TEST_NAME", test)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| {
            panic!(
                "cannot run `setpriv --pdeathsig KILL unshare -rnm` ({e}): this test needs \
                 util-linux's setpriv and unshare, an unprivileged user namespace, iproute2 \
                 and, for the NATs' topology and drop_outbound, nft (plan section 21, \
                 decided (7)); it fails \
                 rather than skips where they are unavailable"
            )
        });
    let pid = child.id();
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(child.wait_with_output());
    });
    let Ok(output) = finished.recv_timeout(deadline) else {
        let _ = Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .status();
        panic!("the test inside its namespaces ran past {deadline:?}: killed");
    };
    let output = output.expect("the inner copy's output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "the test inside its namespaces did not pass ({}). If the namespaces could not \
         be made, this host cannot ask the question (decided (7)).\n--- stdout ---\n{stdout}\n\
         --- stderr ---\n{stderr}",
        output.status
    );
    // What the inner copy reported of itself (`report`), passed up into
    // the outer test's own output, which a runner shows for a passing test
    // where it is told to (nextest's `success-output`).
    // libtest writes `test <name> ... ` before the test's own output on
    // the same line, so a report is found where it starts, not at a line's.
    for line in stdout
        .lines()
        .filter_map(|l| l.find(REPORT).map(|at| &l[at..]))
    {
        println!("{line}");
    }
    false
}

/// The prefix of a line the inner copy reports through [`report`].
const REPORT: &str = "netns report: ";

/// Says, from inside the namespaces, something a reader of the run should
/// see though the test passed (which branch a case took, say): the outer
/// copy prints every such line once the inner one has passed.
pub fn report(line: &str) {
    println!("{REPORT}{line}");
}

/// The package directory to mount, when one is named: at its own path
/// inside, so it must name one from `/`.
fn package_mount(package: Option<std::ffi::OsString>) -> Option<std::ffi::OsString> {
    if let Some(package) = &package {
        assert!(
            Path::new(package).is_absolute(),
            "{} must be an absolute path inside the namespaces, not {}",
            super::PACKAGE_BIN,
            Path::new(package).display()
        );
    }
    package
}

/// `f` on a thread of its own that sits in `net`, its result returned:
/// what that thread opens -- sockets, a runtime's I/O -- is `net`'s.
///
/// # Panics
/// Outside the second network, or when the move is refused.
pub fn in_net<T: Send>(net: Net, f: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                enter(net);
                f()
            })
            .join()
            .expect("the thread in the namespace")
    })
}

/// Move the calling thread into `net`.
fn enter(net: Net) {
    let file = std::fs::File::open(net.path())
        .unwrap_or_else(|e| panic!("{}: {e} (inside the second network?)", net.path().display()));
    rustix::thread::move_into_link_name_space(
        std::os::fd::AsFd::as_fd(&file),
        Some(rustix::thread::LinkNameSpaceType::Network),
    )
    .unwrap_or_else(|e| panic!("entering {}: {e}", net.path().display()));
}

/// How many packets `nat`'s forward chain has dropped coming in: new
/// connections into its private side. Read with `nft` in `nat`.
///
/// # Panics
/// When `nat` is not a NAT, or `nft` cannot be read.
#[must_use]
pub fn inward_drops(nat: Net) -> u64 {
    assert!(matches!(nat, Net::NatA | Net::NatB), "{nat:?} is not a NAT");
    let out = Command::new("nsenter")
        .arg(format!("--net={}", nat.path().display()))
        .args(["--", "nft", "list", "chain", "ip", "filter", "forwarding"])
        .output()
        .expect("nft runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .find(|l| l.contains("counter") && l.trim_end().ends_with("drop"))
        .and_then(|l| l.split_whitespace().skip_while(|w| *w != "packets").nth(1))
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("no drop counter in:\n{text}"))
}

/// Whether a TCP connection from `net` to `to` is made within `patience`:
/// the probe of what a NAT lets through.
#[must_use]
pub fn tcp_reaches(net: Net, to: SocketAddrV4, patience: Duration) -> bool {
    in_net(net, || {
        std::net::TcpStream::connect_timeout(&std::net::SocketAddr::V4(to), patience).is_ok()
    })
}

/// The test relay ([`Relay`]) serving from the relay's namespace, on
/// its core's relay address ([`PublicSide::relay`]; [`RELAY`] on the
/// documentation core): a thread of its own in that namespace drives it, so its
/// listener and every connection it accepts are the namespace's.
pub struct NetRelay {
    relay: Option<Relay>,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl NetRelay {
    /// Serve `clients` from the relay's namespace.
    ///
    /// # Panics
    /// Outside the second network.
    #[must_use]
    pub fn start(clients: &[&TransportIdentity]) -> Self {
        Self::start_on(clients, PublicSide::Documentation)
    }

    /// [`start`](Self::start) on `public`'s core, at its
    /// [`relay`](PublicSide::relay) address.
    ///
    /// # Panics
    /// Outside the second network.
    #[must_use]
    pub fn start_on(clients: &[&TransportIdentity], public: PublicSide) -> Self {
        Self::start_with(clients, public, RelaySettings::default())
    }

    /// [`start_on`](Self::start_on), the relay's server field built from
    /// `settings` ([`Relay::start_with`]).
    ///
    /// # Panics
    /// Outside the second network.
    #[must_use]
    pub fn start_with(
        clients: &[&TransportIdentity],
        public: PublicSide,
        settings: RelaySettings,
    ) -> Self {
        let ip = public.relay();
        let clients: Vec<TransportIdentity> = clients.iter().map(|c| (*c).clone()).collect();
        let (ready, relay) = std::sync::mpsc::channel();
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let thread = std::thread::spawn(move || {
            enter(Net::Relay);
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("the relay's runtime");
            runtime.block_on(async move {
                let clients: Vec<&TransportIdentity> = clients.iter().collect();
                let relay = Relay::start_with(&clients, ip, &settings).await;
                let _ = ready.send(relay);
                let _ = stopped.await;
            });
        });
        let relay = relay.recv().expect("the relay started");
        Self {
            relay: Some(relay),
            stop: Some(stop),
            thread: Some(thread),
        }
    }

    /// The relay.
    ///
    /// # Panics
    /// Never: it is taken only on drop.
    #[must_use]
    pub fn relay(&self) -> &Relay {
        self.relay.as_ref().expect("running")
    }
}

impl Drop for NetRelay {
    fn drop(&mut self) {
        drop(self.relay.take());
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Mapping, NAT_A, NAT_B, NAT_NETWORK, PublicSide, RELAY, SECOND_NETWORK, Unsolicited,
        nat_network, package_mount,
    };

    /// The default topology is the one every C-05 case ran on before the
    /// variants: what `in_second_network` passes is the documentation
    /// core, the port kept and the SYN reset; that core's addresses are
    /// the constants; and its script is the template with the mapping
    /// filled in and nothing else.
    #[test]
    fn the_default_topology_is_the_documentation_core_with_the_port_kept() {
        assert_eq!(
            SECOND_NETWORK,
            (
                PublicSide::Documentation,
                Mapping::KeepsPort,
                Unsolicited::Reset
            )
        );
        let (documentation, mapping, unsolicited) = SECOND_NETWORK;
        assert_eq!(
            (
                documentation.nat_a(),
                documentation.nat_b(),
                documentation.relay()
            ),
            (NAT_A, NAT_B, RELAY)
        );
        assert_eq!(
            nat_network(documentation, mapping, unsolicited),
            NAT_NETWORK
                .replace("MAPPING", "masquerade")
                .replace("UNSOLICITED", "")
        );
    }

    /// The routable core renumbers every core address and nothing else,
    /// and the destination-dependent mapping changes the one statement.
    #[test]
    fn a_variant_renumbers_the_core_and_changes_the_one_mapping_statement() {
        let routable = nat_network(
            PublicSide::Routable,
            Mapping::DependsOnDestination,
            Unsolicited::Reset,
        );
        assert!(!routable.contains("203.0.113."), "{routable}");
        assert_eq!(
            routable.matches("11.0.0.").count(),
            NAT_NETWORK.matches("203.0.113.").count()
        );
        assert!(routable.contains("10.1.0.0/24 via 11.0.0.2"), "{routable}");
        assert_eq!(
            routable
                .matches("oifname \"$2\" masquerade fully-random")
                .count(),
            1
        );
        assert!(!routable.contains("MAPPING"));
        assert!(!routable.contains("UNSOLICITED"));
        assert!(!routable.contains("hook input"), "{routable}");
    }

    /// NATs that drop an unsolicited SYN carry one input chain each,
    /// dropping a bare SYN on the public side, and nothing else changes.
    #[test]
    fn dropping_nats_add_one_input_chain_on_the_public_side() {
        let dropping = nat_network(PublicSide::Routable, Mapping::KeepsPort, Unsolicited::Drop);
        assert_eq!(dropping.matches("hook input").count(), 1, "{dropping}");
        assert!(
            dropping.contains("iifname \"$2\" tcp flags & (syn | ack) == syn drop"),
            "{dropping}"
        );
        assert_eq!(
            dropping.replace(Unsolicited::Drop.chain(), ""),
            nat_network(PublicSide::Routable, Mapping::KeepsPort, Unsolicited::Reset)
        );
    }

    /// An absolute package directory is mounted as named; none, nothing.
    #[test]
    fn an_absolute_package_directory_is_mounted_as_named() {
        assert_eq!(
            package_mount(Some("/opt/interweave/bin".into())),
            Some("/opt/interweave/bin".into())
        );
        assert_eq!(package_mount(None), None);
    }

    /// A relative one would be mounted somewhere else inside: refused.
    #[test]
    #[should_panic(expected = "must be an absolute path")]
    fn a_relative_package_directory_is_refused() {
        let _ = package_mount(Some("interweave/bin".into()));
    }
}
