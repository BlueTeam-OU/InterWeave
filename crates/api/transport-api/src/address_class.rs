// SPDX-License-Identifier: Apache-2.0
// Copyright 2026 Andrea Benetton
//! ADR-0052's address classes over a bare IP literal: which IPs are
//! global unicast, and which sit in the shared address space.
//!
//! ONE DEFINITION, here in the neutral contract so that a crate which may
//! not depend on the transport runtime can still read it. The runtime's
//! predicates (`interweave_transport_runtime::reachability`'s
//! `is_probeable_address`, `special_use_host`) judge an address's SHAPE
//! and then ask this module about its IP; the profile's declared relay
//! addresses (ADR-0035, `profile-config`) ask the same question. As first
//! written these lived in the runtime alone, and the profile could not
//! read them without depending on a crate under `crates/transport/`,
//! which the human and Claude layering guards refuse. Moved verbatim;
//! `reachability`'s tests still pin every class through the predicates
//! that read this.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Whether `ip` is a global unicast address a probe server may be asked
/// to dial: IPv4 by a deny-list of every special-use range, IPv6 inside
/// `2000::/3` minus the special-use ranges within it, a v4-mapped v6
/// address judged as v4.
#[must_use]
pub fn is_global_unicast(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_public_v4(ip),
        IpAddr::V6(ip) => is_public_v6(ip),
    }
}

/// Whether `ip` sits in the SHARED ADDRESS SPACE, `100.64.0.0/10`
/// (RFC 6598), a v4-mapped v6 address judged as v4, whoever numbered
/// it: a carrier's cellular or IMS interface and a mesh overlay alike.
/// Rule 2's floor refuses it as special-use in every address a peer
/// supplies ([`is_global_unicast`] reads this one definition), so no peer
/// learns such an address of this node through the peer door -- one
/// that reaches it does so from an entry its own operator wrote (rule
/// 9) -- and that is why ADR-0052 rule 10 (A 2026-10-27 (iii)) puts this
/// host's address in it on no local network with or without a platform
/// view. Pinned by the runtime's
/// `the_shared_address_space_is_100_64_slash_10_and_a_mapped_v4_is_v4`.
#[must_use]
pub fn is_shared_address_space(ip: IpAddr) -> bool {
    let v4 = match ip {
        IpAddr::V4(ip) => ip,
        IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(v4) => v4,
            None => return false,
        },
    };
    let [a, b, _, _] = v4.octets();
    a == 100 && (64..=127).contains(&b)
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    let shared = is_shared_address_space(IpAddr::V4(ip));
    let benchmarking = a == 198 && (b == 18 || b == 19);
    let reserved = a >= 240;
    // `is_unspecified` is the single address 0.0.0.0; the whole 0.0.0.0/8
    // is "this network" and none of it is a destination.
    let this_network = a == 0;
    // RFC 6890's IETF protocol assignments, and RFC 7526's deprecated
    // 6to4 relay anycast -- both routable-looking and neither ours.
    let protocol_assignments = a == 192 && b == 0 && c == 0;
    let six_to_four_relay = a == 192 && b == 88 && c == 99;
    !(ip.is_loopback()
        || ip.is_unspecified()
        || this_network
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast()
        || ip.is_documentation()
        || shared
        || benchmarking
        || protocol_assignments
        || six_to_four_relay
        || reserved)
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    // A V4-MAPPED ADDRESS IS JUDGED BY THE V4 RULES, before anything
    // else: `::ffff:a.b.c.d` is outside global unicast as a v6 prefix but
    // names a v4 address whose own reachability is the question.
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_public_v4(v4);
    }

    let segments = ip.segments();

    // ALLOCATED SPACE ONLY, which inverts what this predicate used to do.
    //
    // IANA has allocated exactly `2000::/3` for global unicast; every
    // other v6 address is reserved, special-use, or unassigned. Listing
    // the exclusions instead meant the default was ACCEPT, and six
    // ranges reached an AutoNAT server through it before this changed --
    // `fec0::/10`, 6to4, Teredo, `100::/64`, both ORCHID generations,
    // `3fff::/20` -- each found by review rather than by a test, and the
    // last of them (`0100::/8`, of which `100::/64` is one slice) was a
    // vector this module's own test had explicitly ACCEPTED. A deny-list
    // is only ever as good as its last audit; requiring allocation makes
    // an unassigned range refused by default, which is the answer that
    // does not need auditing. `Ipv6Addr::is_global` would say this in one
    // call and is still unstable (feature `ip`) on the pinned toolchain. Review
    // findings on PR #84.
    if segments[0] & 0xe000 != 0x2000 {
        return false;
    }

    // And the special-use ranges that sit INSIDE `2000::/3`, which
    // allocation alone does not exclude.
    //
    // RFC 3849 documentation `2001:db8::/32`, and RFC 9637's `3fff::/20`.
    let documentation = (segments[0] == 0x2001 && segments[1] == 0x0db8)
        || (segments[0] == 0x3fff && (segments[1] & 0xf000) == 0);
    // 6to4 (RFC 3056) carries an embedded IPv4 address whose
    // reachability is the tunnel's, not ours.
    let six_to_four = segments[0] == 0x2002;
    // THE WHOLE IETF PROTOCOL ASSIGNMENTS BLOCK, `2001::/23` (RFC 2928),
    // which IANA lists as not globally reachable unless a more specific
    // entry says so. The same inversion as the `2000::/3` check above,
    // one level down: an earlier version excluded its members one by
    // one -- Teredo `2001::/32`, benchmarking `2001:2::/48`, both
    // ORCHIDs `2001:10::/28` and `2001:20::/28` -- and so ACCEPTED the
    // ones it had not listed, `2001:30::/28` (RFC 9374 Drone Remote ID
    // DETs, not globally reachable) and every unassigned sub-block, with
    // a test vector asserting the acceptance. The block's globally
    // reachable members are anycast service addresses (PCP, TURN, DNS-SD,
    // AMT, AS112), not a listener this profile advertises, so the prefix
    // is refused WHOLE rather than minus those -- and the AS112 vector in
    // `only_literal_public_ip_addresses_are_candidates` is what fails if
    // someone carves them back out. Review findings on PR #84.
    let protocol_assignments = segments[0] == 0x2001 && segments[1] < 0x0200;

    !(documentation || six_to_four || protocol_assignments)
}
