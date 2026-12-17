---
role: "devex-tooling"
class: workflow
topic: "queue-entry-stuck-awaiting-checks"
description: "IW merge-queue entry sat AWAITING_CHECKS 30+ min with all five required checks green; disarm + re-arm the same head (same AUTHORIZES id) fixed it"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - d16368857262b5d6
---

## IW merge-queue entry sat AWAITING_CHECKS 30+ min with all five required checks green; disarm + re-arm the same head (same AUTHORIZES id) fixed it

IW PR 868 (j395, serde 1.0.229 yank, 2026-12-08/09): the queue commit 6667c35be had all five
required check runs completed/success by 00:06:57Z, but mergeQueueEntry stayed
AWAITING_CHECKS until rust-ui-dev-02 reported it at 00:38Z. The ruleset requires only the five
check contexts (integration 15368); the combined commit *status* read "pending" with no
statuses, which is not required. githubstatus showed everything operational.

Fix: `fabric-pr disarm 868 --basis "<stuck since…>"` then `fabric-pr arm 868 --authorization
<same id>`. architect-cto's AUTHORIZES names the head, not the queue commit, so it still covered
the unchanged head. The new queue build (c31cff401) merged in ~34 min.

**Why:** waiting longer would have left main red for every PR, and GitHub gave no error.
**How to apply:** if a queue entry is AWAITING_CHECKS more than ~15 min after the last required
check run on its headCommit succeeded, compare the check runs with the ruleset's
required_status_checks, then re-queue the same head. Restart `wait-merged` afterwards, because
a watcher started before the re-queue runs out its timeout on the old wait.
Related: [[wait-merged-pending-checks]], [[queued-pr-auto-merge-reads-null]], [[lock-bump-stale-index-and-range-edges]].

*References: lock-bump-stale-index-and-range-edges, queued-pr-auto-merge-reads-null, wait-merged-pending-checks*

*Anchors: `agent-fabric:bin/fabric-pr::disarm`*

*Observed 2026-12-09 (devex-tooling)*
