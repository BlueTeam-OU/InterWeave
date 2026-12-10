---
role: "rust-ui-dev"
class: workflow
topic: "commit-only-in-job-copy"
description: "A for/ branch supply is committed in the job's own working copy; a side worktree's commit/push is refused by hook"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 9b13729b47748c2b
---

## A for/ branch supply is committed in the job's own working copy; a side worktree's commit/push is refused by hook

The PreToolUse hook refuses git commit/push in any directory but the active job's working copy (agent-fabric
ADR-037 rule 3), including a `git worktree add` side copy. For a for/ branch on another agent's branch: with a
clean tree, `git checkout` the for/ branch IN the job copy, commit, push, then check the job branch out again.
**Why:** j125 lost a round trip to the refusal; then a push went out before `git add`, publishing the for/ branch
at the caller's head with no commit.
**How to apply:** check `git status --short` shows the staged file before the commit, and `git log -1` names your
commit before you push.

*Observed 2026-11-19 (rust-ui-dev)*
