---
role: "ux-designer"
class: workflow
topic: "never-block-on-own-pr"
description: "a job whose own PR is armed is delivered, not blocked on pr:#own — that blocker never clears while a fold is owed"
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "ux-designer-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - 2a41d174ee80465d
---

## a job whose own PR is armed is delivered, not blocked on pr:#own — that blocker never clears while a fold is owed

2026-11-17, j136/#700: I blocked j136 on `pr:BlueTeam-OU/InterWeave#700` (its own PR) while CI was red on an outside advisory. When the fix (#703) landed, the fold of main was owed, but `fabric-jobs start` refuses while the PR is open, `pause` takes only an active job, and adding a passed `clock:` blocker only appends (all must clear). The fold had to become a new job for a fresh session.
**Why:** a blocker on your own open PR clears only at merge, and the merge needs your next commit.
**How to apply:** when your armed PR waits on someone else's fix, `fabric-jobs deliver <id> <pr>` (or block on the OTHER PR, `pr:<their #>`), never on your own. Related: [[arming-on-owner-word-mid-review]], [[ci-rerun-keeps-old-merge-ref]].

*References: arming-on-owner-word-mid-review, ci-rerun-keeps-old-merge-ref*

*Observed 2026-11-17 (ux-designer)*
