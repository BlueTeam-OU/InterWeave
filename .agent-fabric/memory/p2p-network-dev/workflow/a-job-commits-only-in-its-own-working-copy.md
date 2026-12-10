---
role: "p2p-network-dev"
class: workflow
topic: "a-job-commits-only-in-its-own-working-copy"
description: "A for/ supply branch for a job goes in the job's recorded working copy, never a fresh worktree; a refused compound command ran none of its parts"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "p2p-network-dev-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - e6450f80f6ed92d7
---

## A for/ supply branch for a job goes in the job's recorded working copy, never a fresh worktree; a refused compound command ran none of its parts

The PreToolUse job guard refuses `git commit` outside the working copy the
active job records (agent-fabric ADR-037 rule 3), and `fabric-jobs project`
cannot re-point a job that already has a worktree. So cut the supply branch
in the job's own copy (`git checkout -b <for/…> origin/main` there, once its
current branch is committed), not in a `git worktree add` beside it.

**Why:** j246 (2026-11-29): I built in an extra worktree. The guard refused
`git add -A && git commit`, and that refusal stopped the whole command, so
nothing was staged. A `git diff --cached` patch then came out empty, and
`git worktree remove --force` deleted the uncommitted edits. I had to rebuild
them from the conversation.

**How to apply:** a refused command ran none of its parts. Check that a
patch is non-empty (`test -s`) before removing anything. Never `--force`
remove a worktree that has unstaged changes.

*Observed 2026-11-29 (p2p-network-dev)*
