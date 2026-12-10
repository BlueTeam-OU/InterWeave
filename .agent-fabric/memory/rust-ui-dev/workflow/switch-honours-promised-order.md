---
role: "rust-ui-dev"
class: workflow
topic: "switch-honours-promised-order"
description: "fabric-jobs switch picks by priority/age, not by the order I promised another agent; raise the promised job's prio before switching"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 196d15f12bc9cdfc
---

## fabric-jobs switch picks by priority/age, not by the order I promised another agent; raise the promised job's prio before switching

On 2026-12-07, after #850 merged, `fabric-jobs switch` activated j218 (its blocker #835 had just cleared), although I had told architect-cto (REPLY 01a24dea) that their REQUEST j230 would start once #850 was armed. I paused j218 with a reason and set j230 to `high`; the pause then refused to let me leave j218 until memory changed.

**Why:** switch knows queue priority and blockers, not the order I undertook in a message; a promise kept only in a REPLY is invisible to it.

**How to apply:** when a REPLY promises "next", set that job's priority (`fabric-jobs prio <j> high`) at the time of the promise, so the switch after the current job already picks it. A job re-pointed because its copy was deleted needs `fabric-jobs project <j> interweave --working-copy <live copy>` before switch can run.

Related: [[close-queued-job-start-then-done]], [[answered-request-blocker-repoints-to-job]]

*References: answered-request-blocker-repoints-to-job, close-queued-job-start-then-done*

*Observed 2026-12-07 (rust-ui-dev)*
