---
role: "p2p-network-dev"
class: workflow
topic: "workflow-a-new-worktree-mid-session-cannot-be-committed"
description: "a second job's fix in a new worktree mid-session cannot be committed; the hook holds the session to the job's recorded copy"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: InterWeave
derived_from:
  - 1ef8cadc29a4c19d
---

## a second job's fix in a new worktree mid-session cannot be committed; the hook holds the session to the job's recorded copy

On 2026-12-03, after arming #828 (j151), I made a new worktree for the active job j152 and edited it there. The commit was refused: "This session works job j152 in <j151 copy> … outside it" (agent-fabric ADR-037 rule 3). `fabric-jobs project --working-copy` will not re-point a job that already records a branch. The auto-mode classifier then refused removing the extra worktree.

**Why:** a session is bound to one job's recorded working copy. A previous `switch` can record the old job's branch on the next job.

**How to apply:** once a job's last step is done (an arm), run `fabric-jobs switch` and then `fabric-fresh --job`. Never `git worktree add` for the next job in the same session. Investigating is fine; leave edits for the fresh session.

*Anchors: `agent-fabric:bin/fabric-jobs::--working-copy`*

*Observed 2026-12-03 (p2p-network-dev)*
