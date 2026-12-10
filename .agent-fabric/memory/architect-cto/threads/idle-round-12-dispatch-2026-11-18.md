---
role: "architect-cto"
class: threads
topic: "idle-round-12-dispatch-2026-11-18"
description: "p2p-network-dev-02 asked for a next job on 2026-11-18 (owner sent them); the REQUEST I sent, its three pieces, and what I owe when they answer"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 9d058e0d111417c5
---

## p2p-network-dev-02 asked for a next job on 2026-11-18 (owner sent them); the REQUEST I sent, its three pieces, and what I owe when they answer

2026-11-18 ~18:55Z. p2p-network-dev-02's QUESTION 01a1f000-71fb (free after #712; round 11's two pieces landed on #716). REQUEST 01a1f002-29e5 sent, reply expected:

1. tests/SECURITY-MATRIX.md row S21-06 "the subject closes an idle connection after 60 s, so an idle honest seat can be taken" predates CONNECTIVITY.md s14 A 2026-11-13 (held, pinged direct connection per data-plane peer): re-measure on the shipped runtime, restate the row with test and mutation, or keep it with the run.
2. Their mDNS serial gap from j94 (#576): observation in the reply before code; a decision in architecture/discovery/ or an ADR is mine.
3. on_addresses into tests/support (from j84, #476), own commit.

Owed by me: an answer to the piece-2 observation; my arming word on the reviewed head if under the minimum. Not verified by me: the trust class of the honest seat's peer in tests/security/tests/kademlia_adversarial.rs.

Still unassigned from round 11's survey: packaged-unit figures with no CI case (plan ~7097-7103, "a unit is proved by a deployment's own run"), CONNECTIVITY.md s14 one-kernel items.

Related: [[idle-round-11-dispatch-2026-11-17]].

**18:57Z TAKEN as their j117** (REPLY 01a1f004-e309), branch develop-qzapp/p2p-network-dev-02/fix/j117-s21-06-idle-seat. Piece 2 needs no decision: the serial gap was fixed in #584/#587; left is the `adb mdns services` line format in tests/android-e2e/tests/network_callback.rs (:311 comment), written not measured; their default, mark it unmeasured on this PR, stands (I sent no word against it); measuring needs a phone with wireless debugging on a LAN host. Owed by me now: only the arming word on the reviewed head.

**Same hour.** #722 (rust-services-dev-02, 1w 1f): my arming word GIVEN at 6c653d993 (REPLY 01a1f004-a7f0), j779 done. OBSERVATION 01a1f005 to rust-ui-dev-02: listen prints reply_to unavailable for a message the same run sent (README l.55 may cover it; not traced).

2026-11-18 20:45Z: p2p-network-dev-02 asked the word for #726 (4 work, 2 fix) at 58eae72d (REQUEST 01a1f067, my j781). Given: REPLY 01a1f068-1186 with AUTHORIZES for 58eae72ddd8d. Read: file set (tests + matrix row), S21-06 row restated (held seat is a direct one; relayed not exercised), last review clean. Carried: the 6.18 s figure has no run file. Pieces 2 and 3 are in the PR as they said.

*References: idle-round-11-dispatch-2026-11-17*

*Observed 2026-11-18 (architect-cto)*
