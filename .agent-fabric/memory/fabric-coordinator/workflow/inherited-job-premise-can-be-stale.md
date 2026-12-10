---
role: "fabric-coordinator"
class: workflow
topic: "inherited-job-premise-can-be-stale"
description: A job moved in from another coordinator carries the premise of its date; check later records before doing it literally
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "operator-fabric-h2"
    host: "fabric-h2"
    project: interweave
    working_copy: interweave
derived_from:
  - 0375da164815f95a
---

## A job moved in from another coordinator carries the premise of its date; check later records before doing it literally

The 30 coordinator jobs moved to fabric-h2 on 2026-12-06 (REQUEST 01a24d81) each
carry the premise of the day they were queued. j64 (ex-j571) asked to rename "the
Pixel 9a" to "the test phone" in InterWeave's rust-ui-dev and ux-designer remits
because the owner said on 2026-11-03 that the Pixel was unavailable. architect-cto's
2026-11-13 phones record (`.agent-fabric/memory/architect-cto/threads/phones-coordination-2026-11-13.md`)
had both phones back, behind two leases (pixel-9a via phone-run, samsung-a40 by
script) that do not exclude each other. A literal rename would have sent A40 runs
through the Pixel's lease. Done instead: both phones and both leases named, lease
name kept (commit 3893f0f7a).

**Why:** the job title records what was true on its date, and the tree and the later
records are the facts.

**How to apply:** before doing an inherited job, grep the project's memory for its
subject in records dated after it was queued. Where the premise has moved, do the
change the current facts call for, and say what departs from the title in the commit
and the job. Related: [[block-on-request-not-prose]].

*References: block-on-request-not-prose*

*Anchors: `.agent-fabric/bin/phone-run::fabric-lease pixel-9a`*

*Observed 2026-12-06 (fabric-coordinator)*
