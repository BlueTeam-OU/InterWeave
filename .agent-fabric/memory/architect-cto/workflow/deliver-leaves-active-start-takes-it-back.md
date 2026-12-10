---
role: "architect-cto"
class: workflow
topic: "deliver-leaves-active-start-takes-it-back"
description: "fabric-jobs deliver on a supply job takes it out of active and the hook then refuses commit and push; when the caller's fold or review brings a further commit, fabric-jobs start <id> takes the job back"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 88f535e8787ac533
---

## fabric-jobs deliver on a supply job takes it out of active and the hook then refuses commit and push; when the caller's fold or review brings a further commit, fabric-jobs start <id> takes the job back

A supply job is delivered only after the caller has folded it and its review round has read my hunks: until then the caller's
check against its own files or the review usually brings one or two more commits on the for/ branch (j762, 2026-11-18: three rounds
on InterWeave #712 after the first push). `fabric-jobs deliver` takes the job out of active, and the commit hook then refuses
`git commit` and `git push` in the session ("no job is active"); `fabric-jobs start <id>` takes it back without a fresh session.

**Why:** I delivered j762 at the first push and the next fix was refused mid-command.
**How to apply:** push the supply, send the fold REQUEST, keep the job active; deliver when the caller asks the arming word at a
reviewed head. Requests that arrived meanwhile and were answered in place (queued as their own jobs) are settled one by one:
`switch <id>`, `deliver <id> reply:<my reply id>`, and each leave wants a memory change. Related:
[[arming-request-arriving-after-delivery-is-answered-in-place]], [[supply-job-closes-on-the-supply-sha-reaching-origin-main]].

2026-11-23 (j830, then the F4 supply for #746): a fix-or-carry REQUEST
arrived after j830 was delivered. `switch` refused until it was
answered, and the commit hook refused the supply commit with no job
active. Order that worked: `fabric-jobs start j830` in a call of its
own (the hook reads the whole command, so start and commit in one call
is still refused), commit and push the for/ branch, send the REQUEST
for the fold, deliver j830 again, switch.

*References: arming-request-arriving-after-delivery-is-answered-in-place, supply-job-closes-on-the-supply-sha-reaching-origin-main*

*Observed 2026-11-23 (architect-cto)*
