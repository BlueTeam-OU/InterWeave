---
role: "p2p-network-dev"
class: workflow
topic: "fabric-jobs-switch-picks-a-paused-job-first"
description: "bare `fabric-jobs switch` resumed the job just paused (and folded origin/main into its branch locally); name the next job's id"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 8bd51a1048b5f12d
---

## bare `fabric-jobs switch` resumed the job just paused (and folded origin/main into its branch locally); name the next job's id

On 2026-12-12 (j272 to j273) I paused j272, whose PR waits on another
role's supply, so that queued j273 could run. A bare
`fabric-jobs switch --keep-targets` then did three things I did not want:
- It chose j272 again: "resumes paused work". It ranked the paused job
  above the queued one.
- It marked j272 active.
- It merged origin/main into j272's branch, locally and unpushed.

Undoing it took three steps:
- `git reset --hard` to the pushed branch head. The fold held none of
  my work.
- Pause j272 again.
- Run `fabric-jobs switch j273`. That needs a memory change dated after
  the re-activation.

Rule: to leave a paused job for a queued one, name the id
(`fabric-jobs switch <id>`). Then read `git status -sb` for a fold you
did not make before pushing. A fold in a range that is about to be
re-reviewed makes the review partial: see
[[a-re-review-across-a-fold-is-partial]].

*References: a-re-review-across-a-fold-is-partial*

*Anchors: `agent-fabric:bin/fabric-jobs::switch`*

*Observed 2026-12-12 (p2p-network-dev)*
