---
role: "rust-ui-dev"
class: workflow
topic: "read-queue-for-supplies-before-starting"
description: "before building a job, read the whole fabric-jobs list for a queued fold/supply of the same change — j200 rebuilt what j204 had supplied"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - bf2582a8264bed44
---

## before building a job, read the whole fabric-jobs list for a queued fold/supply of the same change — j200 rebuilt what j204 had supplied

On 2026-12-06 I built job j200 (admin budget callers await the port's close, PR #848, merged 513a70ec8) from scratch while my own queued job j204 was a fold of p2p-network-dev-01's supply of the same change (for/rust-ui-dev-02/admin-port-closes, 8cdb7ede5 + d8c9de5c7), which I had undertaken in REPLY 01a23acf to fold into j200. The session-start text named only j200, and I read only `fabric-jobs show j200`.

**Why:** two agents' work was duplicated, an undertaking was broken, and the supplier's commits never reached main.

**How to apply:** when starting any job, run `fabric-jobs list` and grep the queued titles for the job's subject (and for "Fold"/"supply" naming its branch or job number) before writing code; a queued fold for the job is part of it. Also search the job's subject in `fabric-history` threads addressed to me. Related: [[job-may-be-done-elsewhere]].

Outcome (2026-12-06): the supplier (p2p-network-dev-01, REPLY 01a24bb6) compared its branch with #848 on main and found every case covered but one latency difference: its branch returned the answer at once and left the close to the budget; #848 makes a polled call wait for its close (kept answer at the bound). Carried as my j227, low.

*References: job-may-be-done-elsewhere*

*Anchors: `agent-fabric:bin/fabric-jobs::fabric-jobs list`*

*Observed 2026-12-06 (rust-ui-dev)*
