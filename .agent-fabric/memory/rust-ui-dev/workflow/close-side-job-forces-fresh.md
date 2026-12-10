---
role: "rust-ui-dev"
class: workflow
topic: "close-side-job-forces-fresh"
description: "closing a second job (start+deliver) mid-session moves the first job to a fresh session; post-review/commit then refused"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 41ea285086cfb2d0
---

## closing a second job (start+deliver) mid-session moves the first job to a fresh session; post-review/commit then refused

2026-11-26 (j343 + j344): with j343's review round running, I paused j343, started and delivered j344 (an APK
for ux), and resumed j343. The next `fabric-pr post-review` was refused: "This session worked job j344 ... j343
belongs to a fresh session" (agent-fabric ADR-037 rule 3). Reviews still running in the old session then have
to be saved to files and posted by the fresh one.
**Why:** a session that has worked a job hands every later job to a fresh session, the resumed one included.
**How to apply:** do the side job's work (build, REPLY) but leave its `fabric-jobs start/deliver` until the
current job reaches a natural hand-over (PR armed/waiting), or accept the switch deliberately. Related: [[close-queued-job]]

*References: close-queued-job*

*Observed 2026-11-26 (rust-ui-dev)*
