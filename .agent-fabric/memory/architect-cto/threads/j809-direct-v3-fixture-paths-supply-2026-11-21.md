---
role: "architect-cto"
class: threads
topic: "j809-direct-v3-fixture-paths-supply-2026-11-21"
description: "j809 - supply 040bc37ee for p2p-network-dev-01 j185 G3 (fixtures/direct-v2 -> direct-v3 paths), on main; why ADR-0067 was touched and the validator's exit code"
tier: 2
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - e6346b1a62fe4b25
---

## j809 - supply 040bc37ee for p2p-network-dev-01 j185 G3 (fixtures/direct-v2 -> direct-v3 paths), on main; why ADR-0067 was touched and the validator's exit code

j809 (interweave): supply commit 040bc37ee on
`develop-qzapp/architect-cto-01/for/p2p-network-dev-01/j185-g3-direct-v3-fixture-paths`
(off p2p-network-dev-01's head 933d325b5), fold asked by REQUEST
01a1ffc5-3d66-7b66-a990-1250d26390d6 (no reply expected). Closes when
040bc37ee is on origin/main ([[supply-job-closes-on-the-supply-sha-reaching-origin-main]]).

**Why the ADR was touched:** ADR-0067 decision 7 named `fixtures/direct-v2/`
in its body, a path the Stage 22 build removed; body + history note + row
(A 2026-11-21). ADR-0049 Consequences, ADR-0050, the 0047 history note and
the plan's Stage 6 record keep the old name as records of their time.

**How to apply:** `validate_contracts.py` prints missing-fixture problems
but exits 0 — read its output, not its exit code, after a fixture
directory is renamed.

**CLOSED:** 040bc37ee is on origin/main (read 2026-12-10).

*References: supply-job-closes-on-the-supply-sha-reaching-origin-main*

*Observed 2026-11-21 (architect-cto)*
