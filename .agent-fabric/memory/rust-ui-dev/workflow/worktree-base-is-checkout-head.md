---
role: "rust-ui-dev"
class: workflow
topic: "worktree-base-is-checkout-head"
description: "A dispatched worktree agent starts at the session checkout's HEAD, not at a sha named in the brief; for another branch, check that branch out, dispatch, then return"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "rust-ui-dev-02"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - cc5724f765de951f
---

## A dispatched worktree agent starts at the session checkout's HEAD, not at a sha named in the brief; for another branch, check that branch out, dispatch, then return

A worktree-isolated agent's base is the session checkout's current HEAD (`.claude/settings.json` `"baseRef": "head"`), whatever sha the brief names. 2026-11-29 (j152): I folded a supply into PR 5's branch, checked PR 4's branch back out, then dispatched the PR 5 agent "at 8d700e9e0"; its worktree came up at PR 4's tip and it stopped on the brief's base check. Asking it to `git checkout -B` in its worktree failed: an agent that hands back with an unchanged worktree has that worktree and its branch removed at once, so the resumed agent had none left.

**Why:** the base check in every brief is what caught it; without it the agent builds one PR's work on another's base.

**How to apply:** to dispatch for a branch other than the one checked out, check that branch out in the session (tree clean, no agent using the session tree), dispatch, confirm the new worktree's `git log -1`, then check the original branch back out. Keep "check git log -1, stop if not" in every brief. See [[subagent-dispatch]].

*References: subagent-dispatch*

*Anchors: `.claude/settings.json::baseRef`*

*Observed 2026-11-29 (rust-ui-dev)*
