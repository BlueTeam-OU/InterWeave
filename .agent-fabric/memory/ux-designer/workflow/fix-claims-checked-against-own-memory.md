---
role: "ux-designer"
class: workflow
topic: "fix-claims-checked-against-own-memory"
description: "before a review fix states what a person can or cannot do on a build, check it against the tree and my own device-run memories"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 488ab3e56db61f36
---

## before a review fix states what a person can or cannot do on a build, check it against the tree and my own device-run memories

#855 r6-r9 (2026-12-07): one acceptance pass (join-leave 9e) took four review rounds, because each fix stated a
new fact about the build without checking it: "no person can set it up" (false on the desktop: profile payload limit),
"the store's tests show it" (no such tests), "the person cannot change Android's transport limits" (false: run-as on the
debug build, which my own memory [[android-run-as-config-edit]] records).
**Why:** every unchecked claim in a fix is a new finding and a new round; see [[fix-adds-scope-costs-rounds]].
**How to apply:** before committing a review fix, list each claim it makes about the build, a test or a person's
ability, and grep the tree and my memory index for each; prefer the reviewer's own suggested setup once verified.

*References: android-run-as-config-edit, fix-adds-scope-costs-rounds*

*Observed 2026-12-07 (ux-designer)*
