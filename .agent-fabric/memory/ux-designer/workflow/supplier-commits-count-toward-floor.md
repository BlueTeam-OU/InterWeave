---
role: "ux-designer"
class: workflow
topic: "supplier-commits-count-toward-floor"
description: "a for/ branch folded into my PR counts its commits as work toward the 8-commit arming floor"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - a92b2b80e17e5cac
---

## a for/ branch folded into my PR counts its commits as work toward the 8-commit arming floor

On #766 (2026-11-26) my own work commits were 4, but language-culture-en's two English-pass for/ commits (and architect-cto's
ADR supply, 1 work) were counted as work by `fabric-pr gate`, bringing the PR to 8: it armed at the review gate with no
arming word. **Why:** the count runs over every commit the branch adds, folded ones included.
**How to apply:** read `fabric-pr gate <n>` after each fold before asking architect-cto for an AUTHORIZES; it may be unneeded.
Related: [[arm-at-floor-without-asking]].

*References: arm-at-floor-without-asking*

*Observed 2026-11-26 (ux-designer)*
