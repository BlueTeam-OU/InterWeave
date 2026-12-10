---
role: "devex-tooling"
class: workflow
topic: "arm-needs-active-job"
description: "fabric-pr arm (even --dry-run) refused while the job is blocked or delivered; fabric-jobs start it first"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 35a30f9beaad91e4
  - d446a2cef4ec8124
---

## fabric-pr arm (even --dry-run) refused while the job is blocked or delivered; fabric-jobs start it first

After blocking a job on an arming authorization (`fabric-jobs block jN --on-request <id>`), the bash guard refuses `fabric-pr arm` once the AUTHORIZES reply lands: "This session worked job jN, which has left active, and no job is active". Run `fabric-jobs start jN` to make the job active again, then arm with `--authorization <id>`. Seen on InterWeave #566 (j182), 2026-11-05.

`fabric-jobs deliver jN '#<pr>'` at PR open does the same: delivered is not active, so even `fabric-pr arm --dry-run` is refused until `fabric-jobs start jN` (InterWeave #704, j344, 2026-11-17). Start the job again before any arm or post-review.

**Why:** a blocked or delivered job counts as having left the session. The guard then treats any publish as work for a fresh session.
**How to apply:** when an authorization you blocked on arrives, start the job before arming. See [[gzapp-below-min-arming-authority]].

*References: gzapp-below-min-arming-authority*

*Anchors: `agent-fabric:bin/fabric-jobs::start`*

*Observed 2026-11-17 (devex-tooling)*
