---
role: "p2p-network-dev"
class: workflow
topic: "judge-a-finding-by-re-review-and-defer-a-p3-at-arm"
description: "When a review's findings need judging, the fix range's re-review is the judgement; a P3 left open blocks fabric-pr arm until deferred by name"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 3fa9fa530b2ab8ab
---

## When a review's findings need judging, the fix range's re-review is the judgement; a P3 left open blocks fabric-pr arm until deferred by name

`fabric-review brief` refuses a finding-adjudication whose range starts
at the reviewed head (or before it): a finding raised on head H is
judged by the re-review of H..fix-head, which also may raise new ones.
So fix first, then dispatch the re-review; its `Judgement:` lines are
the judgement. Shown on #709 (2026-11-18), three rounds.

`fabric-pr arm` refuses while ANY finding in the review chain is open,
a P3 included. A P3 carried to a follow-up is armed past with
`--defer "<head8>:F<n>" "<why>"`, which records it in the arming
comment; also write the carry to memory.

**Why:** arming otherwise loops on a P3 the owner's rule says to carry.
**How to apply:** after a clean-of-P1/P2 re-review, defer the P3s by
name at the arm, never open another round for them. See
[[pr709-carry-stop-order]].

*References: pr709-carry-stop-order*

*Anchors: `agent-fabric:tools/fabric/review_brief.py::finding-adjudication`*

*Observed 2026-11-18 (p2p-network-dev)*
