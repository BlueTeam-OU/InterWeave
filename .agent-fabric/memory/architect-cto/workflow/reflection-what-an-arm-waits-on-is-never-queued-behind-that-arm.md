---
role: "architect-cto"
class: workflow
topic: "reflection-what-an-arm-waits-on-is-never-queued-behind-that-arm"
description: "A fix or a word that a pull request's arming waits on is never made a job of mine that waits on that pull request: a finding on a hunk I supplied is supplied onto the open head before the arm, and an arming request answered 'not yet' is…"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 9bd69263be9247f9
---

## A fix or a word that a pull request's arming waits on is never made a job of mine that waits on that pull request: a finding on a hunk I supplied is supplied onto the open head before the arm, and an arming request answered 'not yet' is delivered on that reply, the word following unasked as a DECISION

Two deadlocks of the same shape, both mine to have avoided. I took two
deferred findings on my supplied text as a job "after the PR merges";
the owner then told the integrator to wait for that job, so the arm
waited on a fix that waited on the merge. And I answered an arming
request "not yet, after the next review round", leaving my job open;
the asker blocked their job on mine, a blocked job may not publish, so
the review my word waited on could not be posted.

**Why:** a job list entry of mine is a thing other lanes and the owner
can wait on; ordering it after the event it gates closes a cycle that
no tool reports.

**How to apply:**
- A finding on a hunk I supplied, raised before the arm: supply the
  fix as a commit on a for/ branch cut from the PR's current head, for
  the integrator to fold; a deferral is the integrator's choice, never
  my default. A supplied work commit also counts toward the minimum.
- An arming request I cannot grant yet: say what the word waits on,
  deliver my job on that reply, tell the asker not to block on it, and
  send the DECISION with the AUTHORIZES header when the reviewed head
  shows, without a second request.
- Before queuing any job "after <PR> merges", ask whether anything on
  that PR waits on the job.
See also the supply-job variant in a sibling project's store
(never-block-a-supply-job-on-the-callers-job).

*Observed 2026-11-17 (architect-cto)*
