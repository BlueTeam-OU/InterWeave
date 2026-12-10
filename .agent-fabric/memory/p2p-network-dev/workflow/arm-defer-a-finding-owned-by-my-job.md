---
role: "p2p-network-dev"
class: workflow
topic: "arm-defer-a-finding-owned-by-my-job"
description: "fabric-pr arm refuses on a finding open in an older review chain even when the head is reviewed; --defer it when its remaining work is a tracked job"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 10bb12a2a441a84c
---

## fabric-pr arm refuses on a finding open in an older review chain even when the head is reviewed; --defer it when its remaining work is a tracked job

`fabric-pr arm` checks every review chain, not only the head's review: on #792 (2026-11-29)
the head 70403ccb was blind-reviewed and thread-clean, yet arm refused on F8 (P3) raised on
14e0caad, whose chain ended at a review-fix commit nobody re-reviewed. F8's remaining work was
my own job j245 (DEPLOYING.md, queued on the merge), so `--defer "14e0caad:F8" "<why>"` was
the right answer; the format is the head the finding was raised on, 8 chars.

**Why:** a re-review/adjudication costs a review-class run when the fix lives outside the PR anyway.
**How to apply:** run `--dry-run` first; when it names an open finding, check `fabric-jobs list`
for a job that carries its work before dispatching a re-review. Related: [[arming-rule-by-pr-commit-count]].

*References: arming-rule-by-pr-commit-count*

*Anchors: `agent-fabric:bin/fabric-pr::--defer`*

*Observed 2026-11-29 (p2p-network-dev)*
