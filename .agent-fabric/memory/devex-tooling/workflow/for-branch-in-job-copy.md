---
role: "devex-tooling"
class: workflow
topic: "for-branch-in-job-copy"
description: a for/ supply branch built in a second worktree cannot be committed there; check out the for/ branch in the job copy itself
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "devex-tooling"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 7b97befc4598164c
---

## a for/ supply branch built in a second worktree cannot be committed there; check out the for/ branch in the job copy itself

The publish hook refuses `git commit` outside the job's own working copy (agent-fabric ADR-037 rule 3), so a for/ branch checked out in a side worktree (here `projects/interweave-j422`, j422) cannot be committed from there. j422's previous session left the F5/F6 fix uncommitted in that worktree and the next session had to save it as a patch, detach the side worktree, check the for/ branch out in the job copy and apply the patch.

**Why:** the job copy is the only place the session may commit or push; a side worktree is read-only to it in practice.
**How to apply:** for a supply off another agent's head, in the job copy run `git checkout -b <for/ branch> <their head>`; never `git worktree add` a second copy for it. Commit before the session ends (see [[switch-cuts-for-branch-off-main]]).

*References: switch-cuts-for-branch-off-main*

*Anchors: `agent-fabric:docs/adr/ADR-037-each-agent-keeps-a-job-list.md::rule 3`*

*Observed 2026-12-12 (devex-tooling)*
