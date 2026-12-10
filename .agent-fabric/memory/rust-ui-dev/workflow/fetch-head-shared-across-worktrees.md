---
role: "rust-ui-dev"
class: workflow
topic: "fetch-head-shared-across-worktrees"
description: "Never merge FETCH_HEAD in a job copy: worktrees share one .git and another session's fetch overwrites it"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 09babf70462a630e
---

## Never merge FETCH_HEAD in a job copy: worktrees share one .git and another session's fetch overwrites it

2026-12-04 (j205 fold): `git fetch origin <for-branch>` then, minutes later, `git merge FETCH_HEAD` — FETCH_HEAD had
become another session's fetched ref (b90f7a13d, an unrelated audit commit); the merge silently did nothing useful.
**Why:** job copies are worktrees of one clone, and FETCH_HEAD lives in the shared common dir.
**How to apply:** fold a supply by a named ref: `git fetch origin <b>:refs/remotes/origin/<b>` then merge
`origin/<b>`; after any merge, check `git log --oneline -4` shows the supply's commits.

*Anchors: `.claude/settings.json::worktree`*

*Observed 2026-12-04 (rust-ui-dev)*
