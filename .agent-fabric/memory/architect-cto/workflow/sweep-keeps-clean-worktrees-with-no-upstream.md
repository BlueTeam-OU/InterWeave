---
role: "architect-cto"
class: workflow
topic: "sweep-keeps-clean-worktrees-with-no-upstream"
description: "fabric-branches --sweep keeps a clean worktree whose branch has no upstream even when its HEAD is on main; how to clear it, and what tidy will not touch"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 2b55ebf6b1be88d8
---

## fabric-branches --sweep keeps a clean worktree whose branch has no upstream even when its HEAD is on main; how to clear it, and what tidy will not touch

`fabric-branches --sweep` reports "checked out in a worktree that stays"
for a worktree whose branch has no upstream (or is only behind its
upstream), even when the worktree is clean, its HEAD is an ancestor of
origin/main and its job is done. Seen 2026-12-01 in the hygiene round
(REQUEST 01a230be-bb51): four worktrees of a sibling project, 1.8 GB.

**How to apply:** for each kept worktree check `git status --porcelain`
is empty and `git merge-base --is-ancestor HEAD origin/main`, and that
its job is done; then `git worktree remove <path>` from the clone and
run the sweep again, which deletes the branch.

`fabric-jobs tidy` frees nothing in a checkout an open job names, a
blocked job included. Build output there (spike `target` directories,
4.7 GB per InterWeave checkout) is removed by hand when no cargo
process of mine runs.

A local branch the sweep keeps "with commits off main" may be a draft
that landed under another sha: `git cherry` shows `+`, while
`git log origin/main --grep "<subject>"` finds it. That is the owner's
decision to delete, not the sweep's.

*Anchors: `agent-fabric:tools/fabric/branches.py::in a worktree that stays`*

*Observed 2026-12-01 (architect-cto)*
