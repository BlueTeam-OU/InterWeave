---
role: "p2p-network-dev"
class: solution
topic: "netns-nat-harness-punch-findings"
description: "Why the two-NAT netns harness never punched its NATs (documentation core) and why a punch through resetting port-keeping NATs on a routable core is a race, not a failure; j272, 2026-12-11"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - a2e2ec538758c8b2
---

## Why the two-NAT netns harness never punched its NATs (documentation core) and why a punch through resetting port-keeping NATs on a routable core is a race, not a failure; j272, 2026-12-11

Measured 2026-12-11 (j272, two transport-daemons with the shipped desktop
example's `dcutr: { enabled: true }`, `tests/support/src/e2e/netns.rs`):

- On the harness as built, the core is 203.0.113.0/24, a documentation
  range: `is_punchable_address` refuses it as `special_use`, so a peer's
  observation of a NAT's public address never reaches DCUtR. Every punch
  SYN went to the far peer's PRIVATE listen address (15 per NAT, dropped
  silently by the far NAT's forward chain), none to a NAT's public address;
  the attempt stayed in flight ~30 s and the path stayed relayed. The
  existing C-05 tests (second_network.rs, claude_channel.rs) therefore never
  asked the NAT anything about a punch.
- With the core renumbered to an outside address/24 (SPIKE-004 phase B's PUB_SUBNET),
  the punch is aimed right: each NAT got SYNs at its public address on
  the peer's listen port, and egress SYNs keep the listen port (port
  reuse + masquerade) WHERE IT IS FREE: a far SYN the NAT reset earlier
  can still hold that tuple in conntrack, and masquerade then moves a
  later punch to another port (merge queue runner, #884 at eb324913b:
  outbound 3, keeping_port 2). Assert "a punch kept the port", not "every". The NATs reset an unsolicited SYN
  (no RFC 5382 REQ-4 silent drop; SPIKE-004's "a Linux router RSTs an
  unsolicited SYN"), and the outcome is a RACE, not a failure:
  - When the two SYNs pass each other on the core, each meets the mapping
    its peer's own SYN made, and the punch goes direct.
  - When one arrives first, the far NAT's stack resets it. That RST is
    the only reply the near NAT's conntrack entry saw, which (per review,
    nf_conntrack_proto_tcp "only reply is a RST") deletes the mapping. So
    the second SYN is reset too.
  - Measured: relayed in 7 of 8 solo runs at 637e2a67b, direct in 1; CI's
    hosted runner went direct once and failed the first version of the
    case, which had asserted a reset.
  - The case now asserts the predicate: direct iff a SYN-ACK crossed. The
    destination-dependent case carries the "reset defeats it" claim.
    architect-cto ruled this (REPLY 01a265ea); #884.
- With `masquerade fully-random` (destination-dependent mapping) the
  far end is STILL told public-IP:listen-port (Identify's observed address
  translated to the listener), so each NAT receives 3 SYNs aimed at that
  port; its own punch leaves from a random port (outbound_keeping_port 0),
  so no mapping exists for the incoming SYN and the NAT resets it. "Not
  aimed" is the wrong oracle there; "egress port differs from the told
  port" is the right one.
- A SYN-ACK counter on a NAT's WAN must match `saddr <far NAT>`: the relay's
  answer to the daemon's control dial counts otherwise (answered=1 with no
  punch at all).
- The responding end's attempt can stay in flight until
  `hole_punch::ATTEMPT_HORIZON_MS` (90 s); a wait shorter than that times
  out. A relayed close ends an attempt with NO cooldown, so a cooldown
  test's circuit must outlive the horizon (150 s used).
- The same port-keeping NATs with an input-chain drop of a bare SYN on
  the WAN (RFC 5382 REQ-4) let the punch HOLD between two shipped daemons:
  1 SYN each way, one SYN-ACK across, no resets, both sessions told
  Relayed(route_established) then Direct(dcutr) -- every run, unlike the
  resetting NATs above (`Unsolicited` knob).
- A test whose outcome is a timing race on one host's veths will pass
  locally and fail on a busier runner: before asserting one outcome,
  run it ~10 times, and in parallel as nextest does.
- A punch that lands at once is never shown by `hole_punch_inflight`
  (ServerState is coalesced): a wait for "attempt began" must also accept
  a path told Direct.
- A daemon exposes no cooldown or attempt outcome: only
  `ConnectivitySummary.hole_punch_inflight` (ServerState) and
  `PeerPathChanged` with reason `dcutr`; the counters are on the runtime
  handle only (`dcutr_counters`). NAT-side nft counters are the wire truth.
- `fabric-lease` cpu wait can time out (1500 s) when the host is busy; the
  command then exits with `reason=timeout` and runs nothing: rerun it.

Related: [[spike-004-phase-b-node-rows]], [[host-address-classes-bound-what-a-wire-test-can-prove]].

*References: host-address-classes-bound-what-a-wire-test-can-prove, spike-004-phase-b-node-rows*

*Anchors: `tests/support/src/e2e/netns.rs::NAT_NETWORK`, `crates/transport/runtime/src/reachability.rs::is_punchable_address`*

*Observed 2026-12-11 (p2p-network-dev)*
