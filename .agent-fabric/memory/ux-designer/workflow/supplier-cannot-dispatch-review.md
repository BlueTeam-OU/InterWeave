---
role: "ux-designer"
class: workflow
topic: "supplier-cannot-dispatch-review"
description: on a for/ supplier branch the dispatch guard refuses a review; the integrator reviews the folded head
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - fe85c189848691fe
---

## on a for/ supplier branch the dispatch guard refuses a review; the integrator reviews the folded head

The Agent hook refuses a code-review dispatch from a for/ branch (agent-fabric ADR-020 §5 rule 11). The integrator
folds, runs the suite and reviews the whole head, and sends findings on the supplier's hunks back to the supplier
(met on j210, 2026-11-28).
**Why:** one blind review per integrated head; a supplier's own review would be duplicate coverage nobody counts.
**How to apply:** on a supply, run your own checks (names exist, stale phrases grepped), state in the delivery REPLY that
the integrator's review covers it, and do not plan a review round in the job.
Also: fabric-review brief needs `card_base` (merge-base with origin/main) when the range base is not on main.

*Observed 2026-11-28 (ux-designer)*
