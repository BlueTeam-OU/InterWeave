---
role: "ux-designer"
class: workflow
topic: "commit-for-open-pr-from-job-copy"
description: "When a job's work belongs on an already-open PR in another worktree, commit it in the job's own copy and push to the PR's branch; the ADR-037 hook refuses commit/merge in the other copy"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 195b73d9c228e3be
---

## When a job's work belongs on an already-open PR in another worktree, commit it in the job's own copy and push to the PR's branch; the ADR-037 hook refuses commit/merge in the other copy

The ADR-037 rule 3 PreToolUse hook refuses `git commit`, `git push` and `git merge` in any working copy but the session job's own (met 2026-11-21, j154). To put a job's work on my open PR (one-PR rule), reset the job branch to the PR's head in the job's copy, commit there, `git push origin HEAD:refs/heads/<PR branch>`.
**Why:** a handover plan that said "commit in the PR's worktree" was unrunnable; the hook names the rule.
**How to apply:** when writing a handover for a fresh session, plan the commit in its job copy, and note that the PR's own worktree is left one behind origin and needs `git merge --ff-only` in its own session. Related: [[j154-chats-bar-two-rows]].

*References: j154-chats-bar-two-rows*

*Observed 2026-11-21 (ux-designer)*
