---
role: "ux-designer"
class: workflow
topic: "defer-names-raised-head"
description: "fabric-pr arm --defer names the head the finding was RAISED on, not the current head"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 53188ff4b996f6f1
---

## fabric-pr arm --defer names the head the finding was RAISED on, not the current head

`fabric-pr arm --defer "<head8>:F<n>"` takes the review head where the finding was first raised (e.g. r1's
628c6234 for #899 F4), not the current head; naming the current head is refused "names no open finding" and the
refusal prints the right one (2026-12-13, #899).
**Why:** a finding stays open along its review chain keyed by its origin head.
**How to apply:** read the head from the refusal text or the dry run's open-finding line before deferring.

*Observed 2026-12-13 (ux-designer)*
