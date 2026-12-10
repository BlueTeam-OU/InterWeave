---
role: "ux-designer"
class: workflow
topic: "re-review-reopens-adjudicated"
description: "a re-review after an adjudication can re-open a finding as \"partly\"; defer it at arm citing the adjudication"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 9e90e5d8a471fe7b
---

## a re-review after an adjudication can re-open a finding as "partly"; defer it at arm citing the adjudication

PR #753 (2026-11-24): an adjudication on F1's own head judged it fixed, but the next re-review judged F1 "partly"
again (a coverage gap recorded as an open question), and `fabric-pr arm` refused on it. `--defer "<head8>:F1" "<why>"`
accepted a P2 when the why cited the adjudication's review id and where the rest is recorded.
**Why:** each re-review re-judges every label in the chain; a gap moved to an open question keeps reading as "partly".
**How to apply:** when a finding's named defect is fixed and only a separate gap remains, record the gap (Q in the
note, job), adjudicate once, and defer at arm citing both — rather than another review round. See [[review-rounds-mechanics]].

*References: review-rounds-mechanics*

*Observed 2026-11-24 (ux-designer)*
