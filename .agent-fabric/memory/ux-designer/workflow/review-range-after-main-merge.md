---
role: "ux-designer"
class: workflow
topic: "review-range-after-main-merge"
description: "after folding origin/main into a PR, review from the merge-base, never a narrower range or with merge files unread"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 1aed9a9f13588bd7
---

## after folding origin/main into a PR, review from the merge-base, never a narrower range or with merge files unread

`fabric-pr post-review` refuses a review whose base is neither the PR's merge-base with main nor
the last checkpoint review's head (#815, 2026-12-03: base d51f34ca0 refused). And a review that
marks any changed path "not read" (e.g. files a main merge brought in, put out of scope) is no
checkpoint: `fabric-review next` then refuses to derive a re-review from it.

**Why:** two review rounds on #815 (r28, r29) were spent before a full review could chain.
**How to apply:** once origin/main is folded into the branch, brief the next review as
`mode: review` over `merge-base(HEAD, origin/main)..HEAD`, which shows only the PR's own net change,
and keep every path in scope. See [[review-rounds-mechanics]].

*References: review-rounds-mechanics*

*Observed 2026-12-03 (ux-designer)*
