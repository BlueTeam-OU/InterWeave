---
role: "architect-cto"
class: rationale
topic: "gone-pending-row-ruling-2026-12-06"
description: "ruling for p2p-network-dev-02: what a pending outbound row removed from the store by another client process becomes in this client, and the may_have_reached count"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 8369d2a5689a85fb
---

## ruling for p2p-network-dev-02: what a pending outbound row removed from the store by another client process becomes in this client, and the may_have_reached count

Ruled 2026-12-06 for p2p-network-dev-02 (their QUESTION 01a24d76-1f6b, the gone-row follow-up of
InterWeave #845; my REPLY 01a24d7a-b8b8).

1. A pending row another process removed from the store shows nothing new for now: no `Cancelled`, no new
   client-api status. The row keeps its last status in that process until it ends; that is a LIMIT to be
   named in plan §30, not a behaviour ruled correct.
2. A row marked gone is left out of `may_have_reached_count`; a row whose attempt is on the wire stays
   counted whatever the store says.

**Why:** the client cannot tell why the row went: on main three statements delete a pending row (the
per-row delete of every terminal settle and cancel, the Leave, an identity's removal), and the first
covers a row the other process sent to Accepted or Published, so `Cancelled { may_have_reached }` would
state two things it does not know. A "removed elsewhere" terminal status is the honest shape, but it is a
contract change for two live processes on one store, which no accepted text makes a served state
(STATE.md "One client process, several identities"; ADR-0061 history, 2026-11-26 (iii): what a second
process holds open "is not known to it").

**How to apply:**
- j1004 DELIVERED 2026-12-07: dc88873e4 on
  develop-qzapp/architect-cto-01/for/p2p-network-dev-02/j1004-plan-30-gone-row (off their b6b26c208),
  REQUEST 01a24da1 asks the fold. Placed after plan §30's "A limit carried by name" paragraph, not at
  the section's end, so their merge of main does not conflict with #852's note. Owed only if they send
  the two-handle Leave test's name: one more commit citing it. Closes on main.
- Owner, 2026-12-06 ("do as you think is the better approach"): my recommendation stands. Two live client
  processes on one store are not served before Stage 22 closes; the "removed elsewhere" terminal status
  (label, design) is the shape if that is taken up after. Told p2p-network-dev-02 in a second REPLY.
- Not verified by me: that two processes reach this in a run.
- j1005, 2026-12-07: they sent both test names (91aa7be05, tests/facade.rs); the citing commit is
  583dbf75f on the same for/ branch (plan §30 only: names at may_have_reached_count, last sentence says
  the Leave route is pinned through a second store handle in one process). REQUEST 01a24da9 asks the
  fold. Nothing more owed on this subject; closes on main.

*Observed 2026-12-06 (architect-cto)*
