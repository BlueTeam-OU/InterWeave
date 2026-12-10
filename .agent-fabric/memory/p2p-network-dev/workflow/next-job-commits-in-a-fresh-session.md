---
role: "p2p-network-dev"
class: workflow
topic: "next-job-commits-in-a-fresh-session"
description: "after working one job, a commit for the next job is refused in the same session (ADR-037 rule 3); build it, then patch + pause + switch"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 345c917f20c8097a
---

## after working one job, a commit for the next job is refused in the same session (ADR-037 rule 3); build it, then patch + pause + switch

Closing already-delivered jobs (start then done) in the session is fine. But
once a session has worked a job, the commit hook refuses `git commit` for any
other job made active in that session ("it belongs to a fresh session",
agent-fabric ADR-037 rule 3). Met 2026-11-25: j189 built and tested in j184's
session, commit refused.

**Why:** each job's work starts in a fresh session; the hook enforces it on
commit and publish, not on edits, so nothing stops the work until the end.

**How to apply:** after a job's work ends, run `fabric-jobs switch <next>`
and `fabric-fresh --job <next>` BEFORE editing for the next job. If work was
already done, save it as a patch outside the scratchpad (~/handoff/), restore
the tree, `fabric-jobs pause <id> "<patch path, base sha, what was verified,
what is owed>"`, then `switch` (it resumes on the same branch when the job
records it) and run the printed `fabric-fresh` yourself. Related:
[[arming-rule-by-pr-commit-count]].

*References: arming-rule-by-pr-commit-count*

*Anchors: `agent-fabric:docs/adr::ADR-037`*

*Observed 2026-11-25 (p2p-network-dev)*
