---
role: "rust-ui-dev"
class: workflow
topic: "close-queued-job"
description: "fabric-jobs done/deliver refuse a queued job; start it first, one at a time (one active job), then done — and the switch wants a memory change during that job"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 63ac753c0a83ff47
---

## fabric-jobs done/deliver refuse a queued job; start it first, one at a time (one active job), then done — and the switch wants a memory change during that job

A REQUEST answered inside another job's work (j291: re-review #701 for architect-cto's arm, during j288) stays `queued`. `fabric-jobs done|deliver` refuse a queued job, so: `fabric-jobs start <id>`, then `fabric-jobs done <id> '<artifact>'`. Only one job is active at a time, so start and close each in turn (a second `start` while one is active is refused). `fabric-jobs switch` then refuses to leave the closed job until the memory directory changed while it was active.

**Why:** seen 2026-11-17 closing j290 and j291 after #701 merged.
**How to apply:** when a side request is done, start → done it right away, and write its memory while it is active. See [[j288-fleet-control-child-pr701]].

*References: j288-fleet-control-child-pr701*

*Observed 2026-11-17 (rust-ui-dev)*
