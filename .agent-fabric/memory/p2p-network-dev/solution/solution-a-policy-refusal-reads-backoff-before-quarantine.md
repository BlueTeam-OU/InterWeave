---
role: "p2p-network-dev"
class: solution
topic: "solution-a-policy-refusal-reads-backoff-before-quarantine"
description: "ConnectionPolicy::admit asks peer backoff before address quarantine; a poisoned address's quarantine is hidden by a transient failure's backoff; the gate row reads book addresses only and a mismatched dial never enters the book"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 8e3a1cf8788bc36e
---

## ConnectionPolicy::admit asks peer backoff before address quarantine; a poisoned address's quarantine is hidden by a transient failure's backoff; the gate row reads book addresses only and a mismatched dial never enters the book

`ConnectionPolicy::admit` (crates/transport/runtime/src/connection_policy.rs,
the block after "THE PEER'S DIAL-FAILURE BACKOFF IS EARNED") returns
`PeerBackoff` before `AddressQuarantined`. A walk dial that broke mid-handshake
at a poisoned address is a transient failure, scored against the peer while it
has no known-good route (ADR-0011), so a later dial of that address reads
`PeerBackoff` even though the identity mismatch quarantined it. The gate row's
`quarantined_until_ms` covers addresses in the book, and
`record_identity_mismatch` never calls `learn_address`; a transient or
established walk dial is learned. The runtime's `AddressQuarantined` event is
the direct evidence, emitted on the turn AFTER its `DialFailed`
(gate_notes.rs pins the order). Found as cause (a) of the
hostile_routers_seat_no_stranger flake, fixed on #886 (6a7af9a5f, f215529be).
**Why:** asserting the quarantine through a probe dial is masked 1 run in 80
under load; asserting it through the gate row is vacuous for a mismatch.
**How to apply:** accept `PeerBackoff` only beside an `AddressQuarantined` for
the peer, draining for it after the DialFailed.

*Anchors: `crates/transport/runtime/src/connection_policy.rs::THE PEER'S DIAL-FAILURE BACKOFF IS EARNED`, `tests/security/tests/kademlia_adversarial.rs::hostile_routers_seat_no_stranger_and_their_poison_costs_its_address`*

*Observed 2026-12-11 (p2p-network-dev)*
