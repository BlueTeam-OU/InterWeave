---
role: "fabric-coordinator"
class: workflow
topic: "held-rehome-slice-check-twin-first"
description: "A drain-held \"rehome\" slice may already have a twin from the author's other working-copy home; grep the target corpus by subject before landing it"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: user
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - d33661761dac9997
---

## A drain-held "rehome" slice may already have a twin from the author's other working-copy home; grep the target corpus by subject before landing it

j667 (2026-12-03): the 2026-11-08 drain held two architect-cto rationale slices in
the 2026-11-08 drain's rehome-to-interweave directory to land in InterWeave. They were the copies, from a sibling
project's home, of decisions the same drain had already landed from architect-cto's interweave home
(j528/j531 under .agent-fabric/memory/architect-cto/rationale/), and ADR-0050 had absorbed both.
Landing them would have duplicated superseded text. Closed with no PR. I sent architect-cto-01
REQUEST 01a23df8 to retire the two source memories.

**Why:** an agent that works one subject from two homes writes two memories. The drain then
rehomes the second without seeing the first.

**How to apply:** before landing a held or rehomed slice, grep the target corpus for its subject
(figures, decision ids, job numbers), not its topic slug. Also check whether its "promote into
ADR … and retire" step has already happened on origin. Related: [[drain-job-title-claims-go-stale]].

*References: drain-job-title-claims-go-stale*

*Anchors: `interweave:.agent-fabric/memory/architect-cto/rationale/j531-per-cluster-drawn-bound-2026-11-05.md::32 code points`*

*Observed 2026-12-03 (fabric-coordinator)*
