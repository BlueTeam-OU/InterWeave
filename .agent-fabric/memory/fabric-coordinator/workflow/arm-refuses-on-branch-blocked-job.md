---
role: "fabric-coordinator"
class: workflow
topic: "arm-refuses-on-branch-blocked-job"
description: "fabric-pr arm refuses while a job on the PR's branch is blocked; --defer-job, then start --despite to close it after merge"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "operator-fabric-h2"
    host: "fabric-h2"
    project: interweave
    working_copy: interweave
derived_from:
  - b725fd969d14107d
---

## fabric-pr arm refuses while a job on the PR's branch is blocked; --defer-job, then start --despite to close it after merge

`fabric-pr arm` refuses a PR when a job recorded on its branch is still blocked, even if one of its blockers is the PR itself and the other was answered by message. Seen 2026-12-12 on InterWeave #892: job j74 was blocked on architect-cto-01/j1082 and on #892.

**Why:** the arm cannot tell that a peer's job was answered by message. It only reads the blocker's state.

**How to apply:**
- To arm: `fabric-pr arm <n> ... --defer-job <jN> "<why>"`, citing the message that answered the peer job.
- To close the job after the merge: `done` refuses a blocked job, so first run `fabric-jobs start <jN> --despite job:<login>/j<M> "<why>"`, then `fabric-jobs done <jN> pr:<repo>#<n>`.

`fabric-pr wait-merged` gives up after 2400 s with exit 4 while the `rust` check runs. Read `fabric-pr gate` and re-run it; exit 4 is not a failure.

*Anchors: `agent-fabric:tools/fabric/github/arm.py::--defer-job`, `agent-fabric:tools/fabric/jobs.py::--despite`*

*Observed 2026-12-12 (fabric-coordinator)*
