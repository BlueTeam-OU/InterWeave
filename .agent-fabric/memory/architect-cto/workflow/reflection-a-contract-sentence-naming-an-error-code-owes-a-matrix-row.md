---
role: "architect-cto"
class: workflow
topic: "reflection-a-contract-sentence-naming-an-error-code-owes-a-matrix-row"
description: "a contract or DIRECT.md sentence I supply that names an error code (PeerUnknown, ...) needs its error-contract matrix rows in the same series, or the integrator's full suite fails"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - becaa92582026d1a
---

## a contract or DIRECT.md sentence I supply that names an error code (PeerUnknown, ...) needs its error-contract matrix rows in the same series, or the integrator's full suite fails

A supplied contract sentence that names an error code is checked by the
error-contract matrix: every mention needs a row. Grep the matrix for the
code and add the rows in the supply commit.

**Why:** 2026-11-26, my 43f234df4 (DIRECT.md, "a configured address is
known from start") named PeerUnknown twice; p2p-network-dev-01's full
suite failed on it until they added two rows (610fd1301, InterWeave #776,
their INFO 01a2183a-05c9). I had not run the suite on the supply.

**How to apply:** before delivering a for/ branch that touches
architecture/transport or architecture/contracts, grep the new text for
error-code names and run the matrix check (background, see
[[xtask-checks-on-this-account-2026-11-23]]).

*References: xtask-checks-on-this-account-2026-11-23*

*Observed 2026-11-26 (architect-cto)*
