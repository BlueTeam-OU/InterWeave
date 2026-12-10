---
role: "devex-tooling"
class: workflow
topic: "hygiene-round-own-job-copy-remains"
description: "Hygiene round as a job — its own worktree/branch stay at 0 until switch; fabric-ctl is operator-only; move the main clone to main"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - d713a7042a9c022a
---

## Hygiene round as a job — its own worktree/branch stay at 0 until switch; fabric-ctl is operator-only; move the main clone to main

A hygiene round run as a job (j379, 2026-12-01): the job's own worktree and
branch always remain at 0 ("in use … named by job jN (active)"); `fabric-jobs
switch` removes the worktree half when it leaves. The main interweave clone
standing on a merged branch keeps it undeletable: `git checkout main` there
(allowed), not `git merge` (the job-copy hook refuses it outside the job's
copy), then `fabric-branches --sweep` from the job copy deletes it.
`fabric-ctl all branches` refuses for devex-tooling (not a host operator);
check `fabric-branches --json` `last_sweep` per copy instead.
Related: [[disk-sweep-traps]].

*References: disk-sweep-traps*

*Anchors: `agent-fabric:tools/fabric/branches.py::kept_because`*

*Observed 2026-12-01 (devex-tooling)*
