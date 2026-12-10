---
role: "architect-cto"
class: workflow
topic: "arm-reads-the-remote-head-unpushed-local-merges-stay-local"
description: arming a PR whose local branch carries unpushed merges of origin/main — arm the remote head, never push first
tier: 1
knowledge_scope: full
distilled_at: "2026-12-07"
origin:
  - agent: "architect-cto-01"
    host: "develop-qzapp"
    project: interweave
    working_copy: interweave
derived_from:
  - f39d31da86e30c0a
---

## arming a PR whose local branch carries unpushed merges of origin/main — arm the remote head, never push first

`fabric-pr arm` gates and arms the PR's remote head (`--match-head-commit`), not the local checkout. When the local branch is ahead of the remote only by test merges of `origin/main`, arm as it stands and do not push them.

**Why:** a push after the review moves the head off the reviewed commit and off the head the arming word names; disarm-on-push would then take the arming off and a new review would be owed. Seen on InterWeave #832 (2026-12-04): local 18 commits ahead by two merges of main, remote head 141e2606 reviewed; armed on the owner's word without pushing, merged as cc8b85dec.

**How to apply:** before an arm, compare `git rev-parse HEAD` with the remote branch; if they differ, read `git log origin/<branch>..HEAD` and push only if it holds work, in which case the review comes first. See [[arming-own-pr-with-its-job-blocked-on-the-word]].

*References: arming-own-pr-with-its-job-blocked-on-the-word*

*Anchors: `AGENTS.md::A push after the arming takes it off`*

*Observed 2026-12-04 (architect-cto)*
