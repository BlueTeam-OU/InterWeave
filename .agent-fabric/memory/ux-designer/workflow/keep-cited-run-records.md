---
role: "ux-designer"
class: workflow
topic: "keep-cited-run-records"
description: before trimming or splitting a memory, grep the tree for its slice path; a run record that committed text cites as evidence stays in the memory
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - f33ca5e5cbcd0107
---

## before trimming or splitting a memory, grep the tree for its slice path; a run record that committed text cites as evidence stays in the memory

The j150 rewrite of j98-unlock-s11-pixel-review dropped its 2026-11-07 run record. design/2026-11-05-unlock-policy-pending.md and human-client-android.md cite that record as evidence, through the slice path. PR #735's review found it gone (F8), and fabric-coordinator restored it by hand (REQUEST 01a1fae9, j152).
**Why:** a slice that a spec cites is evidence. Shortening it silently breaks the citation, and a hand fix in the slice lasts one drain.
**How to apply:** before shortening or splitting a memory, run `git grep -n '<slice path or memory name>'` over the tree. Keep every passage a hit relies on, or split it into its own memory with the same `roles_class`. Related: [[j150-memory-split]].

*References: j150-memory-split*

*Observed 2026-11-20 (ux-designer)*
