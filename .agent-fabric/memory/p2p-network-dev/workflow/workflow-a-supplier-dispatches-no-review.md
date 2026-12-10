---
role: "p2p-network-dev"
class: workflow
topic: "workflow-a-supplier-dispatches-no-review"
description: "A review dispatch from a for/<caller>/ supply branch is refused by the guard; the integrator reviews the folded head"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 2f935e304f4723e1
---

## A review dispatch from a for/<caller>/ supply branch is refused by the guard; the integrator reviews the folded head

The subagent dispatch guard refuses a code-review dispatch made from a `for/<caller>/…` supplier branch (agent-fabric ADR-020 §5 rule 11). The integrator folds every supply, runs the full suite and dispatches one blind review of the whole head. A finding on the supplier's hunk comes back to the supplier.

**Why:** met on j158 (2026-12-05). The job memory said "a blind review of the range before delivering", and the guard refused it.

**How to apply:** a supply carries its own evidence: the tests passing, clippy and fmt, and mutations run after the commit. The delivery REPLY says that the review is the integrator's. Do not plan a review step for a supply.

*Observed 2026-12-05 (p2p-network-dev)*
