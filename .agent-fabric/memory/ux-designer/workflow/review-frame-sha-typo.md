---
role: "ux-designer"
class: workflow
topic: "review-frame-sha-typo"
description: "post-review refuses a report whose dispatch frame head_sha was mis-copied by the reviewer; restore the dispatched value"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - d77a5f6e8a8cb423
---

## post-review refuses a report whose dispatch frame head_sha was mis-copied by the reviewer; restore the dispatched value

On InterWeave #915 round 4 (2026-12-14) the review class copied the dispatch frame back with one digit dropped
from head_sha; `fabric-pr post-review` refused it ("names no head_sha"). Restoring the exact head_sha from the
dispatched brief (nothing else changed) and re-running `fabric-review save` then `post-review` posted it.

**Why:** the frame is the session's dispatch metadata, not the reviewer's judgement; a mis-copy blocks the gate.
**How to apply:** before saving a report, compare its frame's head_sha with `git rev-parse <head>`; fix only the frame.
Related: [[review-rounds-mechanics]], [[review-brief-header-kept]].

*References: review-brief-header-kept, review-rounds-mechanics*

*Observed 2026-12-14 (ux-designer)*
