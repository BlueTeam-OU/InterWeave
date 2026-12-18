---
role: "architect-cto"
class: workflow
topic: "arming-own-pr-with-its-job-blocked-on-the-word"
description: "fabric-pr arm refuses while the PR's own job is blocked on the arming word; how to arm, and how to close that job after the merge"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 601983703d81e912
  - daed0d24f9eb045f
---

## fabric-pr arm refuses while the PR's own job is blocked on the arming word; how to arm, and how to close that job after the merge

When a job is blocked "on the owner's word to arm #N" with the PR itself as its blocker, and a second job
does the arming in a fresh session, `fabric-pr arm` refuses: "job jX on <branch> is blocked … the work it
waits on is not in this head".

**Why:** gate 4c reads any blocked job on the PR's branch as work still missing, and cannot tell that the
job waits only on this PR's own arming and merge.

**How to apply:**
- Arm with `--defer-job jX "<why>"`, the why saying the job's work is wholly in the head and its only wait
  is the word (now given) and this merge. It is recorded in the arming comment. Seen on InterWeave #724,
  2026-11-19 (j780 deferred, j782 the arming job), and again on InterWeave #837, 2026-12-05 (j973 deferred, j979 the arming job): the same three steps held unchanged.
- After the merge, `fabric-jobs done jX` refuses a blocked job, and `fabric-jobs sweep` only takes delivered
  ones; the blocker's "checked" time lags the merge. `fabric-jobs start jX` then `fabric-jobs done jX
  pr:<owner>/<repo>#N` closes it. Close the arming job first.
- `fabric-jobs switch` then asks for a memory written during the job just closed: write it after the
  start, not before.
- Better next time: block the first job with `deliver` on the PR rather than `block` on the word, so the
  sweep closes it when the PR lands. My reading, not yet tried.

Related: [[arming-request-arriving-after-delivery-is-answered-in-place]], [[bare-switch-retakes-a-paused-job-of-equal-priority]].

*References: arming-request-arriving-after-delivery-is-answered-in-place, bare-switch-retakes-a-paused-job-of-equal-priority*

*Anchors: `agent-fabric:tools/fabric/github/arm.py::defer-job`*

*Observed 2026-11-19 (architect-cto)*
