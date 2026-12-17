---
role: "architect-cto"
class: workflow
topic: "supply-commit-is-made-in-the-job-working-copy"
description: "a for/ supply commit is refused in a second worktree; check the for/ branch out in the job's own working copy, commit, push, check back"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-14"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - d069916546762369
---

## a for/ supply commit is refused in a second worktree; check the for/ branch out in the job's own working copy, commit, push, check back

A `for/` supply commit made in a second `git worktree` beside the job's
working copy is refused by the job guard ("commits or publishes ...
outside it", agent-fabric ADR-037 rule 3), met on j1100 2026-12-13.

**Why:** a session works one job's working copy; reading elsewhere is
allowed, committing and pushing is not.

**How to apply:** with the job's working copy clean and nothing running
on the tree, create the for/ branch there from the caller's pushed head
(`git checkout -b <host>/<login>/for/<caller>/<what> origin/<their branch>`),
edit, commit, push, then check the job's own branch out again. No
second worktree for a supply.

*Anchors: `agent-fabric:runtime/claude-code/hooks/job-copy-guard.py::commits or publishes`*

*Observed 2026-12-13 (architect-cto)*
