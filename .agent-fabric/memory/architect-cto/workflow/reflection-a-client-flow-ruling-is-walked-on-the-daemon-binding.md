---
role: "architect-cto"
class: workflow
topic: "reflection-a-client-flow-ruling-is-walked-on-the-daemon-binding"
description: "before ruling on a human-client flow that calls the daemon, walk it with two lifetimes (app start is not daemon start) and read what each answer can and cannot distinguish"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 3bf58a0cfc4d2381
---

## before ruling on a human-client flow that calls the daemon, walk it with two lifetimes (app start is not daemon start) and read what each answer can and cannot distinguish

A ruling on a human-client flow that ends in an administrative call is
walked on the desktop's daemon binding before it is written, not only
on the embedded (one-process) case.

**Why:** on InterWeave #751, 2026-11-23, my two rulings on Remove of an
identity each drew a P2 in the next review round. The first said "the
identity stays listed" without fixing where the administrative remove
sits (F7). The second (ADR-0061 decision 7, 819dbf54c) said "until the
client next starts" and "gone at the next start" as if the app and the
daemon restarted together, relied on telling an overlay left ahead
from a failed write when both answer `Internal`, and on
`admin.endpoints.list`, which is the runtime's view and not the
overlay's (F10). Each was written in one pass from the requester's
proposal.

**How to apply:** for each step of such a flow ask (1) whose lifetime
bounds it, the app's or the daemon's; (2) which distinct states give
the same answer on the wire; (3) which view a read-back returns. Read
the contract lines and the composition code that answer these before
accepting a proposed order, and have the review class judge a ruling
that fixes an order of steps before it is sent. See
[[j843-751-r1-remove-order-ruling-2026-11-23]].

*References: j843-751-r1-remove-order-ruling-2026-11-23*

*Anchors: `architecture/adr/0061-a-user-identity-is-an-endpointid-of-the-node-with-its-own-card.md::administrative remove`*

*Observed 2026-11-23 (architect-cto)*
