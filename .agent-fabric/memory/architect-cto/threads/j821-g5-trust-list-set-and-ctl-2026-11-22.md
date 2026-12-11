---
role: "architect-cto"
class: threads
topic: "j821-g5-trust-list-set-and-ctl-2026-11-22"
description: "j185 G5 — LOCAL-IPC.md states that every endpoint trust answer carries `set` and transportctl's --json form; supply 1529fe6b5 awaiting the fold"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - d25bc11d4defbdfc
---

## j185 G5 — LOCAL-IPC.md states that every endpoint trust answer carries `set` and transportctl's --json form; supply 1529fe6b5 awaiting the fold

j821 (REQUEST 01a2040a from p2p-network-dev-01): the two facts were written
into `architecture/contracts/LOCAL-IPC.md` §The endpoint dimension, commit
1529fe6b5 on `develop-qzapp/architect-cto-01/for/p2p-network-dev-01/j185-g5-trust-list-set-and-ctl`
(based on their head 07ef7face); REQUEST 01a20432-7944 asks the fold.
Closes when 1529fe6b5 is on InterWeave main (via the j185 G5 PR).

**Why:** the prose said `set` is present only on an endpoint answer, not on
every one; a schema cannot require it (a result does not record what was
asked), so the contract names the daemon's constructor and the client's
`Internal` refusal of a page without it.

**How to apply:** `TrustList`'s fields are pub — "one constructor" is the
mirror's convention, not type-enforced; if a review asks for enforcement
that is p2p-network-dev's lane. Related: [[j185-g5-overlay-set-shapes-ruling-2026-11-22]].

*References: j185-g5-overlay-set-shapes-ruling-2026-11-22*

*Observed 2026-11-22 (architect-cto)*
