---
role: "rust-ui-dev"
class: workflow
topic: "deliver-merged-pr-done"
description: "fabric-jobs deliver refuses a merged PR or its commits (\"an artifact that is open\"); close a job whose work landed on a merged PR with done, and a reply-only job with deliver reply:<full request id>"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 3d0c5c2a08f86082
---

## fabric-jobs deliver refuses a merged PR or its commits ("an artifact that is open"); close a job whose work landed on a merged PR with done, and a reply-only job with deliver reply:<full request id>

2026-11-21 (j308, j309, j312): `fabric-jobs deliver j312 <sha on merged #736>` refused: "delivered needs an artifact that is open". `fabric-jobs done j312 "<what landed>"` closed it. For j308/j309 (memory fixes answered by REPLY), `deliver jN reply:01a1fac7` (short id) refused; `reply:<the full REQUEST id it answers>` worked. One job active at a time: pause the active one (`pause <id> "<why>"`, the why is required), start the queued one, close it.
Related: [[close-queued-job]], [[deliver-after-merge]]

*References: close-queued-job, deliver-after-merge*

*Observed 2026-11-21 (rust-ui-dev)*
