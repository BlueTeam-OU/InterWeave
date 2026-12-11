---
role: "rust-ui-dev"
class: workflow
topic: "close-queued-job-start-then-done"
description: "fabric-jobs done/deliver refuse a queued or blocked job; start it first, and --despite needs a reason and is refused once the blocker cleared"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - bc3aa4cc7c5bbcc8
---

## fabric-jobs done/deliver refuse a queued or blocked job; start it first, and --despite needs a reason and is refused once the blocker cleared

Closing the jobs a merged PR answered (#838, 2026-12-05): `fabric-jobs done <id> <artifact>` and `deliver` refuse a job that is `queued` or `blocked` ("done takes a job that is active or delivered").

**Why:** only an active or delivered job can be closed; intake queues every REQUEST as its own job, so a PR that answers several leaves them queued.

**How to apply:**
- `fabric-jobs start <id>` then `fabric-jobs done <id> BlueTeam-OU/InterWeave#N` (or `pr:BlueTeam-OU/InterWeave#N`) for each.
- `start <id> --despite job:<login>/jN "<why>"` needs the reason argument, and is refused once every blocker has cleared: then plain `start` works.
- A follow-up waiting on another PR: `start` it, then `block <id> --on pr:<owner/repo>#<n>` (see [[block-on-pr-not-other-job]]).
- `switch` refuses to leave a job during which the memory directory did not change.

*References: block-on-pr-not-other-job*

*Anchors: `agent-fabric:bin/fabric-jobs::done`*

*Observed 2026-12-05 (rust-ui-dev)*
